//! Tauri-Backend: exponiert die Core-/Storage-/Analyse-Crates als Commands.
//! Das Web-Frontend ruft sie per `invoke()` auf.

use autorenwerkstatt_ai::{Prompt, Router, RoutingConfig, Task, MistralClient};
use autorenwerkstatt_core::{Scene, WorkKind};
use autorenwerkstatt_storage as storage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use tauri::{ipc::Channel, State};

struct AppState {
    project: Mutex<Option<storage::Project>>,
    router: Mutex<Option<Router>>,
    models_dir: PathBuf,
    config_dir: PathBuf,
}

fn build_router(settings: &storage::AppSettings, models_dir: &PathBuf) -> Router {
    let mut providers: Vec<Arc<dyn autorenwerkstatt_ai::LlmProvider>> = Vec::new();
    if !settings.mistral_api_key.trim().is_empty() {
        providers.push(Arc::new(
            MistralClient::with_model(
                settings.mistral_api_key.clone(),
                settings.mistral_model.clone(),
            ),
        ));
    }
    #[cfg(feature = "local-llama")]
    if settings.use_local {
        let model_path = if settings.local_model_file.trim().is_empty() {
            models_dir.join(autorenwerkstatt_ai::DEFAULT_MODEL.filename())
        } else {
            PathBuf::from(&settings.local_model_file)
        };
        providers.push(Arc::new(
            autorenwerkstatt_ai::LocalLlama::new(model_path)
                .with_gpu_layers(settings.n_gpu_layers)
                .with_context_size(8192),
        ));
    }
    let preferences = settings
        .routing
        .iter()
        .filter_map(|(k, v)| {
            let task = match k.as_str() {
                "summarize" => Task::Summarize,
                "character_extraction" => Task::CharacterExtraction,
                "glossary_extraction" => Task::GlossaryExtraction,
                "dialogue_attribution" => Task::DialogueAttribution,
                "punctuation_review" => Task::PunctuationReview,
                "style_feedback" => Task::StyleFeedback,
                "continuity_check" => Task::ContinuityCheck,
                "series_context" => Task::SeriesContext,
                _ => Task::Chat,
            };
            Some((task, v.clone()))
        })
        .collect();
    Router::new(providers, RoutingConfig { preferences })
}

fn task_from_str(s: &str) -> Task {
    match s {
        "summarize" => Task::Summarize,
        "character_extraction" => Task::CharacterExtraction,
        "glossary_extraction" => Task::GlossaryExtraction,
        "dialogue_attribution" => Task::DialogueAttribution,
        "punctuation_review" => Task::PunctuationReview,
        "style_feedback" => Task::StyleFeedback,
        "continuity_check" => Task::ContinuityCheck,
        "series_context" => Task::SeriesContext,
        _ => Task::Chat,
    }
}

