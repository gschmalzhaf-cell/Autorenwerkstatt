//! Buchsatz-PDF-Export (reines Rust, keine externen Libs):
//! unterstützt A4, A5 und Taschenbuch (125×190 mm), Schriftarten
//! (Helvetica, Times-Roman, Courier), Schriftgröße, Kopf-/Fußzeilen
//! mit Seitenzahlen und optionales Inhaltsverzeichnis.

use super::{ExportOptions, PageFormat};
use autorenwerkstatt_core::Work;

fn page_dimensions(fmt: PageFormat) -> (f32, f32, f32) {
    // (width_pt, height_pt, margin_pt)
    match fmt {
        PageFormat::A4 => (595.0, 842.0, 56.0),
        PageFormat::A5 => (420.0, 595.0, 44.0),
        PageFormat::Paperback => (354.0, 539.0, 38.0), // 125×190 mm
    }
}

pub fn to_pdf(work: &Work) -> Vec<u8> {
    to_pdf_with_options(work, &ExportOptions::default())
}

pub fn to_pdf_with_options(work: &Work, opts: &ExportOptions) -> Vec<u8> {
    let (page_w, page_h, margin) = page_dimensions(opts.page_format);
    let font_size = opts.font_size.clamp(8.0, 18.0);
    let line_h = font_size * 1.4;
    let usable_w = page_w - 2.0 * margin;
    let max_chars = ((usable_w / (font_size * 0.52)) as usize).clamp(36, 110);

    let mut lines: Vec<String> = Vec::new();
    lines.push(work.title.clone());
    if !opts.author.trim().is_empty() {
        lines.push(format!("von {}", opts.author.trim()));
    }
    lines.push(String::new());

    if opts.include_toc {
        lines.push("INHALTSVERZEICHNIS".to_string());
        lines.push(String::new());
        for part in &work.parts {
            lines.push(part.title.clone());
            for ch in &part.chapters {
                lines.push(format!("  Kapitel {}: {}", ch.number, ch.title));
            }
        }
        lines.push(String::new());
        lines.push("---".to_string());
        lines.push(String::new());
    }

    for part in &work.parts {
        lines.push(part.title.to_uppercase());
        lines.push(String::new());
        for chapter in &part.chapters {
            lines.push(format!("Kapitel {}: {}", chapter.number, chapter.title));
            lines.push(String::new());
            for scene in &chapter.scenes {
                if !scene.title.is_empty() {
                    lines.push(scene.title.clone());
                }
                for para in scene.text.split("\n\n") {
                    for w in wrap(para.trim(), max_chars) {
                        lines.push(w);
                    }
                    lines.push(String::new());
                }
            }
        }
    }

    let header_reserve = if opts.include_header_footer { 28.0 } else { 0.0 };
    let per_page = ((page_h - 2.0 * margin - header_reserve * 2.0) / line_h) as usize;
    let pages: Vec<Vec<String>> = if lines.is_empty() {
        vec![vec![]]
    } else {
        lines
            .chunks(per_page.max(1))
            .map(|c| c.to_vec())
            .collect()
    };
    let n_pages = pages.len().max(1);

    let mut objects: Vec<String> = Vec::new();
    let mut page_ids = String::new();
    for i in 0..n_pages {
        page_ids.push_str(&format!("{} 0 R ", 3 + i * 2));
    }
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        page_ids.trim(),
        n_pages
    ));
    let font_obj_id = 3 + n_pages * 2;
    let start_y = page_h - margin - header_reserve;

    for (i, page_lines) in pages.iter().enumerate() {
        let content_id = 4 + i * 2;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w} {page_h}] \
             /Resources << /Font << /F1 {font_obj_id} 0 R >> >> /Contents {content_id} 0 R >>"
        ));
        let mut stream = String::new();
        if opts.include_header_footer {
            let header_y = page_h - margin * 0.65;
            let footer_y = margin * 0.55;
            stream.push_str(&format!(
                "BT /F1 8.5 Tf {margin} {header_y} Td ({}) Tj ET\n",
                pdf_escape(&work.title)
            ));
            let footer_x = page_w / 2.0 - 22.0;
            stream.push_str(&format!(
                "BT /F1 8.5 Tf {footer_x} {footer_y} Td (Seite {} / {}) Tj ET\n",
                i + 1,
                n_pages
            ));
        }
        stream.push_str(&format!(
            "BT /F1 {font_size} Tf {margin} {start_y} Td {line_h} TL\n"
        ));
        for line in page_lines {
            if line.is_empty() {
                stream.push_str("T*\n");
            } else {
                stream.push_str(&format!("({}) Tj T*\n", pdf_escape(line)));
            }
        }
        stream.push_str("ET");
        objects.push(format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            stream.len(),
            stream
        ));
    }
    objects.push(format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>",
        opts.font_family.pdf_name()
    ));

    let mut pdf: Vec<u8> = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");
    let mut offsets = vec![0u32];
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len() as u32);
        pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, obj).as_bytes());
    }
    let xref_pos = pdf.len() as u32;
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in &offsets[1..] {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref_pos
        )
        .as_bytes(),
    );
    pdf
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PdfFont;
    use autorenwerkstatt_core::{Chapter, Part, Scene};

    #[test]
    fn pdf_structure() {
        let mut w = Work::new(autorenwerkstatt_core::WorkKind::Novel, "PDF-Test äöü");
        let mut s = Scene::new("S");
        s.text = "Wörter mit Umlauten: schön, groß.".into();
        let mut c = Chapter::new("K1", 1);
        c.scenes.push(s);
        let mut p = Part::new("P1", 1);
        p.chapters.push(c);
        w.parts.push(p);
        let pdf = to_pdf(&w);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Type /Catalog"));
        assert!(text.contains("/BaseFont /Helvetica"));
        assert!(text.contains("INHALTSVERZEICHNIS"));
        assert!(text.contains("Seite 1 /"));
    }

    #[test]
    fn pdf_paperback_times_options() {
        let w = Work::new(autorenwerkstatt_core::WorkKind::Novel, "Taschenbuch");
        let opts = ExportOptions {
            page_format: PageFormat::Paperback,
            font_family: PdfFont::TimesRoman,
            font_size: 10.5,
            include_toc: false,
            include_header_footer: true,
            author: "Max Mustermann".into(),
            cover_image_path: String::new(),
        };
        let pdf = to_pdf_with_options(&w, &opts);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/BaseFont /Times-Roman"));
        assert!(text.contains("[0 0 354 539]"));
        assert!(text.contains("Max Mustermann"));
        assert!(!text.contains("INHALTSVERZEICHNIS"));
    }

    #[test]
    fn wrap_long_line() {
        let words: Vec<String> = (0..30).map(|i| format!("w{i:02}")).collect();
        let lines = wrap(&words.join(" "), 20);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| l.chars().count() <= 20));
    }
}
