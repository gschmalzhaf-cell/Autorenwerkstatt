//! Lokale KI im Prozess: llama-cpp-2 (kein Ollama, keine externe Laufzeit).
//! Lazy-Load beim ersten KI-Task, GPU-Layer konfigurierbar, CPU-Fallback.
//! Nur mit Feature `local-llama` kompiliert (C/C++-Build von llama.cpp).

use super::{AiError, LlmProvider, Prompt, Result, Task};
use async_trait::async_trait;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const DEFAULT_N_CTX: u32 = 8192;
const DEFAULT_MAX_TOKENS: usize = 1024;
const SEED: u32 = 42;

type Loaded = (LlamaBackend, LlamaModel);

pub struct LocalLlama {
    model_path: PathBuf,
    n_gpu_layers: u32,
    n_ctx: u32,
    max_tokens: usize,
    temperature: f32,
    on_load_progress: Option<Arc<dyn Fn(f32) + Send + Sync>>,
    loaded: Arc<Mutex<Option<Loaded>>>,
}

impl LocalLlama {
    pub fn new(model_path: impl Into<PathBuf>) -> Self {
        LocalLlama {
            model_path: model_path.into(),
            n_gpu_layers: 0,
            n_ctx: DEFAULT_N_CTX,
            max_tokens: DEFAULT_MAX_TOKENS,
            temperature: 0.7,
            on_load_progress: None,
            loaded: Arc::new(Mutex::new(None)),
        }
    }

    pub fn with_gpu_layers(mut self, n: u32) -> Self {
        self.n_gpu_layers = n;
        self
    }

    pub fn with_context_size(mut self, n_ctx: u32) -> Self {
        self.n_ctx = n_ctx;
        self
    }

    pub fn with_max_tokens(mut self, n: usize) -> Self {
        self.max_tokens = n;
        self
    }

    pub fn with_temperature(mut self, t: f32) -> Self {
        self.temperature = t;
        self
    }

    pub fn with_load_progress(mut self, cb: Arc<dyn Fn(f32) + Send + Sync>) -> Self {
        self.on_load_progress = Some(cb);
        self
    }

    fn load(&self) -> Result<()> {
        let mut guard = self.loaded.lock().map_err(|e| AiError::ProviderUnavailable {
            provider: "local".into(),
            message: format!("Mutex poisoned: {e}"),
        })?;
        if guard.is_some() {
            return Ok(());
        }
        let backend = LlamaBackend::init().map_err(|e| AiError::ProviderUnavailable {
            provider: "local".into(),
            message: format!("Backend-Init fehlgeschlagen: {e}"),
        })?;
        let mut params = LlamaModelParams::default()
            .with_n_gpu_layers(self.n_gpu_layers)
            .with_use_mmap(true);
        if let Some(cb) = &self.on_load_progress {
            let cb = Arc::clone(cb);
            params = params.with_progress_callback(move |p| {
                cb(p);
                true
            });
        }
        let model = LlamaModel::load_from_file(&backend, &self.model_path, &params).map_err(|e| {
            AiError::ProviderUnavailable {
                provider: "local".into(),
                message: format!("Modell „{}“ konnte nicht geladen werden: {e}", self.model_path.display()),
            }
        })?;
        *guard = Some((backend, model));
        Ok(())
    }

    fn generate(
        &self,
        prompt_text: &str,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String> {
        self.load()?;
        let guard = self.loaded.lock().map_err(|e| AiError::ProviderUnavailable {
            provider: "local".into(),
            message: format!("Mutex poisoned: {e}"),
        })?;
        let (backend, model) = guard.as_ref().ok_or_else(|| AiError::ProviderUnavailable {
            provider: "local".into(),
            message: "Modell nicht geladen".into(),
        })?;

        let ctx_params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.n_ctx).expect("n_ctx > 0"));
        let mut ctx = model.new_context(backend, ctx_params).map_err(|e| {
            AiError::ProviderUnavailable {
                provider: "local".into(),
                message: format!("Kontext konnte nicht erstellt werden: {e}"),
            }
        })?;
        let vocab = model.vocab();

        let prompt_tokens = vocab.tokenize(prompt_text.as_bytes(), true, true);
        let mut batch = LlamaBatch::new(prompt_tokens.len().max(1), 1);
        batch
            .add_sequence(&prompt_tokens, 0, false)
            .map_err(|e| AiError::ProviderUnavailable {
                provider: "local".into(),
                message: format!("Prompt-Tokens passen nicht in den Batch: {e}"),
            })?;
        ctx.decode(&mut batch).map_err(|e| AiError::ProviderUnavailable {
            provider: "local".into(),
            message: format!("Prompt-Decode fehlgeschlagen: {e}"),
        })?;

        let mut sampler = LlamaSampler::chain_simple([
            LlamaSampler::temp(self.temperature),
            LlamaSampler::top_k(40),
            LlamaSampler::top_p(0.9, 1),
            LlamaSampler::dist(SEED),
        ]);

