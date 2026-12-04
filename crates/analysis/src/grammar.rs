//! Grammatikprüfung über nlprule (LanguageTool-Ressourcen als .bin).
//! Nur mit Feature `nlprule-grammar` kompiliert; die Binärdaten werden
//! separat bezogen (nlprule-build / GitHub-Releases) und zur Laufzeit
//! geladen – kein Build-time-Download nötig.

use super::Issue;
use nlprule::{Rules, Tokenizer};
use std::path::Path;

pub struct GrammarChecker {
    rules: Rules,
    tokenizer: Tokenizer,
}

impl GrammarChecker {
    pub fn from_files(rules_path: &Path, tokenizer_path: &Path) -> Result<Self, String> {
        let rules = Rules::new(rules_path).map_err(|e| format!("Rules laden: {e}"))?;
        let tokenizer =
            Tokenizer::new(tokenizer_path).map_err(|e| format!("Tokenizer laden: {e}"))?;
        Ok(GrammarChecker { rules, tokenizer })
    }

    /// Alle Regel-Treffer als Review-Vorschläge (nie automatische Änderung).
    pub fn check(&self, text: &str) -> Vec<Issue> {
        self.rules
            .suggest(text, &self.tokenizer)
            .iter()
            .map(|s| {
                let span = s.span().char().clone();
                Issue {
                    offset: span.start,
                    len: span.end.saturating_sub(span.start),
                    message: format!("{} [{}]", s.message(), s.source()),
                    suggestions: s.replacements().iter().map(|r| r.to_string()).collect(),
                }
            })
            .collect()
    }
}
