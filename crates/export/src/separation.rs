//! Trenn-Prüfliste (Wolf-Schneider-Regeln, Auszug): prüft vorhandene
//! Silbentrennungen am Zeilenende auf typische Verstöße.

use super::ExportError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeparationIssue {
    pub line_no: usize,
    pub text: String,
    pub message: String,
}

/// Regeln:
/// - nie nach einem einzelnen Buchstaben trennen („a-ber")
/// - nie „-“-Rest allein am Zeilenende ohne Wort
/// - ck nie trennen (Wolf-Schneider: „Zu-cker“, nicht „Zuk-ker“)
pub fn check_separations(text: &str) -> Result<Vec<SeparationIssue>, ExportError> {
    let mut issues = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim_end();
        if let Some(stripped) = trimmed.strip_suffix('-') {
            let first_part = stripped.rsplit('-').next().unwrap_or(stripped);
            let last_word: String = first_part
                .chars()
                .rev()
                .take_while(|c| c.is_alphabetic())
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if last_word.chars().count() == 1 {
                issues.push(SeparationIssue {
                    line_no: i + 1,
                    text: trimmed.to_string(),
                    message: format!("Trennung nach einem einzelnen Buchstaben („{last_word}-“)"),
                });
            }
            if trimmed.ends_with("c-") {
                issues.push(SeparationIssue {
                    line_no: i + 1,
                    text: trimmed.to_string(),
                    message: "„ck“ wird nicht getrennt (Wolf-Schneider)".to_string(),
                });
            }
            if trimmed.ends_with("--") {
                issues.push(SeparationIssue {
                    line_no: i + 1,
                    text: trimmed.to_string(),
                    message: "Doppelter Trennstrich am Zeilenende".to_string(),
                });
            }
        }
    }
    Ok(issues)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_bad_separations() {
        let text = "Er ging a-\nber das Zuc-\nker fiel.\nGut-\nseitig.";
        let issues = check_separations(text).unwrap();
        let msgs: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
        assert!(msgs.iter().any(|m| m.contains("einzelnen Buchstaben")));
        assert!(msgs.iter().any(|m| m.contains("ck")));
        assert!(!msgs.iter().any(|m| m.contains("Doppelter")));
        assert_eq!(issues.len(), 2);
    }
}