        let mut out = String::new();
        let mut pos = prompt_tokens.len() as i32;
        for _ in 0..self.max_tokens {
            let token = sampler.sample(&ctx, -1);
            if vocab.is_eog(token) {
                break;
            }
            let piece = vocab.token_to_piece(token, false, None);
            let text = String::from_utf8_lossy(&piece).into_owned();
            out.push_str(&text);
            on_token(text);
            batch.clear();
            batch.add(token, pos, &[0], true).map_err(|e| {
                AiError::ProviderUnavailable {
                    provider: "local".into(),
                    message: format!("Token-Batch fehlgeschlagen: {e}"),
                }
            })?;
            ctx.decode(&mut batch).map_err(|e| AiError::ProviderUnavailable {
                provider: "local".into(),
                message: format!("Decode fehlgeschlagen: {e}"),
            })?;
            pos += 1;
        }
        Ok(out)
    }
}

fn render_prompt(prompt: &Prompt) -> String {
    let mut text = String::new();
    if let Some(system) = &prompt.system {
        text.push_str("### System:\n");
        text.push_str(system);
        text.push_str("\n\n");
    }
    text.push_str("### User:\n");
    text.push_str(&prompt.user);
    text.push_str("\n\n### Assistant:\n");
    text
}

fn extract_json(text: &str) -> Result<&str> {
    let start = text.find('{').ok_or_else(|| AiError::Decode(
        "Antwort enthält kein JSON-Objekt".into(),
    ))?;
    let end = text.rfind('}').ok_or_else(|| AiError::Decode(
        "Antwort enthält kein JSON-Objekt".into(),
    ))?;
    if end < start {
        return Err(AiError::Decode("Antwort-JSON ist verdreht".into()));
    }
    Ok(&text[start..=end])
}

#[async_trait]
impl LlmProvider for LocalLlama {
    fn name(&self) -> &str {
        "local"
    }

    async fn complete(&self, _task: Task, prompt: &Prompt) -> Result<String> {
        let prompt_text = render_prompt(prompt);
        let max_tokens = self.max_tokens;
        let this = Self {
            model_path: self.model_path.clone(),
            n_gpu_layers: self.n_gpu_layers,
            n_ctx: self.n_ctx,
            max_tokens,
            temperature: self.temperature,
            on_load_progress: self.on_load_progress.clone(),
            loaded: Arc::clone(&self.loaded),
        };
        tokio::task::spawn_blocking(move || {
            let mut sink = |_t: String| {};
            this.generate(&prompt_text, &mut sink)
        })
        .await
        .map_err(|e| AiError::ProviderUnavailable {
            provider: "local".into(),
            message: format!("Task abgebrochen: {e}"),
        })?
    }

    async fn complete_json(
        &self,
        _task: Task,
        prompt: &Prompt,
        schema: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let wrapped = Prompt {
            system: prompt.system.clone(),
            user: format!(
                "{}\n\nAntworte ausschließlich mit einem JSON-Objekt, das diesem Schema entspricht:\n{}",
                prompt.user,
                serde_json::to_string_pretty(schema).unwrap_or_default()
            ),
        };
        let text = self.complete(_task, &wrapped).await?;
        let json_str = extract_json(&text)?;
        serde_json::from_str(json_str).map_err(|e| AiError::Decode(e.to_string()))
    }

    async fn complete_stream(
        &self,
        _task: Task,
        prompt: &Prompt,
        on_token: &mut (dyn FnMut(String) + Send),
    ) -> Result<String> {
        let prompt_text = render_prompt(prompt);
        let this = Self {
            model_path: self.model_path.clone(),
            n_gpu_layers: self.n_gpu_layers,
            n_ctx: self.n_ctx,
            max_tokens: self.max_tokens,
            temperature: self.temperature,
            on_load_progress: self.on_load_progress.clone(),
            loaded: Arc::clone(&self.loaded),
        };
        // on_token ist &mut und damit nicht Send – Tokens sammeln wir im
        // Blocking-Task und reichen sie nach dem await weiter.
        let tokens: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let tokens_cb = Arc::clone(&tokens);
        let result = tokio::task::spawn_blocking(move || {
            let mut sink = |t: String| {
                if let Ok(mut g) = tokens_cb.lock() {
                    g.push(t);
                }
            };
            this.generate(&prompt_text, &mut sink)
        })
        .await
        .map_err(|e| AiError::ProviderUnavailable {
            provider: "local".into(),
            message: format!("Task abgebrochen: {e}"),
        })?;
        let out = result?;
        if let Ok(g) = tokens.lock() {
            for t in g.iter() {
                on_token(t.clone());
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_json_from_prose() {
        let text = "Hier ist das Ergebnis:\n{\"name\": \"Ada\", \"n\": 3}\nFertig.";
        let parsed: serde_json::Value = serde_json::from_str(extract_json(text).unwrap()).unwrap();
        assert_eq!(parsed["name"], "Ada");
    }

    #[test]
    fn extract_json_rejects_non_json() {
        assert!(extract_json("keine Klammern hier").is_err());
    }

    #[test]
    fn prompt_rendering() {
        let p = Prompt::new("Fasse zusammen.").with_system("Sei knapp.");
        let r = render_prompt(&p);
        assert!(r.contains("### System:\nSei knapp."));
        assert!(r.contains("### User:\nFasse zusammen."));
        assert!(r.ends_with("### Assistant:\n"));
    }
}
