//! KI-Schicht: LlmProvider-Trait, MistralClient (Streaming + JSON-Schema),
//! Task-Routing mit Fallback-Kette. LocalLlama (llama-cpp-2) folgt in Phase 2
//! hinter einem Cargo-Feature.

pub mod download;
pub mod extract;
pub mod mistral;
#[cfg(feature = "local-llama")]
pub mod local;
pub mod routing;

pub use download::{available_ram_gb, download_model, pick_quantization, ModelSpec, DEFAULT_MODEL};
pub use mistral::MistralClient;
#[cfg(feature = "local-llama")]
pub use local::LocalLlama;
pub use routing::{Router, RoutingConfig, RoutingError};

use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    Summarize,
    CharacterExtraction,
    GlossaryExtraction,
    DialogueAttribution,
    PunctuationReview,
    StyleFeedback,
    ContinuityCheck,
    SeriesContext,
    Chat,
}

impl Task {
    pub fn as_str(&self) -> &'static str {
        match self {
            Task::Summarize => "summarize",
            Task::CharacterExtraction => "character_extraction",
            Task::GlossaryExtraction => "glossary_extraction",
            Task::DialogueAttribution => "dialogue_attribution",
            Task::PunctuationReview => "punctuation_review",
            Task::StyleFeedback => "style_feedback",
            Task::ContinuityCheck => "continuity_check",
            Task::SeriesContext => "series_context",
            Task::Chat => "chat",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prompt {
    pub system: Option<String>,
    pub user: String,
}

impl Prompt {
    pub fn new(user: impl Into<String>) -> Self {
        Prompt {
            system: None,
            user: user.into(),
        }
    }

    pub fn with_system(mut self, system: impl Into<String>) -> Self {
        self.system = Some(system.into());
        self
    }
}

#[derive(Debug, Error)]
pub enum AiError {
    #[error("Provider „{provider}“ ist nicht erreichbar: {message}")]
    ProviderUnavailable { provider: String, message: String },
    #[error("HTTP-Fehler von {provider}: {message}")]
    Http {
        provider: String,
        status: Option<u16>,
        message: String,
    },
    #[error("Antwort des Providers „{0}“ konnte nicht dekodiert werden")]
    Decode(String),
    #[error("Kein Provider für Aufgabe „{0}“ verfügbar")]
    NoProvider(String),
}

pub type Result<T> = std::result::Result<T, AiError>;

#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn name(&self) -> &str;

    async fn complete(&self, task: Task, prompt: &Prompt) -> Result<String>;

    async fn complete_json(
        &self,
        task: Task,
        prompt: &Prompt,
        schema: &serde_json::Value,
    ) -> Result<serde_json::Value>;

    /// Streaming-Variante: Tokens werden einzeln an den Callback geliefert.
    async fn complete_stream(
        &self,
        task: Task,
        prompt: &Prompt,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String> {
        let full = self.complete(task, prompt).await?;
        on_token(full.clone());
        Ok(full)
    }
}

/// Generische Komfort-Wrapper: JSON-Antwort des Providers direkt deserialisieren.
pub async fn complete_json_as<T: DeserializeOwned>(
    provider: &dyn LlmProvider,
    task: Task,
    prompt: &Prompt,
    schema: &serde_json::Value,
) -> Result<T> {
    let value = provider.complete_json(task, prompt, schema).await?;
    serde_json::from_value(value).map_err(|e| AiError::Decode(e.to_string()))
}
