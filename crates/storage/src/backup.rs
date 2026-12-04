//! Projekt-ZIP-Backup und Manuskript-Import-Assistent (.md, .txt, .docx).

use super::{Result, StorageError};
use autorenwerkstatt_core::{Chapter, Part, Scene};
use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Erstellt ein vollständiges ZIP-Backup des Projektordners (ohne `.git`).
pub fn backup_project_zip(root: &Path, dest: &Path) -> Result<usize> {
    let file = std::fs::File::create(dest)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut count = 0usize;
    zip_dir_recursive(root, root, &mut zip, opts, &mut count)?;
    zip.finish()
        .map_err(|e| StorageError::Io(std::io::Error::other(format!("ZIP-Fehler: {e}"))))?;
    Ok(count)
}

fn zip_dir_recursive<W: Write + std::io::Seek>(
    base: &Path,
    dir: &Path,
    zip: &mut ZipWriter<W>,
    opts: SimpleFileOptions,
    count: &mut usize,
) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if name == ".git" || name == "recovery" {
            continue;
        }
        let rel = path
            .strip_prefix(base)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            zip_dir_recursive(base, &path, zip, opts, count)?;
        } else if path.is_file() {
            zip.start_file(&rel, opts).map_err(|e| {
                StorageError::Io(std::io::Error::other(format!("ZIP-Eintrag {rel}: {e}")))
            })?;
            let data = std::fs::read(&path)?;
            zip.write_all(&data)?;
            *count += 1;
        }
    }
    Ok(())
}

/// Importiert eine `.md`-, `.txt`- oder `.docx`-Datei als neuen Teil mit
/// automatisch erkannten Kapiteln und Szenen.
pub fn import_manuscript(path: &Path) -> Result<Part> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Import")
        .to_string();

    match ext.as_str() {
        "md" | "markdown" => {
            let content = std::fs::read_to_string(path)?;
            Ok(parse_markdown_to_part(&title, &content))
        }
        "txt" => {
            let content = std::fs::read_to_string(path)?;
            Ok(parse_plaintext_to_part(&title, &content))
        }
        "docx" => {
            let paragraphs = extract_docx_paragraphs(path)?;
            Ok(parse_docx_paragraphs_to_part(&title, &paragraphs))
        }
        other => Err(StorageError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Nicht unterstütztes Import-Format: .{other} (erlaubt: .md, .txt, .docx)"),
        ))),
    }
}

pub fn parse_markdown_to_part(part_title: &str, content: &str) -> Part {
    let mut part = Part::new(part_title, 1);
    let mut current_ch: Option<Chapter> = None;
    let mut current_sc: Option<Scene> = None;

    let flush_scene = |ch: &mut Option<Chapter>, sc: &mut Option<Scene>| {
        if let Some(mut scene) = sc.take() {
            scene.text = scene.text.trim().to_string();
            if !scene.text.is_empty() || !scene.title.is_empty() {
                if ch.is_none() {
                    *ch = Some(Chapter::new("Kapitel 1", 1));
                }
                ch.as_mut().unwrap().scenes.push(scene);
            }
        }
    };
    let flush_chapter = |part: &mut Part, ch: &mut Option<Chapter>, sc: &mut Option<Scene>| {
        flush_scene(ch, sc);
        if let Some(chapter) = ch.take() {
            if !chapter.scenes.is_empty() {
                part.chapters.push(chapter);
            }
        }
    };

    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(h) = trimmed
            .strip_prefix("## ")
            .or_else(|| trimmed.strip_prefix("# "))
        {
            flush_chapter(&mut part, &mut current_ch, &mut current_sc);
            let num = (part.chapters.len() + 1) as u32;
            current_ch = Some(Chapter::new(h.trim(), num));
        } else if let Some(h) = trimmed
            .strip_prefix("### ")
            .or_else(|| trimmed.strip_prefix("#### "))
        {
            flush_scene(&mut current_ch, &mut current_sc);
            current_sc = Some(Scene::new(h.trim()));
        } else if trimmed == "***" || trimmed == "* * *" || trimmed == "---" {
            flush_scene(&mut current_ch, &mut current_sc);
        } else {
            if current_sc.is_none() {
                if trimmed.is_empty() {
                    continue;
                }
                let sc_num = current_ch.as_ref().map(|c| c.scenes.len() + 1).unwrap_or(1);
                current_sc = Some(Scene::new(format!("Szene {sc_num}")));
            }
            let sc = current_sc.as_mut().unwrap();
            if !sc.text.is_empty() {
                sc.text.push('\n');
            }
            sc.text.push_str(line);
        }
    }
    flush_chapter(&mut part, &mut current_ch, &mut current_sc);
    if part.chapters.is_empty() {
        let mut ch = Chapter::new("Kapitel 1", 1);
        let mut sc = Scene::new("Szene 1");
        sc.text = content.trim().to_string();
        ch.scenes.push(sc);
        part.chapters.push(ch);
    }
    part
}