#[tauri::command]
fn create_project(path: String, kind: String, title: String) -> Result<String, String> {
    let kind = match kind.as_str() {
        "stage" => WorkKind::Stage,
        _ => WorkKind::Novel,
    };
    storage::create_project(&PathBuf::from(&path), kind, title)
        .map(|p| p.work.id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_project(state: State<AppState>, path: String) -> Result<String, String> {
    let project = storage::open_project(&PathBuf::from(&path)).map_err(|e| e.to_string())?;
    let title = project.work.title.clone();
    *state.project.lock().unwrap() = Some(project);
    Ok(title)
}

#[tauri::command]
fn get_structure(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    serde_json::to_value(&project.work).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_scene(state: State<AppState>, scene_id: String) -> Result<Scene, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let (_, scene) = project
        .work
        .find_scene(&scene_id)
        .ok_or("Szene nicht gefunden")?;
    Ok(scene.clone())
}

#[tauri::command]
fn save_scene(state: State<AppState>, scene: Scene) -> Result<u64, String> {
    let mut guard = state.project.lock().unwrap();
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let current = project
        .work
        .find_scene_mut(&scene.id)
        .ok_or("Szene nicht gefunden")?;
    storage::snapshot_scene(&project.root, current).map_err(|e| e.to_string())?;
    *current = scene.clone();
    storage::save_scene(project, &scene).map_err(|e| e.to_string())?;
    Ok(scene.word_count())
}

#[tauri::command]
fn analyze_scene(state: State<AppState>, scene_id: String) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let (_, scene) = project
        .work
        .find_scene(&scene_id)
        .ok_or("Szene nicht gefunden")?;
    let style = autorenwerkstatt_analysis::style::analyze(&scene.text);
    let (spans, unclosed) = autorenwerkstatt_analysis::quotes::scan(&scene.text);
    let issues = autorenwerkstatt_analysis::punctuation::check(&scene.text);
    Ok(serde_json::json!({
        "style": style,
        "dialogue_spans": spans,
        "unclosed_quotes": unclosed,
        "punctuation_issues": issues,
    }))
}

#[tauri::command]
fn continuity_report(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let findings = autorenwerkstatt_continuity::check_all(&project.work);
    serde_json::to_value(&findings).map_err(|e| e.to_string())
}

#[tauri::command]
fn export_work(state: State<AppState>, format: String) -> Result<String, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let format = match format.as_str() {
        "markdown" => autorenwerkstatt_export::ExportFormat::Markdown,
        "txt" => autorenwerkstatt_export::ExportFormat::PlainText,
        "stage" => autorenwerkstatt_export::ExportFormat::StageManuscript,
        other => return Err(format!("Unbekanntes Format: {other}")),
    };
    autorenwerkstatt_export::export(&project.work, format).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Result<storage::AppSettings, String> {
    storage::load_settings(&state.config_dir).map_err(|e| e.to_string())
}

/// Ein-Klick: Einstellungen speichern, Router neu aufbauen und – falls
/// aktiviert – das lokale Modell automatisch herunterladen (Fortschritt per Channel).
#[tauri::command]
async fn apply_settings(
    state: State<'_, AppState>,
    settings: storage::AppSettings,
    on_progress: Channel<f32>,
) -> Result<String, String> {
    storage::save_settings(&state.config_dir, &settings).map_err(|e| e.to_string())?;
    let router = build_router(&settings, &state.models_dir);
    *state.router.lock().unwrap() = Some(router);

    let mut summary = vec!["Router neu aufgebaut.".to_string()];
    #[cfg(feature = "local-llama")]
    if settings.use_local {
        let model_path = if settings.local_model_file.trim().is_empty() {
            state.models_dir.join(autorenwerkstatt_ai::DEFAULT_MODEL.filename())
        } else {
            PathBuf::from(&settings.local_model_file)
        };
        if !model_path.is_file() {
            if settings.auto_download_model {
                on_progress.send(0.0).ok();
                let path = autorenwerkstatt_ai::download_model(
                    &autorenwerkstatt_ai::DEFAULT_MODEL,
                    &state.models_dir,
                    |p| {
                        let _ = on_progress.send(p);
                    },
                )
                .await
                .map_err(|e| e.to_string())?;
                summary.push(format!("Modell geladen: {}", path.display()));
            } else {
                return Err(format!(
                    "Modell fehlt: {} (Auto-Download deaktiviert)",
                    model_path.display()
                ));
            }
        } else {
            summary.push(format!("Lokales Modell vorhanden: {}", model_path.display()));
        }
    }
    summary.push("Einstellungen gespeichert.".to_string());
    Ok(summary.join("\n"))
}

#[tauri::command]
async fn ensure_local_model(
    state: State<'_, AppState>,
    on_progress: Channel<f32>,
) -> Result<String, String> {
    let dest = state.models_dir.clone();
    let path = autorenwerkstatt_ai::download_model(
        &autorenwerkstatt_ai::DEFAULT_MODEL,
        &dest,
        |p| {
            let _ = on_progress.send(p);
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
async fn ai_complete(
    state: State<'_, AppState>,
    task: String,
    system: Option<String>,
    user: String,
    on_token: Channel<String>,
) -> Result<String, String> {
    let router = state
        .router
        .lock()
        .unwrap()
        .clone()
        .ok_or("KI nicht konfiguriert (configure_ai aufrufen)")?;
    let prompt = Prompt { system, user };
    let mut sink = |t: String| {
        let _ = on_token.send(t);
    };
    router
        .complete_stream(task_from_str(&task), &prompt, &mut sink)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn extract_scene_entities(
    state: State<'_, AppState>,
    scene_id: String,
) -> Result<serde_json::Value, String> {
    let (router, scene_text, scene_ref) = {
        let project = state.project.lock().unwrap();
        let project = project.as_ref().ok_or("Kein Projekt geöffnet")?;
        let (chapter, scene) = project
            .work
            .find_scene(&scene_id)
            .ok_or("Szene nicht gefunden")?;
        (
            state
                .router
                .lock()
                .unwrap()
                .clone()
                .ok_or("KI nicht konfiguriert")?,
            scene.text.clone(),
            autorenwerkstatt_core::SceneRef {
                chapter_id: chapter.id.clone(),
                scene_id: scene.id.clone(),
            },
        )
    };
    let existing_chars: Vec<String> = {
        let project = state.project.lock().unwrap();
        project
            .as_ref()
            .map(|p| p.work.characters.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default()
    };
    let existing_terms: Vec<String> = {
        let project = state.project.lock().unwrap();
        project
            .as_ref()
            .map(|p| p.work.glossary.iter().map(|g| g.term.clone()).collect())
            .unwrap_or_default()
    };
    let characters = autorenwerkstatt_ai::extract::extract_characters_via_router(
        &router,
        &scene_text,
        &existing_chars,
    )
    .await
    .map_err(|e| e.to_string())?;
    let glossary = autorenwerkstatt_ai::extract::extract_glossary_via_router(
        &router,
        &scene_text,
        &existing_terms,
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "scene_ref": scene_ref,
        "character_drafts": characters,
        "glossary_drafts": glossary,
    }))
}

#[tauri::command]
fn apply_extracted_entities(
    state: State<AppState>,
    character_drafts: Vec<autorenwerkstatt_ai::extract::CharacterDraft>,
    glossary_drafts: Vec<autorenwerkstatt_ai::extract::GlossaryDraft>,
    scene_ref: Option<autorenwerkstatt_core::SceneRef>,
) -> Result<serde_json::Value, String> {
    let mut guard = state.project.lock().unwrap();
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let log = autorenwerkstatt_ai::extract::apply_character_drafts(
        &mut project.work,
        &character_drafts,
        scene_ref.clone(),
    );
    let added = autorenwerkstatt_ai::extract::apply_glossary_drafts(
        &mut project.work,
        &glossary_drafts,
        scene_ref,
    );
    storage::save_project(project).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "log": log, "glossary_added": added }))
}

#[tauri::command]
fn series_context(state: State<AppState>) -> Result<String, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    Ok(autorenwerkstatt_continuity::series_context_export(
        &project.work,
    ))
}

