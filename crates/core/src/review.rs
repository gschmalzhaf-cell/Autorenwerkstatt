//! Review-Queue: vorgeschlagene Änderungen (Satzeichen, Rede, Profile) –
//! nie automatische Umbauten, sondern Annehmen/Verwerfen durch den Nutzer.

use serde::{Deserialize, Serialize};

use crate::{SceneRef, Status};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionKind {
    Punctuation,
    Dialogue,
    Spelling,
    Grammar,
    Profile,
    Glossary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionStatus {
    Pending,
    Accepted,
    Rejected,
}

impl SuggestionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            SuggestionStatus::Pending => "pending",
            SuggestionStatus::Accepted => "accepted",
            SuggestionStatus::Rejected => "rejected",
        }
    }
}

/// Eine vorgeschlagene Text- oder Profiländerung an einer Szene.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suggestion {
    pub id: String,
    pub kind: SuggestionKind,
    pub scene_ref: SceneRef,
    /// Byte-Offsets im Szenentext (None bei Profil-/Glossar-Vorschlägen).
    pub start: Option<usize>,
    pub end: Option<usize>,
    pub replacement: Option<String>,
    pub message: String,
    pub status: SuggestionStatus,
    pub created_at: String,
}

impl Suggestion {
    pub fn new(
        kind: SuggestionKind,
        scene_ref: SceneRef,
        message: impl Into<String>,
    ) -> Self {
        Suggestion {
            id: uuid::Uuid::new_v4().to_string(),
            kind,
            scene_ref,
            start: None,
            end: None,
            replacement: None,
            message: message.into(),
            status: SuggestionStatus::Pending,
            created_at: crate::now_iso(),
        }
    }

    pub fn text_edit(mut self, start: usize, end: usize, replacement: impl Into<String>) -> Self {
        self.start = Some(start);
        self.end = Some(end);
        self.replacement = Some(replacement.into());
        self
    }

    pub fn is_pending(&self) -> bool {
        self.status == SuggestionStatus::Pending
    }
}

/// Szenenkarte fürs Corkboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneCard {
    pub scene_id: String,
    pub chapter_id: String,
    pub chapter_number: u32,
    pub title: String,
    pub summary: String,
    pub status: Status,
    pub pov_name: Option<String>,
    pub time_marker: Option<String>,
    pub present: Vec<String>,
    pub word_count: u64,
}
