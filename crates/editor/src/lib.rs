//! Textbuffer- und Szenenlogik für den Editor.

pub mod diff;

pub use diff::{diff_lines, DiffLine, DiffLineKind};

use autorenwerkstatt_core::{Scene, Suggestion};

#[derive(Debug, Clone, Default)]
pub struct TextBuffer {
    text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub replacement: String,
}

impl TextBuffer {
    pub fn from_scene(scene: &Scene) -> Self {
        TextBuffer {
            text: scene.text.clone(),
        }
    }

    pub fn new(text: impl Into<String>) -> Self {
        TextBuffer { text: text.into() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_text(self) -> String {
        self.text
    }

    pub fn len_chars(&self) -> usize {
        self.text.chars().count()
    }

    pub fn word_count(&self) -> u64 {
        self.text.split_whitespace().count() as u64
    }

    /// Naive Satztrennung: Punkte, Ausrufe- und Fragezeichen am Wortende.
    pub fn sentence_count(&self) -> usize {
        count_sentences(&self.text)
    }

    pub fn paragraphs(&self) -> Vec<&str> {
        self.text
            .split("\n\n")
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect()
    }

    /// Wendet eine einzelne Ersetzung an (Byte-Offsets, UTF-8-sicher an
    /// Char-Grenzen). Liefert den ersetzten Alttext zurück.
    pub fn apply_edit(&mut self, edit: &Edit) -> Option<String> {
        let start = floor_char_boundary(&self.text, edit.start);
        let end = floor_char_boundary(&self.text, edit.end.max(start));
        if end > self.text.len() {
            return None;
        }
        let old = self.text[start..end].to_string();
        self.text.replace_range(start..end, &edit.replacement);
        Some(old)
    }

    /// Wendet mehrere Edits an, absteigend nach Start sortiert, damit die
    /// Offsets der restlichen Edits gültig bleiben.
    pub fn apply_edits(&mut self, edits: &[Edit]) -> usize {
        let mut sorted: Vec<&Edit> = edits.iter().collect();
        sorted.sort_by_key(|e| std::cmp::Reverse(e.start));
        let mut applied = 0;
        for e in sorted {
            if self.apply_edit(e).is_some() {
                applied += 1;
            }
        }
        applied
    }
}

/// Wendet eine akzeptierte Text-Vorschlag auf eine Szene an.
/// Liefert false, wenn die Vorschlag keine Textänderung trägt oder die
/// Offsets nicht mehr passen.
pub fn apply_suggestion(scene: &mut Scene, suggestion: &Suggestion) -> bool {
    let (Some(start), Some(end), Some(replacement)) =
        (suggestion.start, suggestion.end, suggestion.replacement.as_ref())
    else {
        return false;
    };
    let mut buf = TextBuffer::from_scene(scene);
    let edit = Edit {
        start,
        end,
        replacement: replacement.clone(),
    };
    if buf.apply_edit(&edit).is_some() {
        scene.text = buf.into_text();
        true
    } else {
        false
    }
}

pub fn count_sentences(text: &str) -> usize {
    text.chars()
        .filter(|c| matches!(c, '.' | '!' | '?' | '…'))
        .count()
}

fn floor_char_boundary(s: &str, i: usize) -> usize {
    if i >= s.len() {
        s.len()
    } else {
        let mut i = i;
        while i > 0 && !s.is_char_boundary(i) {
            i -= 1;
        }
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_edits() {
        let mut buf = TextBuffer::new("Hallo Welt. Wie geht es dir? Gut!");
        assert_eq!(buf.word_count(), 7);
        assert_eq!(buf.sentence_count(), 3);
        let old = buf.apply_edit(&Edit {
            start: 6,
            end: 10,
            replacement: "du".into(),
        });
        assert_eq!(old.as_deref(), Some("Welt"));
        assert_eq!(buf.text(), "Hallo du. Wie geht es dir? Gut!");
    }

    #[test]
    fn edits_apply_in_any_order() {
        let mut buf = TextBuffer::new("aaa bbb ccc");
        let n = buf.apply_edits(&[
            Edit { start: 0, end: 3, replacement: "AAA".into() },
            Edit { start: 8, end: 11, replacement: "CCC".into() },
        ]);
        assert_eq!(n, 2);
        assert_eq!(buf.text(), "AAA bbb CCC");
    }

    #[test]
    fn suggestion_applied_to_scene() {
        let mut scene = Scene::new("S");
        scene.text = "Er wusste dass sie kam.".into();
        let sug = autorenwerkstatt_core::Suggestion::new(
            autorenwerkstatt_core::SuggestionKind::Punctuation,
            autorenwerkstatt_core::SceneRef {
                chapter_id: "c".into(),
                scene_id: scene.id.clone(),
            },
            "Komma vor dass",
        )
        .text_edit(9, 10, ", ");
        assert!(apply_suggestion(&mut scene, &sug));
        assert_eq!(scene.text, "Er wusste, dass sie kam.");
    }

    #[test]
    fn utf8_boundaries() {
        let mut buf = TextBuffer::new("äöü Ende");
        // Byte-Offset mitten im 'ü' darf nicht paniken.
        assert!(buf
            .apply_edit(&Edit { start: 3, end: 4, replacement: "X".into() })
            .is_some());
    }
}
