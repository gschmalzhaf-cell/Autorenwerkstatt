//! Wörterbuch-basierte Rechtschreibprüfung (pure Rust): Wortliste laden
//! (eine Wortform pro Zeile, kleingeschrieben, `#` kommentiert) und Tokens
//! prüfen; Vorschläge per begrenzter Edit-Distanz. Kombiniert in Phase 4
//! mit nlprule (Grammatik) und der optionalen LLM-Schleife.

use super::Issue;
use std::collections::HashSet;
use std::path::Path;

pub struct Dictionary {
    words: HashSet<String>,
}

impl Dictionary {
    pub fn from_str(content: &str) -> Self {
        let words = content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.to_lowercase())
            .collect();
        Dictionary { words }
    }

    pub fn from_file(path: &Path) -> std::io::Result<Self> {
        Ok(Self::from_str(&std::fs::read_to_string(path)?))
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(&word.to_lowercase())
    }

    /// Prüft alle alphabetischen Tokens; Eigennamen (groß mid-sentence)
    /// und offensichtliche Namen am Satzanfang werden nicht als Fehler
    /// gewertet, wenn sie großgeschrieben sind.
    pub fn check(&self, text: &str) -> Vec<Issue> {
        let mut issues = Vec::new();
        let bytes = text.as_bytes();
        let mut i = 0;
        let mut sentence_start = true;
        while i < bytes.len() {
            let c = text[i..].chars().next().unwrap();
            if c.is_alphabetic() {
                let start = i;
                let mut j = i + c.len_utf8();
                while j < bytes.len() {
                    let cj = text[j..].chars().next().unwrap();
                    if cj.is_alphabetic() || cj == '-' || cj == '\'' {
                        j += cj.len_utf8();
                    } else {
                        break;
                    }
                }
                let word = &text[start..j];
                let lower = word.to_lowercase();
                let capitalized = word.chars().next().unwrap().is_uppercase();
                if !self.words.contains(&lower) && !(capitalized && !sentence_start) {
                    issues.push(Issue {
                        offset: start,
                        len: j - start,
                        message: format!("Unbekanntes Wort: „{word}“"),
                        suggestions: self.suggest(&lower),
                    });
                }
                i = j;
                sentence_start = false;
            } else {
                if matches!(c, '.' | '!' | '?' | ':' | ';' | '\n') {
                    sentence_start = true;
                }
                i += c.len_utf8();
            }
        }
        issues
    }

    /// Vorschläge per Levenshtein-Distanz <= 2 (gedeckelt, damit es schnell bleibt).
    pub fn suggest(&self, word: &str) -> Vec<String> {
        let word_chars = word.chars().count();
        let mut out: Vec<(String, usize)> = self
            .words
            .iter()
            .filter(|w| w.chars().count().abs_diff(word_chars) <= 2)
            .map(|w| (w.clone(), levenshtein_capped(word, w, 3)))
            .filter(|(_, d)| *d <= 2)
            .collect();
        out.sort_by_key(|(_, d)| *d);
        out.into_iter().take(5).map(|(w, _)| w).collect()
    }
}

pub fn levenshtein_capped(a: &str, b: &str, cap: usize) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if (a.len() as isize - b.len() as isize).unsigned_abs() > cap {
        return cap + 1;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        let mut row_min = cur[0];
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            row_min = row_min.min(cur[j]);
        }
        if row_min > cap {
            return cap + 1;
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDLIST: &str = "# Kommentar\nder\ndie\ndas\nhaus\ngehen\nschön\nist\nsteht\nhier\n";

    #[test]
    fn finds_unknown_word_with_suggestion() {
        let dict = Dictionary::from_str(WORDLIST);
        let issues = dict.check("Das haus ist shön.");
        assert_eq!(issues.len(), 1);
        assert_eq!(text_at("Das haus ist shön.", &issues[0]), "shön");
        assert!(issues[0].suggestions.contains(&"schön".to_string()));
    }

    #[test]
    fn capitalized_mid_sentence_is_allowed() {
        let dict = Dictionary::from_str(WORDLIST);
        let issues = dict.check("Das Haus Berlin steht hier.");
        assert!(issues.is_empty());
    }

    #[test]
    fn sentence_start_capital_checked() {
        let dict = Dictionary::from_str(WORDLIST);
        let issues = dict.check("Xyz ist hier.");
        assert_eq!(issues.len(), 1);
    }

    #[test]
    fn levenshtein() {
        assert_eq!(levenshtein_capped("haus", "haus", 3), 0);
        assert_eq!(levenshtein_capped("haus", "maus", 3), 1);
        assert_eq!(levenshtein_capped("abc", "xyz", 3), 3);
        assert_eq!(levenshtein_capped("abc", "abcdefgh", 3), 4); // gedeckelt: cap+1
        assert_eq!(levenshtein_capped("abc", "abcdefgh", 10), 5);
    }

    fn text_at<'a>(text: &'a str, issue: &Issue) -> &'a str {
        &text[issue.offset..issue.offset + issue.len]
    }
}