#[tauri::command]
fn spellcheck_text(text: String, dict_path: String) -> Result<serde_json::Value, String> {
    let dict = autorenwerkstatt_analysis::Dictionary::from_file(&PathBuf::from(&dict_path))
        .map_err(|e| format!("Wörterbuch „{dict_path}“ nicht ladbar: {e}"))?;
    let issues = dict.check(&text);
    serde_json::to_value(&issues).map_err(|e| e.to_string())
}

#[tauri::command]
fn thesaurus_lookup(term: String, thesaurus_path: String, register: Option<String>) -> Result<Vec<String>, String> {
    let th = autorenwerkstatt_analysis::Thesaurus::from_file(&PathBuf::from(&thesaurus_path))
        .map_err(|e| format!("Thesaurus „{thesaurus_path}“ nicht ladbar: {e}"))?;
    Ok(th.lookup(&term, register.as_deref()))
}

#[tauri::command]
fn enqueue_scene_review(state: State<AppState>, scene_id: String) -> Result<usize, String> {
    let mut guard = state.project.lock().unwrap();
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let (chapter, scene) = project
        .work
        .find_scene(&scene_id)
        .ok_or("Szene nicht gefunden")?;
    let scene_ref = autorenwerkstatt_core::SceneRef {
        chapter_id: chapter.id.clone(),
        scene_id: scene.id.clone(),
    };
    let text = scene.text.clone();
    let mut queue = storage::load_review_queue(&project.root).map_err(|e| e.to_string())?;
    let before = queue.len();
    for issue in autorenwerkstatt_analysis::punctuation::check(&text) {
        let replacement = issue.suggestions.first().cloned();
        let mut sug = autorenwerkstatt_core::Suggestion::new(
            autorenwerkstatt_core::SuggestionKind::Punctuation,
            scene_ref.clone(),
            issue.message,
        );
        if let Some(r) = replacement {
            sug = sug.text_edit(issue.offset, issue.offset + issue.len, r);
        }
        queue.push(sug);
    }
    for unclosed in autorenwerkstatt_analysis::quotes::scan(&text).1 {
        queue.push(autorenwerkstatt_core::Suggestion::new(
            autorenwerkstatt_core::SuggestionKind::Dialogue,
            scene_ref.clone(),
            format!("Ungeschlossenes Anführungszeichen an Offset {}", unclosed.offset),
        ));
    }
    storage::save_review_queue(&project.root, &queue).map_err(|e| e.to_string())?;
    Ok(queue.len() - before)
}

