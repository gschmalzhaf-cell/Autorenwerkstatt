//! Integrierter GitHub-Releases-Updater: prüft auf neue Releases,
//! vergleicht SemVer, lädt den passenden Installer mit Fortschrittsanzeige
//! herunter und startet ihn direkt.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;

pub const GITHUB_OWNER: &str = "gschmalzhaf-cell";
pub const GITHUB_REPO: &str = "Autorenwerkstatt";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_name: String,
    pub release_notes: String,
    pub published_at: String,
    pub html_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    published_at: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Parst eine Versionsangabe wie "app-v0.2.0", "v0.2.0" oder "0.2.0-beta" zu (major, minor, patch).
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw
        .trim()
        .strip_prefix("app-v")
        .or_else(|| raw.trim().strip_prefix('v'))
        .unwrap_or(raw.trim());
    let core = trimmed.split('-').next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Prüft, ob `latest` neuer als `current` ist.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Wählt das am besten passende Release-Asset für das aktuelle Betriebssystem.
fn pick_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    #[cfg(target_os = "windows")]
    let preferred: &[&str] = &["-setup.exe", ".exe", ".msi"];
    #[cfg(target_os = "macos")]
    let preferred: &[&str] = &[".dmg", ".app.tar.gz"];
    #[cfg(target_os = "linux")]
    let preferred: &[&str] = &[".AppImage", ".deb", ".rpm"];

    for ext in preferred {
        if let Some(a) = assets
            .iter()
            .find(|a| a.name.to_lowercase().ends_with(&ext.to_lowercase()))
        {
            return Some(a);
        }
    }
    None
}

/// Fragt das neueste GitHub-Release ab und vergleicht mit `CURRENT_VERSION`.
pub async fn check_for_update() -> Result<UpdateInfo, String> {
    let url = format!(
        "https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest"
    );
    let client = reqwest::Client::builder()
        .user_agent(format!("Autorenwerkstatt/{CURRENT_VERSION}"))
        .build()
        .map_err(|e| format!("HTTP-Client-Fehler: {e}"))?;

    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Update-Prüfung fehlgeschlagen (Netzwerk): {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub API antwortete mit Status {}",
            resp.status()
        ));
    }

    let release: GitHubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Antwort konnte nicht gelesen werden: {e}"))?;

    let latest_clean = release
        .tag_name
        .strip_prefix("app-v")
        .or_else(|| release.tag_name.strip_prefix('v'))
        .unwrap_or(&release.tag_name)
        .to_string();

    let asset = pick_asset(&release.assets);

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: latest_clean.clone(),
        update_available: is_newer(CURRENT_VERSION, &latest_clean),
        release_name: if release.name.is_empty() {
            format!("Autorenwerkstatt v{latest_clean}")
        } else {
            release.name
        },
        release_notes: release.body,
        published_at: release.published_at,
        html_url: release.html_url,
        download_url: asset.map(|a| a.browser_download_url.clone()),
        asset_name: asset.map(|a| a.name.clone()),
    })
}

/// Lädt den Installer mit Fortschritts-Callback (0.0..=1.0) ins Temp-Verzeichnis herunter.
pub async fn download_installer<F>(
    download_url: &str,
    asset_name: &str,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(f32),
{
    let safe_name = PathBuf::from(asset_name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Autorenwerkstatt-Update.exe")
        .to_string();
    let dest = std::env::temp_dir().join(safe_name);

    let client = reqwest::Client::builder()
        .user_agent(format!("Autorenwerkstatt/{CURRENT_VERSION}"))
        .build()
        .map_err(|e| format!("HTTP-Client-Fehler: {e}"))?;

    let resp = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Download fehlgeschlagen: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download-Fehler: HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&dest)
        .await
        .map_err(|e| format!("Zieldatei konnte nicht erstellt werden: {e}"))?;

    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    on_progress(0.0);
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Download unterbrochen: {e}"))?;
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("Schreibfehler: {e}"))?;
        downloaded += bytes.len() as u64;
        if total > 0 {
            on_progress((downloaded as f32 / total as f32).min(1.0));
        }
    }
    file.flush()
        .await
        .map_err(|e| format!("Flush-Fehler: {e}"))?;
    on_progress(1.0);
    Ok(dest)
}

/// Startet den heruntergeladenen Installer betriebssystemspezifisch.
pub fn launch_installer(path: &PathBuf) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let res = if ext == "msi" {
            std::process::Command::new("msiexec")
                .arg("/i")
                .arg(path)
                .spawn()
        } else {
            std::process::Command::new(path).spawn()
        };
        res.map_err(|e| format!("Installer konnte nicht gestartet werden: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Installer konnte nicht geöffnet werden: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Installer konnte nicht geöffnet werden: {e}"))?;
        Ok(())
    }
}

/// Öffnet eine URL im Standard-Browser des Systems.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map_err(|e| format!("Browser konnte nicht geöffnet werden: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Browser konnte nicht geöffnet werden: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Browser konnte nicht geöffnet werden: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison() {
        assert_eq!(parse_semver("app-v0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_semver("v1.12.3"), Some((1, 12, 3)));
        assert_eq!(parse_semver("0.1.0-rc1"), Some((0, 1, 0)));
        assert!(is_newer("0.1.0", "app-v0.2.0"));
        assert!(is_newer("0.2.0", "v1.0.0"));
        assert!(!is_newer("0.2.0", "app-v0.2.0"));
        assert!(!is_newer("0.2.0", "app-v0.1.9"));
    }
}
