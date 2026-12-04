//! Erkennung wörtlicher Rede anhand von Anführungszeichen.
//! Unterstützt deutsche („…“), englische ("…"), französische («…») und
//! einfache ('…') Paare. Reiner Vorfilter – die Sprecher-Zuordnung macht
//! später der LLM-Schritt.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotePair {
    pub open: char,
    pub close: char,
}

pub const QUOTE_PAIRS: [QuotePair; 4] = [
    QuotePair { open: '„', close: '“' },
    QuotePair { open: '"', close: '"' },
    QuotePair { open: '«', close: '»' },
    QuotePair { open: '‚', close: '‘' },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueSpan {
    /// Byte-Offset des öffnenden Zeichens.
    pub start: usize,
    /// Byte-Offset hinter dem schließenden Zeichen.
    pub end: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnclosedQuote {
    pub offset: usize,
    pub quote: char,
}

/// Findet alle geschlossenen Rede-Spannen und alle ungeschlossenen Zeichen.
pub fn scan(text: &str) -> (Vec<DialogueSpan>, Vec<UnclosedQuote>) {
    let mut spans = Vec::new();
    let mut unclosed = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = text[i..].chars().next().unwrap();
        let clen = c.len_utf8();
        if let Some(pair) = QUOTE_PAIRS.iter().find(|p| p.open == c) {
            // Suche das passende schließende Zeichen.
            let mut j = i + clen;
            let mut found = None;
            while j < bytes.len() {
                let cj = text[j..].chars().next().unwrap();
                if cj == pair.close {
                    found = Some(j + cj.len_utf8());
                    break;
                }
                j += cj.len_utf8();
            }
            match found {
                Some(end) => {
                    spans.push(DialogueSpan {
                        start: i,
                        end,
                        text: text[i..end].to_string(),
                    });
                    i = end;
                }
                None => {
                    unclosed.push(UnclosedQuote { offset: i, quote: c });
                    i += clen;
                }
            }
        } else {
            i += clen;
        }
    }
    (spans, unclosed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_german_quotes() {
        let (spans, unclosed) = scan("Er sagte: „Hallo du!“ und ging.");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].text, "„Hallo du!“");
        assert!(unclosed.is_empty());
    }

    #[test]
    fn detects_unclosed() {
        let (spans, unclosed) = scan("Sie rief: „Alles klar?");
        assert!(spans.is_empty());
        assert_eq!(unclosed.len(), 1);
        assert_eq!(unclosed[0].quote, '„');
    }

    #[test]
    fn nested_english_quotes() {
        // Gleiche Paarung verschachtelt nicht; die äußere Klammer gewinnt.
        let (spans, _) = scan(r#"He said "she said „hi“ loudly" today"#);
        assert_eq!(spans.len(), 1);
        assert!(spans[0].text.contains("„hi“"));
    }
}