pub fn parse_plaintext_to_part(part_title: &str, content: &str) -> Part {
    // Wandelt typische „Kapitel N“-Zeilen in Markdown-Überschriften um und nutzt denselben Parser.
    let mut md = String::new();
    for line in content.lines() {
        let t = line.trim();
        let lower = t.to_lowercase();
        if (lower.starts_with("kapitel ") || lower.starts_with("akt ") || lower.starts_with("chapter "))
            && t.len() < 80
        {
            md.push_str("## ");
            md.push_str(t);
            md.push('\n');
        } else {
            md.push_str(line);
            md.push('\n');
        }
    }
    parse_markdown_to_part(part_title, &md)
}

#[derive(Debug, Clone)]
struct DocxPara {
    is_heading: bool,
    heading_level: u8,
    text: String,
}

fn extract_docx_paragraphs(path: &Path) -> Result<Vec<DocxPara>> {
    let file = std::fs::File::open(path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| StorageError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("Ungültige DOCX-Datei: {e}"))))?;
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .map_err(|e| StorageError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("word/document.xml fehlt: {e}"))))?
        .read_to_string(&mut xml)?;
    Ok(parse_docx_xml(&xml))
}

fn parse_docx_xml(xml: &str) -> Vec<DocxPara> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(p_start) = rest.find("<w:p") {
        let after_tag = &rest[p_start + 4..];
        // Sicherstellen, dass es <w:p> oder <w:p ...> ist (nicht <w:pPr> oder <w:pStyle>).
        if !after_tag.starts_with('>') && !after_tag.starts_with(' ') {
            rest = after_tag;
            continue;
        }
        let Some(p_end) = rest[p_start..].find("</w:p>") else {
            break;
        };
        let block = &rest[p_start..p_start + p_end + 6];
        rest = &rest[p_start + p_end + 6..];

        let mut is_heading = false;
        let mut heading_level = 1u8;
        if let Some(style_pos) = block.find("w:pStyle") {
            let slice = &block[style_pos..block.len().min(style_pos + 120)];
            let lower = slice.to_lowercase();
            if lower.contains("heading1") || lower.contains("berschrift1") || lower.contains("title") {
                is_heading = true;
                heading_level = 1;
            } else if lower.contains("heading2") || lower.contains("berschrift2") {
                is_heading = true;
                heading_level = 2;
            } else if lower.contains("heading3") || lower.contains("berschrift3") {
                is_heading = true;
                heading_level = 3;
            }
        }

        let mut text = String::new();
        let mut t_rest = block;
        while let Some(t_start) = t_rest.find("<w:t") {
            let Some(gt) = t_rest[t_start..].find('>') else {
                break;
            };
            let content_start = t_start + gt + 1;
            let Some(t_end) = t_rest[content_start..].find("</w:t>") else {
                break;
            };
            text.push_str(&decode_xml_entities(&t_rest[content_start..content_start + t_end]));
            t_rest = &t_rest[content_start + t_end + 6..];
        }
        let trimmed = text.trim().to_string();
        if !trimmed.is_empty() {
            out.push(DocxPara {
                is_heading,
                heading_level,
                text: trimmed,
            });
        }
    }
    out
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn parse_docx_paragraphs_to_part(part_title: &str, paras: &[DocxPara]) -> Part {
    let mut md = String::new();
    for p in paras {
        if p.is_heading {
            match p.heading_level {
                1 | 2 => md.push_str(&format!("## {}\n\n", p.text)),
                _ => md.push_str(&format!("### {}\n\n", p.text)),
            }
        } else {
            md.push_str(&format!("{}\n\n", p.text));
        }
    }
    parse_markdown_to_part(part_title, &md)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_import_splits_chapters_and_scenes() {
        let md = "## Anfang\n### Morgen\nEs war hell.\n\n* * *\n\nEs wurde dunkel.\n## Ende\nSchluss.";
        let part = parse_markdown_to_part("Import", md);
        assert_eq!(part.chapters.len(), 2);
        assert_eq!(part.chapters[0].title, "Anfang");
        assert_eq!(part.chapters[0].scenes.len(), 2);
        assert_eq!(part.chapters[0].scenes[0].title, "Morgen");
        assert_eq!(part.chapters[1].title, "Ende");
    }

    #[test]
    fn docx_xml_extracts_headings_and_entities() {
        let xml = r#"<w:document><w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Kapitel Eins</w:t></w:r></w:p>
            <w:p><w:r><w:t>Tom &amp; Jerry gingen los.</w:t></w:r></w:p>
        </w:body></w:document>"#;
        let paras = parse_docx_xml(xml);
        assert_eq!(paras.len(), 2);
        assert!(paras[0].is_heading);
        assert_eq!(paras[1].text, "Tom & Jerry gingen los.");
        let part = parse_docx_paragraphs_to_part("Docx", &paras);
        assert_eq!(part.chapters.len(), 1);
        assert_eq!(part.chapters[0].title, "Kapitel Eins");
    }

    #[test]
    fn backup_zip_creates_archive() {
        let dir = std::env::temp_dir().join(format!("aw-zip-{}", uuid::Uuid::new_v4()));
        let out_zip = std::env::temp_dir().join(format!("aw-zip-{}.zip", uuid::Uuid::new_v4()));
        let p = crate::create_project(&dir, autorenwerkstatt_core::WorkKind::Novel, "Backup").unwrap();
        let count = backup_project_zip(&p.root, &out_zip).unwrap();
        assert!(count >= 1);
        assert!(out_zip.is_file());
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_file(&out_zip).ok();
    }
}
