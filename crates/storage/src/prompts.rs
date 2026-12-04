//! Prompt-Bibliothek: wiederverwendbare KI-Vorlagen im Projekt (`prompts.json`).
//! Platzhalter in `template`/`system` werden per `render` ersetzt (z. B. „{scene}“).

use super::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const PROMPTS_FILE: &str = "prompts.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptTemplate {
    pub name: String,
    pub system: Option<String>,
    pub template: String,
}

pub fn load_prompts(root: &Path) -> Result<Vec<PromptTemplate>> {
    let path = root.join(PROMPTS_FILE);
    if !path.is_file() {
        return Ok(default_prompts());
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

pub fn save_prompts(root: &Path, prompts: &[PromptTemplate]) -> Result<()> {
    std::fs::write(root.join(PROMPTS_FILE), serde_json::to_string_pretty(prompts)?)?;
    Ok(())
}

pub fn default_prompts() -> Vec<PromptTemplate> {
    vec![
        PromptTemplate {
            name: "Szene zusammenfassen".into(),
            system: Some("Sei präzise und knapp.".into()),
            template: "Fasse folgende Szene in 3 Sätzen zusammen:\n\n{scene}".into(),
        },
        PromptTemplate {
            name: "Stil-Feedback".into(),
            system: Some("Du bist ein strenger, aber fairer Lektor.".into()),
            template: "Gib konstruktives Stil-Feedback zu diesem Textausschnitt:\n\n{scene}".into(),
        },
        PromptTemplate {
            name: "Dialog schärfen".into(),
            system: None,
            template: "Mache folgende Dialogstelle glaubwürdiger:\n\n{scene}".into(),
        },
    ]
}

/// Ersetzt „{name}“-Platzhalter; unbekannte Platzhalter bleiben stehen.
pub fn render(template: &str, vars: &HashMap<String, String>) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_render() {
        let prompts = default_prompts();
        assert_eq!(prompts.len(), 3);
        let mut vars = HashMap::new();
        vars.insert("scene".to_string(), "Es regnete.".to_string());
        let out = render(&prompts[0].template, &vars);
        assert!(out.contains("Es regnete."));
        assert!(!out.contains("{scene}"));
    }

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("aw-prompts-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = default_prompts();
        p.push(PromptTemplate {
            name: "Eigen".into(),
            system: None,
            template: "Hallo {name}".into(),
        });
        save_prompts(&dir, &p).unwrap();
        let loaded = load_prompts(&dir).unwrap();
        assert_eq!(loaded.len(), 4);
        std::fs::remove_dir_all(&dir).ok();
    }
}
