//! Exportformate. EPUB/PDF folgen in Phase 5 (printpdf / epub-builder /
//! headless Chromium); Markdown, Plain Text und Bühnenmanuskript sind jetzt
//! verfügbar.

use autorenwerkstatt_core::{Work, WorkKind};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("Format „{0}“ ist in dieser Ausbaustufe noch nicht implementiert")]
    Unsupported(&'static str),
}

pub type Result<T> = std::result::Result<T, ExportError>;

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
        ExportFormat::Epub => Err(ExportError::Unsupported("epub")),
        ExportFormat::Pdf => Err(ExportError::Unsupported("pdf")),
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
    fn unsupported_formats_error() {
        assert!(matches!(
            export(&sample(), ExportFormat::Epub),
            Err(ExportError::Unsupported("epub"))
        ));
    }
}