#[tauri::command]
fn review_queue(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let queue = storage::load_review_queue(&project.root).map_err(|e| e.to_string())?;
    serde_json::to_value(&queue).map_err(|e| e.to_string())
}

#[tauri::command]
fn resolve_suggestion(state: State<AppState>, id: String, accept: bool) -> Result<bool, String> {
    let mut guard = state.project.lock().unwrap();
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let mut queue = storage::load_review_queue(&project.root).map_err(|e| e.to_string())?;
    let Some(pos) = queue.iter().position(|s| s.id == id) else {
        return Err("Vorschlag nicht gefunden".into());
    };
    let sug = queue.remove(pos);
    if !accept {
        let mut rejected = sug.clone();
        rejected.status = autorenwerkstatt_core::SuggestionStatus::Rejected;
        queue.push(rejected);
        storage::save_review_queue(&project.root, &queue).map_err(|e| e.to_string())?;
        return Ok(false);
    }
    let applied = if let Some(scene) = project.work.find_scene_mut(&sug.scene_ref.scene_id) {
        if autorenwerkstatt_editor::apply_suggestion(scene, &sug) {
            let snapshot = scene.clone();
            let _ = storage::snapshot_scene(&project.root, &snapshot);
            let _ = storage::save_scene(project, &snapshot);
            true
        } else {
            false
        }
    } else {
        false
    };
    let mut accepted = sug.clone();
    accepted.status = autorenwerkstatt_core::SuggestionStatus::Accepted;
    queue.push(accepted);
    storage::save_review_queue(&project.root, &queue).map_err(|e| e.to_string())?;
    Ok(applied)
}

