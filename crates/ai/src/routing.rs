//! Task-Routing: jede Aufgabe hat einen bevorzugten Provider; fällt dieser
//! aus, übernimmt der nächste (Fallback-Kette).

use super::{AiError, LlmProvider, Prompt, Result, Task};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum RoutingError {
    #[error(transparent)]
    Ai(#[from] AiError),
    #[error("unbekannter Provider „{0}“ in der Routing-Konfiguration")]
    UnknownProvider(String),
}

#[derive(Debug, Clone, Default)]
pub struct RoutingConfig {
    /// Bevorzugter Provider je Aufgabe; ohne Eintrag greift die Fallback-Reihenfolge.
    pub preferences: HashMap<Task, String>,
}

#[derive(Clone)]
pub struct Router {
    providers: Vec<Arc<dyn LlmProvider>>,
    config: RoutingConfig,
}

impl Router {
    pub fn new(providers: Vec<Arc<dyn LlmProvider>>, config: RoutingConfig) -> Self {
        Router { providers, config }
    }

    /// Provider in der Reihenfolge, in der sie für diese Aufgabe versucht werden.
    fn order_for(&self, task: Task) -> Vec<Arc<dyn LlmProvider>> {
        let mut ordered: Vec<Arc<dyn LlmProvider>> = Vec::new();
        if let Some(pref) = self.config.preferences.get(&task) {
            if let Some(p) = self.providers.iter().find(|p| p.name() == pref) {
                ordered.push(Arc::clone(p));
            }
        }
        for p in &self.providers {
            if !ordered.iter().any(|o| o.name() == p.name()) {
                ordered.push(Arc::clone(p));
            }
        }
        ordered
    }

    pub async fn complete(&self, task: Task, prompt: &Prompt) -> Result<String> {
        let mut last_err = None;
        for provider in self.order_for(task) {
            match provider.complete(task, prompt).await {
                Ok(text) => return Ok(text),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or(AiError::NoProvider(task.as_str().to_string())))
    }

    pub async fn complete_json(
        &self,
        task: Task,
        prompt: &Prompt,
        schema: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let mut last_err = None;
        for provider in self.order_for(task) {
            match provider.complete_json(task, prompt, schema).await {
                Ok(value) => return Ok(value),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or(AiError::NoProvider(task.as_str().to_string())))
    }

    pub async fn complete_json_as<T: DeserializeOwned>(
        &self,
        task: Task,
        prompt: &Prompt,
        schema: &serde_json::Value,
    ) -> Result<T> {
        let value = self.complete_json(task, prompt, schema).await?;
        serde_json::from_value(value).map_err(|e| AiError::Decode(e.to_string()))
    }

    pub async fn complete_stream(
        &self,
        task: Task,
        prompt: &Prompt,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String> {
        let mut last_err = None;
        for provider in self.order_for(task) {
            match provider.complete_stream(task, prompt, on_token).await {
                Ok(text) => return Ok(text),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or(AiError::NoProvider(task.as_str().to_string())))
    }
}

/// Test-Double: liefert feste Antworten, kann gezielt fehlschlagen.
#[cfg(test)]
pub mod mock {
    use super::*;
    use async_trait::async_trait;

    pub struct MockProvider {
        pub name: String,
        pub response: String,
        pub fail: bool,
    }

    #[async_trait]
    impl LlmProvider for MockProvider {
        fn name(&self) -> &str {
            &self.name
        }
        async fn complete(&self, _task: Task, _prompt: &Prompt) -> Result<String> {
            if self.fail {
                Err(AiError::ProviderUnavailable {
                    provider: self.name.clone(),
                    message: "mock failure".into(),
                })
            } else {
                Ok(self.response.clone())
            }
        }
        async fn complete_json(
            &self,
            task: Task,
            prompt: &Prompt,
            _schema: &serde_json::Value,
        ) -> Result<serde_json::Value> {
            let text = self.complete(task, prompt).await?;
            serde_json::from_str(&text).map_err(|e| AiError::Decode(e.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::MockProvider;
    use super::*;

    fn router() -> Router {
        let mut prefs = HashMap::new();
        prefs.insert(Task::StyleFeedback, "mistral".to_string());
        Router::new(
            vec![
                Arc::new(MockProvider {
                    name: "mistral".into(),
                    response: "ok".into(),
                    fail: true,
                }),
                Arc::new(MockProvider {
                    name: "local".into(),
                    response: "fallback".into(),
                    fail: false,
                }),
            ],
            RoutingConfig { preferences: prefs },
        )
    }

    #[tokio::test]
    async fn falls_back_to_second_provider() {
        let r = router();
        let out = r
            .complete(Task::StyleFeedback, &Prompt::new("test"))
            .await
            .unwrap();
        assert_eq!(out, "fallback");
    }

    #[tokio::test]
    async fn no_provider_available() {
        let r = Router::new(vec![], RoutingConfig::default());
        let err = r
            .complete(Task::Chat, &Prompt::new("test"))
            .await
            .unwrap_err();
        assert!(matches!(err, AiError::NoProvider(_)));
    }

    #[tokio::test]
    async fn prefers_configured_provider() {
        let mut prefs = HashMap::new();
        prefs.insert(Task::Summarize, "local".to_string());
        let r = Router::new(
            vec![
                Arc::new(MockProvider {
                    name: "mistral".into(),
                    response: "m".into(),
                    fail: false,
                }),
                Arc::new(MockProvider {
                    name: "local".into(),
                    response: "l".into(),
                    fail: false,
                }),
            ],
            RoutingConfig { preferences: prefs },
        );
        let out = r
            .complete(Task::Summarize, &Prompt::new("t"))
            .await
            .unwrap();
        assert_eq!(out, "l");
    }
}
