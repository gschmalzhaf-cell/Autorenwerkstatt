//! App-weite Einstellungen (`settings.json` im Konfig-Verzeichnis), nicht
//! projektspezifisch. "Ein-Klick": Settings speichern und Router + lokales
//! Modell sofort anwenden.

use super::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const SETTINGS_FILE: &str = "settings.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Mistral-API-Key (Bearer). Leer = Mistral deaktiviert.
    pub mistral_api_key: String,
    pub mistral_model: String,
    /// Lokale KI (llama-cpp-2) aktiv.
    pub use_local: bool,
    /// Pfad zur GGUF-Datei; leer = Standardmodell (Auto-Download).
    pub local_model_file: String,
    pub auto_download_model: bool,
    pub n_gpu_layers: u32,
    /// Bevorzugter Provider je Task (snake_case), z. B. punctuation_review -> local.
    pub routing: HashMap<String, String>,
    pub dict_path: String,
    pub thesaurus_path: String,
    pub nlprule_rules_path: String,
    pub nlprule_tokenizer_path: String,
    pub dark_mode: bool,
    pub focus_mode: bool,
    pub daily_word_goal: u64,
    /// Beim App-Start automatisch nach GitHub-Releases suchen.
    pub auto_check_updates: bool,
    /// Zuletzt geöffnetes Projektverzeichnis.
    pub last_project_path: String,
    /// Auto-Save-Intervall in Sekunden (0 = deaktiviert).
    pub autosave_interval_secs: u64,
    /// Deutsche Anführungszeichen („…“) beim Tippen automatisch setzen.
    pub smart_quotes: bool,
    /// Schreibmaschinen-Modus (Cursor bleibt vertikal zentriert).
    pub typewriter_mode: bool,
    /// Inline-Markierungen für Satzeichen/Füllwörter/Rechtschreibung im Editor.
    pub inline_highlights: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut routing = HashMap::new();
        routing.insert("punctuation_review".to_string(), "local".to_string());
        routing.insert("dialogue_attribution".to_string(), "local".to_string());
        routing.insert("style_feedback".to_string(), "mistral".to_string());
        routing.insert("character_extraction".to_string(), "mistral".to_string());
        routing.insert("glossary_extraction".to_string(), "mistral".to_string());
        AppSettings {
            mistral_api_key: String::new(),
            mistral_model: "mistral-small-latest".to_string(),
            use_local: false,
            local_model_file: String::new(),
            auto_download_model: true,
            n_gpu_layers: 0,
            routing,
            dict_path: String::new(),
            thesaurus_path: String::new(),
            nlprule_rules_path: String::new(),
            nlprule_tokenizer_path: String::new(),
            dark_mode: true,
            focus_mode: false,
            daily_word_goal: 500,
            auto_check_updates: true,
            last_project_path: String::new(),
            autosave_interval_secs: 30,
            smart_quotes: true,
            typewriter_mode: false,
            inline_highlights: true,
        }
    }
}

pub fn load_settings(dir: &Path) -> Result<AppSettings> {
    let path = dir.join(SETTINGS_FILE);
    if !path.is_file() {
        return Ok(AppSettings::default());
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

pub fn save_settings(dir: &Path, settings: &AppSettings) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(SETTINGS_FILE), serde_json::to_string_pretty(settings)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("aw-settings-{}", uuid::Uuid::new_v4()));
        let s = load_settings(&dir).unwrap();
        assert_eq!(s.mistral_model, "mistral-small-latest");
        assert!(s.dark_mode);
        assert_eq!(s.routing.get("punctuation_review").unwrap(), "local");
        let mut s2 = s.clone();
        s2.mistral_api_key = "sk-test".into();
        s2.use_local = true;
        save_settings(&dir, &s2).unwrap();
        let loaded = load_settings(&dir).unwrap();
        assert_eq!(loaded.mistral_api_key, "sk-test");
        assert!(loaded.use_local);
        std::fs::remove_dir_all(&dir).ok();
    }
}