#[tauri::command]
fn scene_cards(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    serde_json::to_value(autorenwerkstatt_continuity::scene_cards(&project.work))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn beat_sheet(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    serde_json::to_value(autorenwerkstatt_continuity::beat_sheet(&project.work))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_to_file(
    state: State<AppState>,
    format: String,
    dest_path: String,
) -> Result<usize, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let bytes = match format.as_str() {
        "epub" => autorenwerkstatt_export::export_bytes(&project.work, autorenwerkstatt_export::ExportFormat::Epub),
        "pdf" => autorenwerkstatt_export::export_bytes(&project.work, autorenwerkstatt_export::ExportFormat::Pdf),
        "markdown" => autorenwerkstatt_export::export_bytes(&project.work, autorenwerkstatt_export::ExportFormat::Markdown),
        "txt" => autorenwerkstatt_export::export_bytes(&project.work, autorenwerkstatt_export::ExportFormat::PlainText),
        "stage" => autorenwerkstatt_export::export_bytes(&project.work, autorenwerkstatt_export::ExportFormat::StageManuscript),
        other => return Err(format!("Unbekanntes Format: {other}")),
    }
    .map_err(|e| e.to_string())?;
    std::fs::write(&dest_path, &bytes).map_err(|e| e.to_string())?;
    Ok(bytes.len())
}

#[tauri::command]
fn check_separations(state: State<AppState>, scene_id: String) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let (_, scene) = project.work.find_scene(&scene_id).ok_or("Szene nicht gefunden")?;
    let issues = autorenwerkstatt_export::check_separations(&scene.text).map_err(|e| e.to_string())?;
    serde_json::to_value(&issues).map_err(|e| e.to_string())
}

#[tauri::command]
fn record_stats(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let stats = storage::record_word_count(&project.root, project.work.word_count())
        .map_err(|e| e.to_string())?;
    serde_json::to_value(storage::goal_progress(&stats)).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_prompts(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let prompts = storage::load_prompts(&project.root).map_err(|e| e.to_string())?;
    serde_json::to_value(&prompts).map_err(|e| e.to_string())
}

#[tauri::command]
fn render_prompt(state: State<AppState>, name: String, scene_text: String) -> Result<String, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let prompts = storage::load_prompts(&project.root).map_err(|e| e.to_string())?;
    let tmpl = prompts.iter().find(|p| p.name == name).ok_or("Prompt nicht gefunden")?;
    let mut vars = std::collections::HashMap::new();
    vars.insert("scene".to_string(), scene_text);
    Ok(storage::render(&tmpl.template, &vars))
}

#[tauri::command]
fn diff_snapshots(
    state: State<AppState>,
    scene_id: String,
    older: usize,
    newer: usize,
) -> Result<serde_json::Value, String> {
    let guard = state.project.lock().unwrap();
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let snaps = storage::list_snapshots(&project.root, &scene_id).map_err(|e| e.to_string())?;
    if snaps.len() < 2 || older >= snaps.len() || newer >= snaps.len() || older == newer {
        return Err("Ungültige Snapshot-Indizes".into());
    }
    let old = std::fs::read_to_string(&snaps[older]).map_err(|e| e.to_string())?;
    let new = std::fs::read_to_string(&snaps[newer]).map_err(|e| e.to_string())?;
    serde_json::to_value(autorenwerkstatt_editor::diff_lines(&old, &new)).map_err(|e| e.to_string())
}

fn default_models_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("autorenwerkstatt").join("models")
}

fn main() {
    let config_dir = default_models_dir()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let models_dir = config_dir.join("models");
    tauri::Builder::default()
        .manage(AppState {
            project: Mutex::new(None),
            router: Mutex::new(None),
            models_dir,
            config_dir,
        })
        .invoke_handler(tauri::generate_handler![
            create_project,
            open_project,
            get_structure,
            get_scene,
            save_scene,
            analyze_scene,
            continuity_report,
            export_work,
            get_settings,
            apply_settings,
            ensure_local_model,
            ai_complete,
            extract_scene_entities,
            apply_extracted_entities,
            series_context,
            spellcheck_text,
            thesaurus_lookup,
            enqueue_scene_review,
            review_queue,
            resolve_suggestion,
            scene_cards,
            beat_sheet,
            export_to_file,
            check_separations,
            record_stats,
            list_prompts,
            render_prompt,
            diff_snapshots,
        ])
        .run(tauri::generate_context!())
        .expect("Fehler beim Starten der App");
}
