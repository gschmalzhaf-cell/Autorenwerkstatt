//! Auto-Download eines deutschen GGUF-Modells von Hugging Face mit
//! Fortschritts-Callback. Läuft ohne Feature-Flag, damit die Auswahllogik
//! (Quantisierung nach RAM) testbar bleibt.

use super::{AiError, Result};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSpec {
    pub name: &'static str,
    pub repo: &'static str,
    pub file: &'static str,
}

impl ModelSpec {
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/main/{}",
            self.repo, self.file
        )
    }

    pub fn filename(&self) -> &'static str {
        self.file
    }
}

/// Standard-Modell: deutschsprachiges 7B-Chat-Modell (LeoLM), Q4_K_M.
pub const DEFAULT_MODEL: ModelSpec = ModelSpec {
    name: "leo-hessianai-7b-chat",
    repo: "LeoLM/leo-hessianai-7b-chat-GGUF",
    file: "leo-hessianai-7b-chat.Q4_K_M.gguf",
};

/// Wählt die Quantisierung anhand des verfügbaren RAM.
pub fn pick_quantization(ram_gb: u64) -> &'static str {
    if ram_gb >= 24 {
        "Q8_0"
    } else if ram_gb >= 16 {
        "Q5_K_M"
    } else if ram_gb >= 10 {
        "Q4_K_M"
    } else {
        "Q3_K_M"
    }
}

/// Verfügbarer RAM in GiB (Linux: MemAvailable aus /proc/meminfo, sonst 8).
pub fn available_ram_gb() -> u64 {
    #[cfg(target_os = "linux")]
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemAvailable:") {
                if let Some(kb) = rest
                    .trim()
                    .strip_suffix("kB")
                    .and_then(|v| v.trim().parse::<u64>().ok())
                {
                    return kb / (1024 * 1024);
                }
            }
        }
    }
    8
}

/// Lädt das Modell nach `dest_dir` (idempotent: vorhandene Datei wird genutzt).
/// `on_progress` erhält Werte in 0.0..=1.0. Unfertige Downloads landen in
/// einer `.part`-Datei und werden atomar verschoben.
pub async fn download_model(
    spec: &ModelSpec,
    dest_dir: &Path,
    mut on_progress: impl FnMut(f32),
) -> Result<PathBuf> {
    tokio::fs::create_dir_all(dest_dir).await.map_err(|e| {
        AiError::ProviderUnavailable {
            provider: "local-download".into(),
            message: e.to_string(),
        }
    })?;
    let final_path = dest_dir.join(spec.filename());
    if final_path.is_file() {
        on_progress(1.0);
        return Ok(final_path);
    }
    let part_path = dest_dir.join(format!("{}.part", spec.filename()));

    let client = reqwest::Client::new();
    let resp = client.get(spec.url()).send().await.map_err(|e| {
        AiError::ProviderUnavailable {
            provider: "local-download".into(),
            message: e.to_string(),
        }
    })?;
    let status = resp.status();
    if !status.is_success() {
        return Err(AiError::Http {
            provider: "local-download".into(),
            status: Some(status.as_u16()),
            message: format!("Download fehlgeschlagen für {}", spec.url()),
        });
    }
    let total = resp.content_length().unwrap_or(0);

    let mut file = tokio::fs::File::create(&part_path).await.map_err(|e| {
        AiError::ProviderUnavailable {
            provider: "local-download".into(),
            message: e.to_string(),
        }
    })?;
    let mut received: u64 = 0;
    let mut stream = resp.bytes_stream();
    use futures_util::StreamExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| AiError::ProviderUnavailable {
            provider: "local-download".into(),
            message: e.to_string(),
        })?;
        file.write_all(&chunk).await.map_err(|e| AiError::ProviderUnavailable {
            provider: "local-download".into(),
            message: e.to_string(),
        })?;
        received += chunk.len() as u64;
        if total > 0 {
            on_progress((received as f64 / total as f64).min(1.0) as f32);
        }
    }
    file.flush().await.map_err(|e| AiError::ProviderUnavailable {
        provider: "local-download".into(),
        message: e.to_string(),
    })?;
    drop(file);
    tokio::fs::rename(&part_path, &final_path).await.map_err(|e| {
        AiError::ProviderUnavailable {
            provider: "local-download".into(),
            message: e.to_string(),
        }
    })?;
    on_progress(1.0);
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_is_huggingface_resolve() {
        let url = DEFAULT_MODEL.url();
        assert!(url.starts_with("https://huggingface.co/LeoLM/leo-hessianai-7b-chat-GGUF/resolve/main/"));
        assert!(url.ends_with(".gguf"));
    }

    #[test]
    fn quantization_by_ram() {
        assert_eq!(pick_quantization(32), "Q8_0");
        assert_eq!(pick_quantization(24), "Q8_0");
        assert_eq!(pick_quantization(16), "Q5_K_M");
        assert_eq!(pick_quantization(10), "Q4_K_M");
        assert_eq!(pick_quantization(8), "Q3_K_M");
        assert_eq!(pick_quantization(4), "Q3_K_M");
    }
}
