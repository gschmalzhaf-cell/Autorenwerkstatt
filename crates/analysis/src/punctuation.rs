//! Naive Satzeichen-Regeln als Review-Vorschläge (Phase 4, LLM-Schritt folgt).
//! Liefert nie automatische Änderungen, sondern nur Issues mit Vorschlägen.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub offset: usize,
    pub len: usize,
    pub message: String,
    pub suggestions: Vec<String>,
}

/// Subjunktionen, die einen Nebensatz einleiten und ein Komma verlangen.
const SUBORDINATORS: [&str; 12] = [
    "dass", "weil", "obwohl", "als", "wenn", "bevor", "nachdem", "während", "seit", "da",
    "falls", "sobald",
];

/// Prüft ein fehlendes Komma vor Nebensatz-Einleitungen und doppelte Leerzeichen.
pub fn check(text: &str) -> Vec<Issue> {
    let mut issues = Vec::new();
    let lower = text.to_lowercase();
    for sub in SUBORDINATORS {
        let needle = format!(" {sub} ");
        let mut from = 0;
        while let Some(pos) = lower[from..].find(&needle).map(|p| p + from) {
            let word_start = pos + 1;
            // Prüfen, ob unmittelbar vor dem Wort bereits ein Komma steht.
            let before = text[..word_start].trim_end();
            if !before.ends_with(',') && before.ends_with(|c: char| c.is_alphanumeric()) {
                issues.push(Issue {
                    offset: before.len(),
                    len: 0,
                    message: format!("Fehlendes Komma vor Nebensatz mit „{sub}“"),
                    suggestions: vec![format!("{before}, {sub}")],
                });
            }
            from = pos + needle.len();
        }
    }
    // Doppelte Leerzeichen (nicht am Zeilenanfang).
    let mut from = 1;
    while let Some(pos) = text[from..].find("  ").map(|p| p + from) {
        issues.push(Issue {
            offset: pos,
            len: 2,
            message: "Doppeltes Leerzeichen".to_string(),
            suggestions: vec![" ".to_string()],
        });
        from = pos + 2;
    }
    issues.sort_by_key(|i| i.offset);
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_comma_before_dass() {
        let issues = check("Er wusste dass sie kam.");
        assert!(issues
            .iter()
            .any(|i| i.message.contains("dass") && i.suggestions[0].contains(", dass")));
    }

    #[test]
    fn existing_comma_is_fine() {
        let issues = check("Er wusste, dass sie kam.");
        assert!(!issues.iter().any(|i| i.message.contains("dass")));
    }

    #[test]
    fn double_space() {
        let issues = check("Wort  mit Lücke.");
        assert!(issues.iter().any(|i| i.message.contains("Doppeltes Leerzeichen")));
    }
}
