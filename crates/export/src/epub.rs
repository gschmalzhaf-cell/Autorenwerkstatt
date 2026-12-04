//! EPUB-3-Export als echtes ZIP (mimetype zuerst, unkomprimiert)
//! inkl. Buchsatz-Optionen (Autor, Inhaltsverzeichnis, optionales Cover-Bild).

use super::ExportOptions;
use autorenwerkstatt_core::Work;
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const COMPRESSION: zip::CompressionMethod = zip::CompressionMethod::Stored;

pub fn to_epub(work: &Work) -> Result<Vec<u8>, super::ExportError> {
    to_epub_with_options(work, &ExportOptions::default())
}

pub fn to_epub_with_options(
    work: &Work,
    opts: &ExportOptions,
) -> Result<Vec<u8>, super::ExportError> {
    let cover_asset = load_cover_image(&opts.cover_image_path)?;
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let zopts = SimpleFileOptions::default().compression_method(COMPRESSION);
        zip.start_file("mimetype", zopts).map_err(epub_err)?;
        zip.write_all(b"application/epub+zip").map_err(epub_err)?;

        zip.start_file("META-INF/container.xml", zopts)
            .map_err(epub_err)?;
        zip.write_all(CONTAINER_XML.as_bytes()).map_err(epub_err)?;

        let (opf, nav, chapters) = build_documents(work, opts, cover_asset.as_ref());
        zip.start_file("OEBPS/content.opf", zopts)
            .map_err(epub_err)?;
        zip.write_all(opf.as_bytes()).map_err(epub_err)?;
        zip.start_file("OEBPS/nav.xhtml", zopts)
            .map_err(epub_err)?;
        zip.write_all(nav.as_bytes()).map_err(epub_err)?;
        if let Some((filename, _, bytes)) = &cover_asset {
            zip.start_file(format!("OEBPS/{filename}"), zopts)
                .map_err(epub_err)?;
            zip.write_all(bytes).map_err(epub_err)?;
        }
        for (name, content) in chapters {
            zip.start_file(format!("OEBPS/{name}"), zopts)
                .map_err(epub_err)?;
            zip.write_all(content.as_bytes()).map_err(epub_err)?;
        }
        zip.finish().map_err(epub_err)?;
    }
    Ok(buf.into_inner())
}

fn load_cover_image(path_str: &str) -> Result<Option<(String, &'static str, Vec<u8>)>, super::ExportError> {
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let path = Path::new(trimmed);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let (filename, media_type) = match ext.as_str() {
        "png" => ("cover.png".to_string(), "image/png"),
        "jpg" | "jpeg" => ("cover.jpg".to_string(), "image/jpeg"),
        "webp" => ("cover.webp".to_string(), "image/webp"),
        _ => {
            return Err(super::ExportError::Write(
                "Cover-Bild muss .png, .jpg oder .webp sein".into(),
            ));
        }
    };
    let bytes = std::fs::read(path).map_err(|e| super::ExportError::Write(format!("Cover lesen: {e}")))?;
    Ok(Some((filename, media_type, bytes)))
}

fn epub_err(e: impl std::fmt::Display) -> super::ExportError {
    super::ExportError::Write(format!("EPUB: {e}"))
}

const CONTAINER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>
"#;

pub fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn xhtml(title: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" lang=\"de\">\n\
         <head><title>{}</title>\
         <style>body{{font-family:Georgia,serif;line-height:1.6;margin:1.5em;}}h1,h2,h3{{page-break-after:avoid;}}img.cover{{max-width:100%;height:auto;display:block;margin:0 auto;}}</style>\
         </head>\n<body>\n{}\n</body>\n</html>\n",
        escape_xml(title),
        body
    )
}

fn paragraph_html(text: &str) -> String {
    let mut out = String::new();
    for para in text.split("\n\n") {
        let p = para.trim();
        if !p.is_empty() {
            out.push_str(&format!("<p>{}</p>\n", escape_xml(p)));
        }
    }
    out
}

