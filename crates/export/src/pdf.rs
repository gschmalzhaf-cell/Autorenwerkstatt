//! Minimaler PDF-Export (reines Rust, keine externen Fonts/Libs):
//! ein eingebauter Helvetica-Font, WinAnsi-Kodierung (Umlaute ok),
//! simple Zeilenumbrüche und Seitenumbruch. Für das Manuskript-Layout
//! reicht das; komplexes Satz-Layout ist Phase 6+ (printpdf/Chromium).

use autorenwerkstatt_core::Work;

const PAGE_W: f32 = 595.0; // A4 in pt
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 56.0;
const FONT_SIZE: f32 = 11.0;
const LINE_H: f32 = 15.0;

pub fn to_pdf(work: &Work) -> Vec<u8> {
    let mut lines: Vec<String> = Vec::new();
    lines.push(work.title.clone());
    lines.push(String::new());
    for part in &work.parts {
        lines.push(part.title.to_uppercase());
        for chapter in &part.chapters {
            lines.push(format!("Kapitel {}", chapter.number));
            lines.push(String::new());
            for scene in &chapter.scenes {
                if !scene.title.is_empty() {
                    lines.push(scene.title.clone());
                }
                for para in scene.text.split("\n\n") {
                    for w in wrap(para.trim(), 90) {
                        lines.push(w);
                    }
                    lines.push(String::new());
                }
            }
        }
    }

    let per_page = ((PAGE_H - 2.0 * MARGIN) / LINE_H) as usize;
    let pages: Vec<Vec<String>> = lines
        .chunks(per_page.max(1))
        .map(|c| c.to_vec())
        .collect();
    let n_pages = pages.len().max(1);

    let mut objects: Vec<String> = Vec::new();
    // 1: Catalog, 2: Pages, 3..: Page-Objekte, dann Font, dann Contents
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
    for i in 0..n_pages {
        let content_id = 4 + i * 2;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] \
             /Resources << /Font << /F1 {} 0 R >> >> /Contents {} 0 R >>",
            3 + n_pages * 2,
            content_id
        ));
        let mut stream = format!("BT /F1 {FONT_SIZE} Tf 56 786 Td {LINE_H} TL\n");
        for line in &pages[i] {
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
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into());

    let mut pdf: Vec<u8> = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");
    let mut offsets = vec![0u32];
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len() as u32);
        pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, obj).as_bytes());
    }
    let xref_pos = pdf.len() as u32;
    pdf.extend_from_slice(
        format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len() + 1
        )
        .as_bytes(),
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
            // WinAnsi: Umlaute direkt als Byte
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
        assert!(text.contains("startxref"));
    }

    #[test]
    fn wrap_long_line() {
        let words: Vec<String> = (0..30).map(|i| format!("w{i:02}")).collect();
        let lines = wrap(&words.join(" "), 20);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| l.chars().count() <= 20));
    }
}
