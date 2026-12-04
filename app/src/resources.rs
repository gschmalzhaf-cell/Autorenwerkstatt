//! Ein-Klick-Download für deutsche Sprachressourcen:
//! Wörterbuch, OpenThesaurus und nlprule-Binärdaten (inkl. Entpacken).

use flate2::read::GzDecoder;
use futures_util::StreamExt;
use std::io::Read;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

pub const DICT_URL: &str =
    "https://raw.githubusercontent.com/davidak/wortliste/master/wortliste.txt";
pub const THESAURUS_URL: &str =
    "https://www.openthesaurus.de/export/OpenThesaurus-Textversion.zip";
pub const NLPRULE_RULES_URL: &str =
    "https://github.com/bminixhofer/nlprule/releases/download/0.6.4/de_rules.bin.gz";
pub const NLPRULE_TOKENIZER_URL: &str =
    "https://github.com/bminixhofer/nlprule/releases/download/0.6.4/de_tokenizer.bin.gz";

pub async fn download_resource<F>(
    kind: &str,
    resources_dir: &Path,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(f32),
{
    std::fs::create_dir_all(resources_dir)
        .map_err(|e| format!("Ressourcen-Ordner konnte nicht erstellt werden: {e}"))?;

    let (url, target_name, mode) = match kind {
        "dictionary" => (DICT_URL, "de_wortliste.txt", "raw"),
        "thesaurus" => (THESAURUS_URL, "openthesaurus.txt", "zip_txt"),
        "nlprule_rules" => (NLPRULE_RULES_URL, "de_rules.bin", "gzip"),
        "nlprule_tokenizer" => (NLPRULE_TOKENIZER_URL, "de_tokenizer.bin", "gzip"),
        other => return Err(format!("Unbekannter Ressourcentyp: {other}")),
    };

    let client = reqwest::Client::builder()
        .user_agent("Autorenwerkstatt/0.3.0")
        .build()
        .map_err(|e| format!("HTTP-Client-Fehler: {e}"))?;

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download fehlgeschlagen: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Server antwortete mit HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut raw = Vec::new();
    let mut stream = resp.bytes_stream();
    on_progress(0.0);
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Download unterbrochen: {e}"))?;
        raw.extend_from_slice(&bytes);
        if total > 0 {
            on_progress((raw.len() as f32 / total as f32).min(0.95));
        }
    }

    let dest = resources_dir.join(target_name);
    match mode {
        "raw" => {
            std::fs::write(&dest, &raw).map_err(|e| format!("Schreibfehler: {e}"))?;
        }
        "gzip" => {
            let mut decoder = GzDecoder::new(&raw[..]);
            let mut unpacked = Vec::new();
            decoder
                .read_to_end(&mut unpacked)
                .map_err(|e| format!("Gzip-Entpackfehler: {e}"))?;
            std::fs::write(&dest, &unpacked).map_err(|e| format!("Schreibfehler: {e}"))?;
        }
        "zip_txt" => {
            let cursor = std::io::Cursor::new(&raw);
            let mut archive =
                ZipArchive::new(cursor).map_err(|e| format!("ZIP-Entpackfehler: {e}"))?;
            let mut extracted = None;
            for i in 0..archive.len() {
                let mut f = archive
                    .by_index(i)
                    .map_err(|e| format!("ZIP-Eintrag-Fehler: {e}"))?;
                if f.name().to_lowercase().ends_with(".txt")
                    && !f.name().to_lowercase().contains("license")
                {
                    let mut buf = Vec::new();
                    f.read_to_end(&mut buf)
                        .map_err(|e| format!("ZIP-Lesefehler: {e}"))?;
                    extracted = Some(buf);
                    break;
                }
            }
            let data = extracted.ok_or("Keine .txt-Datei im OpenThesaurus-Archiv gefunden")?;
            std::fs::write(&dest, &data).map_err(|e| format!("Schreibfehler: {e}"))?;
        }
        _ => unreachable!(),
    }
    on_progress(1.0);
    Ok(dest)
}
