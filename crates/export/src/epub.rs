//! EPUB-3-Export als echtes ZIP (mimetype zuerst, unkomprimiert).

use autorenwerkstatt_core::Work;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const COMPRESSION: zip::CompressionMethod = zip::CompressionMethod::Stored;

pub fn to_epub(work: &Work) -> Result<Vec<u8>, super::ExportError> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default().compression_method(COMPRESSION);
        zip.start_file("mimetype", opts).map_err(epub_err)?;
        zip.write_all(b"application/epub+zip").map_err(epub_err)?;

        zip.start_file("META-INF/container.xml", opts).map_err(epub_err)?;
        zip.write_all(CONTAINER_XML.as_bytes()).map_err(epub_err)?;

        let (opf, nav, chapters) = build_documents(work);
        zip.start_file("OEBPS/content.opf", opts).map_err(epub_err)?;
        zip.write_all(opf.as_bytes()).map_err(epub_err)?;
        zip.start_file("OEBPS/nav.xhtml", opts).map_err(epub_err)?;
        zip.write_all(nav.as_bytes()).map_err(epub_err)?;
        for (name, content) in chapters {
            zip.start_file(format!("OEBPS/{name}"), opts).map_err(epub_err)?;
            zip.write_all(content.as_bytes()).map_err(epub_err)?;
        }
        zip.finish().map_err(epub_err)?;
    }
    Ok(buf.into_inner())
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
         <head><title>{}</title></head>\n<body>\n{}\n</body>\n</html>\n",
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

fn build_documents(work: &Work) -> (String, String, Vec<(String, String)>) {
    let mut chapters: Vec<(String, String)> = Vec::new();
    let mut manifest = String::new();
    let mut spine = String::new();
    let mut nav_items = String::new();
    let mut idx = 0;

    let mut push_chapter = |id: &str, title: &str, body: &str, chapters: &mut Vec<(String, String)>, idx: &mut usize| {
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
        let _ = id;
    };

    push_chapter("title", &work.title, &format!("<h1>{}</h1>\n", escape_xml(&work.title)), &mut chapters, &mut idx);
    for part in &work.parts {
        let mut body = format!("<h1>{}</h1>\n", escape_xml(&part.title));
        for chapter in &part.chapters {
            body.push_str(&format!("<h2>Kapitel {}</h2>\n", chapter.number));
            for scene in &chapter.scenes {
                if !scene.title.is_empty() {
                    body.push_str(&format!("<h3>{}</h3>\n", escape_xml(&scene.title)));
                }
                body.push_str(&paragraph_html(&scene.text));
            }
        }
        push_chapter(&part.id, &part.title, &body, &mut chapters, &mut idx);
    }

    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\">\n\
         <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
         <dc:title>{}</dc:title><dc:language>de</dc:language>\n\
         <dc:identifier id=\"uid\">{}</dc:identifier>\n\
         </metadata>\n<manifest>\n<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n{manifest}</manifest>\n\
         <spine>{spine}</spine>\n</package>\n",
        escape_xml(&work.title),
        work.id
    );
    let nav = xhtml(
        "Inhalt",
        &format!("<nav><h1>Inhalt</h1><ul>\n{nav_items}</ul></nav>\n"),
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
        let names: Vec<String> = (0..archive.len()).map(|i| archive.by_index(i).unwrap().name().to_string()).collect();
        assert!(names.contains(&"META-INF/container.xml".to_string()));
        assert!(names.contains(&"OEBPS/content.opf".to_string()));
        assert!(names.contains(&"OEBPS/nav.xhtml".to_string()));
        assert!(names.iter().any(|n| n.starts_with("OEBPS/ch")));
        // XML-Escaping im Titel
        let mut opf = String::new();
        use std::io::Read;
        archive.by_name("OEBPS/content.opf").unwrap().read_to_string(&mut opf).unwrap();
        assert!(opf.contains("Test &amp; Titel"));
    }
}
