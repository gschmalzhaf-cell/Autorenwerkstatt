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
    let same_len = lower.len() == text.len();
    for sub in SUBORDINATORS {
        let needle = format!(" {sub} ");
        let mut from = 0;
        while from < lower.len() {
            let Some(rel) = lower[from..].find(&needle) else {
                break;
            };
            let pos = from + rel;
            let word_start = pos + 1;
            let word_end = word_start + sub.len();
            if same_len
                && text.is_char_boundary(word_start)
                && text.is_char_boundary(word_end)
            {
                // Prüfen, ob unmittelbar vor dem Wort bereits ein Komma steht.
                let before = text[..word_start].trim_end();
                if !before.ends_with(',') && before.ends_with(|c: char| c.is_alphanumeric()) {
                    let span_start = before.len();
                    issues.push(Issue {
                        offset: span_start,
                        len: word_end - span_start,
                        message: format!("Fehlendes Komma vor Nebensatz mit „{sub}“"),
                        suggestions: vec![format!(", {sub}")],
                    });
                }
            }
            from = pos + needle.len();
        }
    }
    // Doppelte Leerzeichen (nicht am Zeilenanfang), UTF-8-sicher.
    let mut from = text.chars().next().map(|c| c.len_utf8()).unwrap_or(0);
    while from < text.len() {
        let Some(rel) = text[from..].find("  ") else {
            break;
        };
        let pos = from + rel;
        // Einrückungen direkt nach Zeilenumbruch ignorieren.
        if !text[..pos].ends_with('\n') {
            issues.push(Issue {
                offset: pos,
                len: 2,
                message: "Doppeltes Leerzeichen".to_string(),
                suggestions: vec![" ".to_string()],
            });
        }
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
        let text = "Er wusste dass sie kam.";
        let issues = check(text);
        let issue = issues
            .iter()
            .find(|i| i.message.contains("dass"))
            .expect("dass issue expected");
        assert_eq!(issue.suggestions[0], ", dass");
        // Sicherstellen, dass das Ersetzen des Spans den Satz korrekt repariert.
        let mut fixed = text.to_string();
        fixed.replace_range(issue.offset..issue.offset + issue.len, &issue.suggestions[0]);
        assert_eq!(fixed, "Er wusste, dass sie kam.");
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

    #[test]
    fn handles_empty_and_leading_multibyte_utf8() {
        assert!(check("").is_empty());
        let issues = check("„Hallo  Welt!“");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].message, "Doppeltes Leerzeichen");
    }
}
