//! Exportformate: Markdown, Plain Text, Bühnenmanuskript, EPUB 3 (ZIP),
//! minimaler PDF-Writer, Trenn-Prüfliste.

pub mod epub;
pub mod pdf;
pub mod separation;

pub use separation::{check_separations, SeparationIssue};

use autorenwerkstatt_core::{Work, WorkKind};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("Format „{0}“ ist in dieser Ausbaustufe noch nicht implementiert")]
    Unsupported(&'static str),
    #[error("Schreibfehler: {0}")]
    Write(String),
}

pub type Result<T> = std::result::Result<T, ExportError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageFormat {
    A4,
    A5,
    Paperback,
}

impl Default for PageFormat {
    fn default() -> Self {
        PageFormat::A4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PdfFont {
    Helvetica,
    TimesRoman,
    Courier,
}

impl Default for PdfFont {
    fn default() -> Self {
        PdfFont::Helvetica
    }
}

impl PdfFont {
    pub fn pdf_name(&self) -> &'static str {
        match self {
            PdfFont::Helvetica => "Helvetica",
            PdfFont::TimesRoman => "Times-Roman",
            PdfFont::Courier => "Courier",
        }
    }
}

/// Buchsatz-Optionen für PDF- und EPUB-Export.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportOptions {
    pub page_format: PageFormat,
    pub font_family: PdfFont,
    pub font_size: f32,
    pub include_toc: bool,
    pub include_header_footer: bool,
    pub author: String,
    /// Optionaler Pfad zu einem Cover-Bild (.jpg/.png) für EPUB.
    pub cover_image_path: String,
}

impl Default for ExportOptions {
    fn default() -> Self {
        ExportOptions {
            page_format: PageFormat::A4,
            font_family: PdfFont::Helvetica,
            font_size: 11.0,
            include_toc: true,
            include_header_footer: true,
            author: String::new(),
            cover_image_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Markdown,
    PlainText,
    StageManuscript,
    Epub,
    Pdf,
}

impl ExportFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            ExportFormat::Markdown => "markdown",
            ExportFormat::PlainText => "txt",
            ExportFormat::StageManuscript => "stage",
            ExportFormat::Epub => "epub",
            ExportFormat::Pdf => "pdf",
        }
    }
}

pub fn export(work: &Work, format: ExportFormat) -> Result<String> {
    match format {
        ExportFormat::Markdown => Ok(to_markdown(work)),
        ExportFormat::PlainText => Ok(to_plain_text(work)),
        ExportFormat::StageManuscript => Ok(to_stage_manuscript(work)),
        ExportFormat::Epub => Err(ExportError::Unsupported("epub (binär – export_bytes nutzen)")),
        ExportFormat::Pdf => Err(ExportError::Unsupported("pdf (binär – export_bytes nutzen)")),
    }
}

/// Binäre Formate (EPUB/PDF) als Byte-Vektor mit Standard-Optionen.
pub fn export_bytes(work: &Work, format: ExportFormat) -> Result<Vec<u8>> {
    export_bytes_with_options(work, format, &ExportOptions::default())
}

/// Binäre und Textformate als Byte-Vektor mit Buchsatz-Optionen.
pub fn export_bytes_with_options(
    work: &Work,
    format: ExportFormat,
    opts: &ExportOptions,
) -> Result<Vec<u8>> {
    match format {
        ExportFormat::Epub => epub::to_epub_with_options(work, opts),
        ExportFormat::Pdf => Ok(pdf::to_pdf_with_options(work, opts)),
        _ => Ok(export(work, format)?.into_bytes()),
    }
}

pub fn to_markdown(work: &Work) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", work.title));
    for part in &work.parts {
        out.push_str(&format!("## {}\n\n", part.title));
        for chapter in &part.chapters {
            out.push_str(&format!("### Kapitel {}\n\n", chapter.number));
            for scene in &chapter.scenes {
                if !scene.title.is_empty() {
                    out.push_str(&format!("#### {}\n\n", scene.title));
                }
                out.push_str(&scene.text);
                out.push_str("\n\n* * *\n\n");
            }
        }
    }
    out
}

pub fn to_plain_text(work: &Work) -> String {
    let mut out = String::new();
    out.push_str(&work.title);
    out.push_str("\n\n");
    for part in &work.parts {
        out.push_str(&part.title);
        out.push_str("\n\n");
        for chapter in &part.chapters {
            out.push_str(&format!("Kapitel {}\n\n", chapter.number));
            for scene in &chapter.scenes {
                out.push_str(&scene.text);
                out.push_str("\n\n");
            }
        }
    }
    out
}

/// Deutsches Bühnenmanuskript: Titel zentriert, Szenenüberschriften,
/// Sprechername in Großbuchstaben gefolgt von Doppelpunkt.
pub fn to_stage_manuscript(work: &Work) -> String {
    if work.kind != WorkKind::Stage {
        // Funktioniert prinzipiell auch für Romane, ist aber aufs Theater
        // zugeschnitten; kein Fehler.
    }
    let mut out = String::new();
    out.push_str(&work.title.to_uppercase());
    out.push_str("\n\n");
    for part in &work.parts {
        out.push_str(&part.title.to_uppercase());
        out.push_str("\n\n");
        for chapter in &part.chapters {
            for scene in &chapter.scenes {
                if !scene.title.is_empty() {
                    out.push_str(&scene.title.to_uppercase());
                    out.push('\n');
                }
                out.push('\n');
                out.push_str(&format_scene_dialogue(work, scene));
                out.push_str("\n\n");
            }
        }
    }
    out
}

use autorenwerkstatt_core::Scene;

fn format_scene_dialogue(work: &Work, scene: &Scene) -> String {
    // Einfache Heuristik: Zeilen, die mit „Sprecher:“ beginnen, bleiben;
    // Rede-Zeilen (beginnen mit „) werden mit Sprecher in Caps ausgegeben,
    // sofern ein POV gesetzt ist.
    let mut out = String::new();
    let speaker = scene
        .pov
        .as_ref()
        .and_then(|id| work.find_character(id))
        .map(|c| c.name.to_uppercase());
    for line in scene.text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('„') || trimmed.starts_with('"') {
            if let Some(sp) = &speaker {
                out.push_str(sp);
                out.push_str(":\n");
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorenwerkstatt_core::{Chapter, Part, Scene};

    fn sample() -> Work {
        let mut w = Work::new(WorkKind::Novel, "Der Test");
        let mut scene = Scene::new("Anfang");
        scene.text = "Es begann. „Hallo!“".into();
        let mut chapter = Chapter::new("Kapitel 1", 1);
        chapter.scenes.push(scene);
        let mut part = Part::new("Teil 1", 1);
        part.chapters.push(chapter);
        w.parts.push(part);
        w
    }

    #[test]
    fn markdown_export() {
        let md = to_markdown(&sample());
        assert!(md.contains("# Der Test"));
        assert!(md.contains("### Kapitel 1"));
        assert!(md.contains("* * *"));
    }

    #[test]
    fn stage_export_caps() {
        let mut w = sample();
        w.kind = WorkKind::Stage;
        let out = to_stage_manuscript(&w);
        assert!(out.contains("DER TEST"));
        assert!(out.contains("ANFANG"));
    }

    #[test]
    fn binary_formats_via_export_bytes() {
        let bytes = export_bytes(&sample(), ExportFormat::Epub).unwrap();
        assert!(bytes.starts_with(b"PK"));
        let pdf = export_bytes(&sample(), ExportFormat::Pdf).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
    }
}
