//! Mistral-API-Client: POST https://api.mistral.ai/v1/chat/completions
//! mit SSE-Streaming und strukturierten Ausgaben (response_format: json_schema).

use super::{AiError, LlmProvider, Prompt, Result, Task};
use async_trait::async_trait;
use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use serde::Deserialize;

pub const DEFAULT_BASE_URL: &str = "https://api.mistral.ai/v1";
pub const DEFAULT_MODEL: &str = "mistral-small-latest";

#[derive(Debug, Clone)]
pub struct MistralClient {
    api_key: String,
    model: String,
    base_url: String,
    client: reqwest::Client,
}

#[derive(serde::Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<Message<'a>>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<ResponseFormat<'a>>,
}

#[derive(serde::Serialize)]
struct Message<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(serde::Serialize)]
struct ResponseFormat<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    json_schema: JsonSchema<'a>,
}

#[derive(serde::Serialize)]
struct JsonSchema<'a> {
    name: &'a str,
    strict: bool,
    schema: &'a serde_json::Value,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Deserialize)]
struct ChoiceMessage {
    content: String,
}

#[derive(Deserialize)]
struct StreamChunk {
    choices: Vec<StreamChoice>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
}

#[derive(Deserialize, Default)]
struct StreamDelta {
    content: Option<String>,
}

impl MistralClient {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self::with_model(api_key, DEFAULT_MODEL)
    }

    pub fn with_model(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        MistralClient {
            api_key: api_key.into(),
            model: model.into(),
            base_url: DEFAULT_BASE_URL.to_string(),
            client: reqwest::Client::new(),
        }
    }

    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into().trim_end_matches('/').to_string();
        self
    }

    fn messages<'a>(&self, prompt: &'a Prompt) -> Vec<Message<'a>> {
        let mut msgs = Vec::new();
        if let Some(system) = &prompt.system {
            msgs.push(Message {
                role: "system",
                content: system,
            });
        }
        msgs.push(Message {
            role: "user",
            content: &prompt.user,
        });
        msgs
    }

    async fn post(&self, body: &ChatRequest<'_>) -> Result<reqwest::Response> {
        let resp = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(body)
            .send()
            .await
            .map_err(|e| AiError::ProviderUnavailable {
                provider: self.name().to_string(),
                message: e.to_string(),
            })?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(AiError::Http {
                provider: self.name().to_string(),
                status: Some(status.as_u16()),
                message: text,
            });
        }
        Ok(resp)
    }
}

#[async_trait]
impl LlmProvider for MistralClient {
    fn name(&self) -> &str {
        "mistral"
    }

    async fn complete(&self, _task: Task, prompt: &Prompt) -> Result<String> {
        let body = ChatRequest {
            model: &self.model,
            messages: self.messages(prompt),
            stream: false,
            response_format: None,
        };
        let resp = self.post(&body).await?;
        let parsed: ChatResponse = resp.json().await.map_err(|e| AiError::Decode(e.to_string()))?;
        parsed
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .ok_or_else(|| AiError::Decode("leere choices-Liste".to_string()))
    }

    async fn complete_json(
        &self,
        _task: Task,
        prompt: &Prompt,
        schema: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let body = ChatRequest {
            model: &self.model,
            messages: self.messages(prompt),
            stream: false,
            response_format: Some(ResponseFormat {
                kind: "json_schema",
                json_schema: JsonSchema {
                    name: "structured_output",
                    strict: true,
                    schema,
                },
            }),
        };
        let resp = self.post(&body).await?;
        let parsed: ChatResponse = resp.json().await.map_err(|e| AiError::Decode(e.to_string()))?;
        let content = parsed
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .ok_or_else(|| AiError::Decode("leere choices-Liste".to_string()))?;
        serde_json::from_str(&content)
            .map_err(|e| AiError::Decode(e.to_string()))
    }

    async fn complete_stream(
        &self,
        _task: Task,
        prompt: &Prompt,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String> {
        let body = ChatRequest {
            model: &self.model,
            messages: self.messages(prompt),
            stream: true,
            response_format: None,
        };
        let resp = self.post(&body).await?;
        let mut stream = resp.bytes_stream().eventsource();
        let mut full = String::new();
        while let Some(event) = stream.next().await {
            let event = event.map_err(|e| AiError::ProviderUnavailable {
                provider: self.name().to_string(),
                message: e.to_string(),
            })?;
            if event.data == "[DONE]" {
                break;
            }
            if let Ok(chunk) = serde_json::from_str::<StreamChunk>(&event.data) {
                for choice in chunk.choices {
                    if let Some(content) = choice.delta.content {
                        full.push_str(&content);
                        on_token(content);
                    }
                }
            }
        }
        Ok(full)
    }
}