fn build_documents(
    work: &Work,
    opts: &ExportOptions,
    cover: Option<&(String, &'static str, Vec<u8>)>,
) -> (String, String, Vec<(String, String)>) {
    let mut chapters: Vec<(String, String)> = Vec::new();
    let mut manifest = String::new();
    let mut spine = String::new();
    let mut nav_items = String::new();
    let mut idx = 0;

    if let Some((filename, media_type, _)) = cover {
        manifest.push_str(&format!(
            "<item id=\"cover-image\" href=\"{filename}\" media-type=\"{media_type}\" properties=\"cover-image\"/>\n"
        ));
    }

    let mut push_chapter =
        |title: &str, body: &str, chapters: &mut Vec<(String, String)>, idx: &mut usize| {
            let file = format!("ch{}.xhtml", *idx);
            manifest.push_str(&format!(
                "<item id=\"{file}\" href=\"{file}\" media-type=\"application/xhtml+xml\"/>\n"
            ));
            spine.push_str(&format!("<itemref idref=\"{file}\"/>\n"));
            nav_items.push_str(&format!(
                "<li><a href=\"{file}\">{}</a></li>\n",
                escape_xml(title)
            ));
            chapters.push((file, xhtml(title, body)));
            *idx += 1;
        };

    if let Some((filename, _, _)) = cover {
        push_chapter(
            "Cover",
            &format!("<div style=\"text-align:center\"><img class=\"cover\" src=\"{filename}\" alt=\"Cover\"/></div>"),
            &mut chapters,
            &mut idx,
        );
    }

    let mut title_body = format!("<h1>{}</h1>\n", escape_xml(&work.title));
    if !opts.author.trim().is_empty() {
        title_body.push_str(&format!("<p><em>{}</em></p>\n", escape_xml(opts.author.trim())));
    }
    push_chapter(&work.title, &title_body, &mut chapters, &mut idx);

    for part in &work.parts {
        let mut body = format!("<h1>{}</h1>\n", escape_xml(&part.title));
        for chapter in &part.chapters {
            body.push_str(&format!(
                "<h2>Kapitel {}: {}</h2>\n",
                chapter.number,
                escape_xml(&chapter.title)
            ));
            for scene in &chapter.scenes {
                if !scene.title.is_empty() {
                    body.push_str(&format!("<h3>{}</h3>\n", escape_xml(&scene.title)));
                }
                body.push_str(&paragraph_html(&scene.text));
            }
        }
        push_chapter(&part.title, &body, &mut chapters, &mut idx);
    }

    let creator_xml = if !opts.author.trim().is_empty() {
        format!("<dc:creator>{}</dc:creator>\n", escape_xml(opts.author.trim()))
    } else {
        String::new()
    };
    let cover_meta = if cover.is_some() {
        "<meta name=\"cover\" content=\"cover-image\"/>\n"
    } else {
        ""
    };

    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\">\n\
         <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
         <dc:title>{}</dc:title>\n{creator_xml}<dc:language>de</dc:language>\n\
         <dc:identifier id=\"uid\">{}</dc:identifier>\n{cover_meta}\
         </metadata>\n<manifest>\n<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n{manifest}</manifest>\n\
         <spine>{spine}</spine>\n</package>\n",
        escape_xml(&work.title),
        work.id
    );
    let nav = xhtml(
        "Inhalt",
        &format!("<nav epub:type=\"toc\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><h1>Inhalt</h1><ul>\n{nav_items}</ul></nav>\n"),
    );
    (opf, nav, chapters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorenwerkstatt_core::{Chapter, Part, Scene};

    fn sample() -> Work {
        let mut w = Work::new(autorenwerkstatt_core::WorkKind::Novel, "Test & Titel");
        let mut scene = Scene::new("Anfang");
        scene.text = "Er kam.\n\nSie ging.".into();
        let mut chapter = Chapter::new("K1", 1);
        chapter.scenes.push(scene);
        let mut part = Part::new("Teil <1>", 1);
        part.chapters.push(chapter);
        w.parts.push(part);
        w
    }

    #[test]
    fn epub_is_valid_zip_with_mimetype_first() {
        let bytes = to_epub(&sample()).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
        let mut cursor = std::io::Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(&mut cursor).unwrap();
        assert_eq!(archive.by_index(0).unwrap().name(), "mimetype");
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(names.contains(&"META-INF/container.xml".to_string()));
        assert!(names.contains(&"OEBPS/content.opf".to_string()));
        assert!(names.contains(&"OEBPS/nav.xhtml".to_string()));
        assert!(names.iter().any(|n| n.starts_with("OEBPS/ch")));
        let mut opf = String::new();
        use std::io::Read;
        archive
            .by_name("OEBPS/content.opf")
            .unwrap()
            .read_to_string(&mut opf)
            .unwrap();
        assert!(opf.contains("Test &amp; Titel"));
    }
}
