//! Stil-Metriken: Satzlängen-Rhythmus, Füllwörter, Adjektiv-Dichte,
//! wiederholte Satzanfänge.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const GERMAN_FILLERS: &[&str] = &[
    "irgendwie", "eigentlich", "halt", "eben", "nun", "wohl", "doch", "ja", "denn", "also",
    "irgendwann", "irgendwo", "quasi", "sozusagen", "praktisch", "grundsätzlich", "natürlich",
    "irgend", "regelrecht", "geradezu", "förmlich", "schlichtweg", "unbedingt", "irgendein",
    "irgendeine",
];

const ADJECTIVE_SUFFIXES: [&str; 8] = [
    "ig", "lich", "bar", "sam", "haft", "los", "voll", "reich",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StyleReport {
    pub word_count: usize,
    pub sentence_count: usize,
    pub avg_sentence_len: f64,
    pub sentence_len_stddev: f64,
    pub filler_hits: Vec<(String, usize)>,
    pub adjective_density: f64,
    pub repeated_sentence_starts: Vec<(String, usize)>,
}

pub fn analyze(text: &str) -> StyleReport {
    let words: Vec<&str> = text.split_whitespace().collect();
    let word_count = words.len();

    let sentences = split_sentences(text);
    let sentence_count = sentences.len();
    let lengths: Vec<f64> = sentences
        .iter()
        .map(|s| s.split_whitespace().count() as f64)
        .collect();
    let avg = if lengths.is_empty() {
        0.0
    } else {
        lengths.iter().sum::<f64>() / lengths.len() as f64
    };
    let variance = if lengths.is_empty() {
        0.0
    } else {
        lengths.iter().map(|l| (l - avg).powi(2)).sum::<f64>() / lengths.len() as f64
    };

    let mut filler: HashMap<String, usize> = HashMap::new();
    let mut adjective_like = 0usize;
    for w in &words {
        let lower = w
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        if lower.len() > 5
            && ADJECTIVE_SUFFIXES
                .iter()
                .any(|suf| lower.ends_with(suf))
        {
            adjective_like += 1;
        }
        if GERMAN_FILLERS.contains(&lower.as_str()) {
            *filler.entry(lower).or_insert(0) += 1;
        }
    }

    let mut starts: HashMap<String, usize> = HashMap::new();
    for s in &sentences {
        if let Some(first) = s.split_whitespace().next() {
            let key = first
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase();
            if !key.is_empty() {
                *starts.entry(key).or_insert(0) += 1;
            }
        }
    }

    let mut filler_hits: Vec<(String, usize)> = filler.into_iter().collect();
    filler_hits.sort_by_key(|a| std::cmp::Reverse(a.1));
    let mut repeated: Vec<(String, usize)> =
        starts.into_iter().filter(|(_, n)| *n >= 3).collect();
    repeated.sort_by_key(|a| std::cmp::Reverse(a.1));

    StyleReport {
        word_count,
        sentence_count,
        avg_sentence_len: (avg * 10.0).round() / 10.0,
        sentence_len_stddev: (variance.sqrt() * 10.0).round() / 10.0,
        filler_hits,
        adjective_density: if word_count == 0 {
            0.0
        } else {
            (adjective_like as f64 / word_count as f64 * 1000.0).round() / 10.0
        },
        repeated_sentence_starts: repeated,
    }
}

/// Liefert Byte-Offsets aller Füllwörter im Text für Inline-Markierungen im Editor.
pub fn find_filler_spans(text: &str) -> Vec<super::Issue> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = text[i..].chars().next().unwrap();
        if c.is_alphabetic() {
            let start = i;
            let mut j = i + c.len_utf8();
            while j < bytes.len() {
                let cj = text[j..].chars().next().unwrap();
                if cj.is_alphabetic() {
                    j += cj.len_utf8();
                } else {
                    break;
                }
            }
            let word = &text[start..j];
            let lower = word.to_lowercase();
            if GERMAN_FILLERS.contains(&lower.as_str()) {
                out.push(super::Issue {
                    offset: start,
                    len: j - start,
                    message: format!("Füllwort: „{word}“"),
                    suggestions: vec![String::new()],
                });
            }
            i = j;
        } else {
            i += c.len_utf8();
        }
    }
    out
}

fn split_sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = text[i..].chars().next().unwrap();
        if matches!(c, '.' | '!' | '?' | '…') {
            let mut j = i + c.len_utf8();
            while j < bytes.len() && text[j..].chars().next().unwrap().is_whitespace() {
                j += text[j..].chars().next().unwrap().len_utf8();
            }
            let s = text[start..i + c.len_utf8()].trim();
            if !s.is_empty() {
                out.push(s);
            }
            start = j;
            i = j;
        } else {
            i += c.len_utf8();
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_on_sample() {
        let text = "Der Mann ging. Der Mann sah. Der Mann dachte eigentlich nach. \
                    Es war ein schöner, sonniger, warmer Tag.";
        let r = analyze(text);
        assert_eq!(r.sentence_count, 4);
        assert_eq!(r.word_count, 18);
        assert!(r.avg_sentence_len > 3.0 && r.avg_sentence_len < 6.0);
        assert!(r.filler_hits.iter().any(|(w, _)| w == "eigentlich"));
        assert!(r
            .repeated_sentence_starts
            .iter()
            .any(|(w, n)| w == "der" && *n == 3));
    }

    #[test]
    fn empty_text() {
        let r = analyze("");
        assert_eq!(r.word_count, 0);
        assert_eq!(r.sentence_count, 0);
        assert_eq!(r.avg_sentence_len, 0.0);
    }
}
