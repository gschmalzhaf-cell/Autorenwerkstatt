//! Reine Rust-Analysen: Stilmetriken, Rede-Erkennung (Regexp-Vorfilter),
//! naive Satzeichen-Regeln. nlprule-Integration folgt in Phase 4.

pub mod quotes;
pub mod spelling;
pub mod style;
pub mod punctuation;
pub mod thesaurus;
#[cfg(feature = "nlprule-grammar")]
pub mod grammar;

pub use punctuation::Issue;
pub use quotes::{DialogueSpan, QuotePair};
pub use spelling::Dictionary;
pub use style::StyleReport;
pub use thesaurus::Thesaurus;
