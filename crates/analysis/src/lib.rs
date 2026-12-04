//! Reine Rust-Analysen: Stilmetriken, Rede-Erkennung (Regexp-Vorfilter),
//! naive Satzeichen-Regeln. nlprule-Integration folgt in Phase 4.

pub mod quotes;
pub mod style;
pub mod punctuation;

pub use punctuation::Issue;
pub use quotes::{DialogueSpan, QuotePair};
pub use style::StyleReport;
