//! Tauri-Backend: exponiert alle Core-/Storage-/Analyse-/KI-/Export-/Updater-Funktionen
//! als Tauri-Commands, sodass ausnahmslos alles über die GUI bedient werden kann.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod updater;

use autorenwerkstatt_ai::{MistralClient, Prompt, Router, RoutingConfig, Task};
use autorenwerkstatt_core::{
    Chapter, Character, GlossaryEntry, Part, Scene, Status, TimelineEvent, WorkKind,
};
use autorenwerkstatt_storage as storage;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{ipc::Channel, AppHandle, State};

struct AppState {
    project: Mutex<Option<storage::Project>>,
    router: Mutex<Option<Router>>,
    models_dir: PathBuf,
    config_dir: PathBuf,
}

fn lock_state<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, String> {
    m.lock().map_err(|_| "Interner Sperrfehler".to_string())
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

fn status_from_str(s: &str) -> Status {
    match s {
        "revised" => Status::Revised,
        "done" => Status::Done,
        _ => Status::Draft,
    }
}

fn work_kind_from_str(s: &str) -> WorkKind {
    match s {
        "stage" => WorkKind::Stage,
        _ => WorkKind::Novel,
    }
}

fn build_router(settings: &storage::AppSettings, _models_dir: &PathBuf) -> Router {
    let mut providers: Vec<Arc<dyn autorenwerkstatt_ai::LlmProvider>> = Vec::new();
    if !settings.mistral_api_key.trim().is_empty() {
        providers.push(Arc::new(MistralClient::with_model(
            settings.mistral_api_key.clone(),
            settings.mistral_model.clone(),
        )));
    }
    #[cfg(feature = "local-llama")]
    if settings.use_local {
        let model_path = if settings.local_model_file.trim().is_empty() {
            _models_dir.join(autorenwerkstatt_ai::DEFAULT_MODEL.filename())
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
        .map(|(k, v)| (task_from_str(k), v.clone()))
        .collect();
    Router::new(providers, RoutingConfig { preferences })
}

fn remember_last_project(config_dir: &PathBuf, path: &str) {
    if let Ok(mut settings) = storage::load_settings(config_dir) {
        settings.last_project_path = path.to_string();
        let _ = storage::save_settings(config_dir, &settings);
    }
}

// ---------- Native Datei-/Ordner-Dialoge ----------

#[tauri::command]
async fn pick_folder(title: Option<String>) -> Option<String> {
    let mut dlg = rfd::AsyncFileDialog::new();
    if let Some(t) = title {
        dlg = dlg.set_title(t);
    }
    dlg.pick_folder()
        .await
        .map(|h| h.path().to_string_lossy().into_owned())
}

#[tauri::command]
async fn pick_file(title: Option<String>, extensions: Option<Vec<String>>) -> Option<String> {
    let mut dlg = rfd::AsyncFileDialog::new();
    if let Some(t) = title {
        dlg = dlg.set_title(t);
    }
    if let Some(exts) = extensions {
        let refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
        if !refs.is_empty() {
            dlg = dlg.add_filter("Dateien", &refs);
        }
    }
    dlg.pick_file()
        .await
        .map(|h| h.path().to_string_lossy().into_owned())
}

#[tauri::command]
async fn pick_save_file(
    title: Option<String>,
    default_name: Option<String>,
    extension: Option<String>,
) -> Option<String> {
    let mut dlg = rfd::AsyncFileDialog::new();
    if let Some(t) = title {
        dlg = dlg.set_title(t);
    }
    if let Some(name) = default_name {
        dlg = dlg.set_file_name(name);
    }
    if let Some(ext) = extension {
        dlg = dlg.add_filter(&ext.to_uppercase(), &[ext.as_str()]);
    }
    dlg.save_file()
        .await
        .map(|h| h.path().to_string_lossy().into_owned())
}

// ---------- Projekt & Werk ----------

#[tauri::command]
fn create_project(
    state: State<AppState>,
    path: String,
    kind: String,
    title: String,
) -> Result<String, String> {
    let kind_enum = work_kind_from_str(&kind);
    let mut project =
        storage::create_project(&PathBuf::from(&path), kind_enum, title).map_err(|e| e.to_string())?;
    // Direkt eine erste Struktur (Teil/Akt -> Kapitel -> Szene) anlegen, damit man sofort schreiben kann.
    let part_title = if kind_enum == WorkKind::Stage {
        "Akt 1"
    } else {
        "Teil 1"
    };
    let mut part = Part::new(part_title, 1);
    let mut chapter = Chapter::new("Kapitel 1", 1);
    chapter.scenes.push(Scene::new("Szene 1"));
    part.chapters.push(chapter);
    project.work.parts.push(part);
    storage::save_project(&project).map_err(|e| e.to_string())?;

    let title_out = project.work.title.clone();
    *lock_state(&state.project)? = Some(project);
    remember_last_project(&state.config_dir, &path);
    Ok(title_out)
}

#[tauri::command]
fn open_project(state: State<AppState>, path: String) -> Result<String, String> {
    let project = storage::open_project(&PathBuf::from(&path)).map_err(|e| e.to_string())?;
    let title = project.work.title.clone();
    *lock_state(&state.project)? = Some(project);
    remember_last_project(&state.config_dir, &path);
    Ok(title)
}

#[tauri::command]
fn update_work_meta(state: State<AppState>, title: String, kind: String) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err("Titel darf nicht leer sein".into());
    }
    project.work.title = trimmed.to_string();
    project.work.kind = work_kind_from_str(&kind);
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_structure(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    serde_json::to_value(&project.work).map_err(|e| e.to_string())
}

// ---------- Struktur-CRUD (Teile, Kapitel, Szenen) ----------

#[tauri::command]
fn add_part(state: State<AppState>, title: String) -> Result<String, String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let order = (project.work.parts.len() + 1) as u32;
    let part = Part::new(title.trim(), order);
    let id = part.id.clone();
    project.work.parts.push(part);
    project.work.renumber();
    storage::save_work_meta(project).map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
fn rename_part(state: State<AppState>, part_id: String, title: String) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let part = project
        .work
        .find_part_mut(&part_id)
        .ok_or("Teil nicht gefunden")?;
    part.title = title.trim().to_string();
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_part(state: State<AppState>, part_id: String) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let pos = project
        .work
        .parts
        .iter()
        .position(|p| p.id == part_id)
        .ok_or("Teil nicht gefunden")?;
    let removed = project.work.parts.remove(pos);
    for ch in removed.chapters {
        for sc in ch.scenes {
            storage::delete_scene_files(&project.root, &sc.id);
        }
    }
    project.work.renumber();
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn move_part(state: State<AppState>, part_id: String, direction: i32) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let len = project.work.parts.len();
    let Some(pos) = project.work.parts.iter().position(|p| p.id == part_id) else {
        return Err("Teil nicht gefunden".into());
    };
    let target = (pos as i32 + direction).clamp(0, len.saturating_sub(1) as i32) as usize;
    if target != pos {
        project.work.parts.swap(pos, target);
        project.work.renumber();
        storage::save_work_meta(project).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn add_chapter(
    state: State<AppState>,
    part_id: String,
    title: String,
    word_target: Option<u64>,
) -> Result<String, String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let part = project
        .work
        .find_part_mut(&part_id)
        .ok_or("Teil nicht gefunden")?;
    let mut chapter = Chapter::new(title.trim(), 0);
    chapter.word_target = word_target;
    let id = chapter.id.clone();
    part.chapters.push(chapter);
    project.work.renumber();
    storage::save_work_meta(project).map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
fn update_chapter(
    state: State<AppState>,
    chapter_id: String,
    title: String,
    word_target: Option<u64>,
    status: String,
) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let chapter = project
        .work
        .find_chapter_mut(&chapter_id)
        .ok_or("Kapitel nicht gefunden")?;
    chapter.title = title.trim().to_string();
    chapter.word_target = word_target;
    chapter.status = status_from_str(&status);
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_chapter(state: State<AppState>, chapter_id: String) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let mut removed_scenes = Vec::new();
    let mut found = false;
    for part in &mut project.work.parts {
        if let Some(pos) = part.chapters.iter().position(|c| c.id == chapter_id) {
            let ch = part.chapters.remove(pos);
            removed_scenes.extend(ch.scenes.into_iter().map(|s| s.id));
            found = true;
            break;
        }
    }
    if !found {
        return Err("Kapitel nicht gefunden".into());
    }
    for sid in removed_scenes {
        storage::delete_scene_files(&project.root, &sid);
    }
    project.work.renumber();
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn move_chapter(state: State<AppState>, chapter_id: String, direction: i32) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    for part in &mut project.work.parts {
        if let Some(pos) = part.chapters.iter().position(|c| c.id == chapter_id) {
            let len = part.chapters.len();
            let target = (pos as i32 + direction).clamp(0, len.saturating_sub(1) as i32) as usize;
            if target != pos {
                part.chapters.swap(pos, target);
                project.work.renumber();
                storage::save_work_meta(project).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
    }
    Err("Kapitel nicht gefunden".into())
}

#[tauri::command]
fn add_scene(state: State<AppState>, chapter_id: String, title: String) -> Result<String, String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let scene = Scene::new(title.trim());
    let id = scene.id.clone();
    {
        let chapter = project
            .work
            .find_chapter_mut(&chapter_id)
            .ok_or("Kapitel nicht gefunden")?;
        chapter.scenes.push(scene.clone());
    }
    storage::save_scene(project, &scene).map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
fn delete_scene(state: State<AppState>, scene_id: String) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let mut found = false;
    for part in &mut project.work.parts {
        for chapter in &mut part.chapters {
            if let Some(pos) = chapter.scenes.iter().position(|s| s.id == scene_id) {
                chapter.scenes.remove(pos);
                found = true;
                break;
            }
        }
    }
    if !found {
        return Err("Szene nicht gefunden".into());
    }
    storage::delete_scene_files(&project.root, &scene_id);
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn move_scene(state: State<AppState>, scene_id: String, direction: i32) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    for part in &mut project.work.parts {
        for chapter in &mut part.chapters {
            if let Some(pos) = chapter.scenes.iter().position(|s| s.id == scene_id) {
                let len = chapter.scenes.len();
                let target =
                    (pos as i32 + direction).clamp(0, len.saturating_sub(1) as i32) as usize;
                if target != pos {
                    chapter.scenes.swap(pos, target);
                    storage::save_work_meta(project).map_err(|e| e.to_string())?;
                }
                return Ok(());
            }
        }
    }
    Err("Szene nicht gefunden".into())
}

#[tauri::command]
fn get_scene(state: State<AppState>, scene_id: String) -> Result<Scene, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let (_, scene) = project
        .work
        .find_scene(&scene_id)
        .ok_or("Szene nicht gefunden")?;
    Ok(scene.clone())
}

#[tauri::command]
fn save_scene(state: State<AppState>, scene: Scene) -> Result<u64, String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let current = project
        .work
        .find_scene_mut(&scene.id)
        .ok_or("Szene nicht gefunden")?;
    if current.text != scene.text && !current.text.is_empty() {
        storage::snapshot_scene(&project.root, current).map_err(|e| e.to_string())?;
    }
    *current = scene.clone();
    storage::save_scene(project, &scene).map_err(|e| e.to_string())?;
    let daily_goal = storage::load_settings(&state.config_dir)
        .ok()
        .map(|s| s.daily_word_goal);
    let _ = storage::record_word_count_with_goal(
        &project.root,
        project.work.word_count(),
        daily_goal,
    );
    Ok(scene.word_count())
}

// ---------- Figuren, Glossar, Timeline CRUD ----------

#[tauri::command]
fn upsert_character(state: State<AppState>, mut character: Character) -> Result<String, String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    if character.name.trim().is_empty() {
        return Err("Name der Figur darf nicht leer sein".into());
    }
    character.name = character.name.trim().to_string();
    if character.id.trim().is_empty() {
        character.id = uuid::Uuid::new_v4().to_string();
    }
    let id = character.id.clone();
    if let Some(existing) = project.work.find_character_mut(&id) {
        *existing = character;
    } else {
        project.work.characters.push(character);
    }
    storage::save_work_meta(project).map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
fn delete_character(state: State<AppState>, character_id: String) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let before = project.work.characters.len();
    project.work.characters.retain(|c| c.id != character_id);
    if project.work.characters.len() == before {
        return Err("Figur nicht gefunden".into());
    }
    // Referenzen aus Szenen entfernen.
    for part in &mut project.work.parts {
        for ch in &mut part.chapters {
            for sc in &mut ch.scenes {
                if sc.pov.as_deref() == Some(&character_id) {
                    sc.pov = None;
                }
                sc.present_characters.retain(|id| id != &character_id);
            }
        }
    }
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_glossary_entry(
    state: State<AppState>,
    original_term: Option<String>,
    entry: GlossaryEntry,
) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    if entry.term.trim().is_empty() {
        return Err("Begriff darf nicht leer sein".into());
    }
    let key = original_term.as_deref().unwrap_or(&entry.term).to_lowercase();
    if let Some(existing) = project
        .work
        .glossary
        .iter_mut()
        .find(|g| g.term.to_lowercase() == key)
    {
        existing.term = entry.term.trim().to_string();
        existing.definition = entry.definition.trim().to_string();
    } else {
        project.work.glossary.push(GlossaryEntry {
            term: entry.term.trim().to_string(),
            definition: entry.definition.trim().to_string(),
            occurrences: entry.occurrences,
        });
    }
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_glossary_entry(state: State<AppState>, term: String) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let key = term.to_lowercase();
    project.work.glossary.retain(|g| g.term.to_lowercase() != key);
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_timeline_event(
    state: State<AppState>,
    mut event: TimelineEvent,
) -> Result<String, String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    if event.title.trim().is_empty() {
        return Err("Titel des Ereignisses darf nicht leer sein".into());
    }
    event.title = event.title.trim().to_string();
    event.time_marker = event.time_marker.trim().to_string();
    if event.id.trim().is_empty() {
        event.id = uuid::Uuid::new_v4().to_string();
    }
    let id = event.id.clone();
    if let Some(existing) = project.work.timeline.iter_mut().find(|e| e.id == id) {
        *existing = event;
    } else {
        project.work.timeline.push(event);
    }
    storage::save_work_meta(project).map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
fn delete_timeline_event(state: State<AppState>, event_id: String) -> Result<(), String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    project.work.timeline.retain(|e| e.id != event_id);
    storage::save_work_meta(project).map_err(|e| e.to_string())
}

// ---------- Analyse, Handwerk, Kontinuität ----------

#[tauri::command]
fn analyze_scene(state: State<AppState>, scene_id: String) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let (_, scene) = project
        .work
        .find_scene(&scene_id)
        .ok_or("Szene nicht gefunden")?;
    let style = autorenwerkstatt_analysis::style::analyze(&scene.text);
    let (spans, unclosed) = autorenwerkstatt_analysis::quotes::scan(&scene.text);
    let issues = autorenwerkstatt_analysis::punctuation::check(&scene.text);
    let separations =
        autorenwerkstatt_export::check_separations(&scene.text).unwrap_or_default();
    Ok(serde_json::json!({
        "style": style,
        "dialogue_spans": spans,
        "unclosed_quotes": unclosed,
        "punctuation_issues": issues,
        "separation_issues": separations,
    }))
}

#[tauri::command]
fn continuity_report(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let findings = autorenwerkstatt_continuity::check_all(&project.work);
    serde_json::to_value(&findings).map_err(|e| e.to_string())
}

#[tauri::command]
fn series_context(state: State<AppState>) -> Result<String, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    Ok(autorenwerkstatt_continuity::series_context_export(
        &project.work,
    ))
}

#[tauri::command]
fn spellcheck_text(
    state: State<AppState>,
    text: String,
    dict_path: Option<String>,
) -> Result<serde_json::Value, String> {
    let path = dict_path
        .filter(|p| !p.trim().is_empty())
        .or_else(|| {
            storage::load_settings(&state.config_dir)
                .ok()
                .map(|s| s.dict_path)
                .filter(|p| !p.trim().is_empty())
        })
        .ok_or("Kein Wörterbuch in den Einstellungen konfiguriert.")?;
    let dict = autorenwerkstatt_analysis::Dictionary::from_file(&PathBuf::from(&path))
        .map_err(|e| format!("Wörterbuch „{path}“ nicht ladbar: {e}"))?;
    let issues = dict.check(&text);
    serde_json::to_value(&issues).map_err(|e| e.to_string())
}

#[tauri::command]
fn thesaurus_lookup(
    state: State<AppState>,
    term: String,
    thesaurus_path: Option<String>,
    register: Option<String>,
) -> Result<Vec<String>, String> {
    let path = thesaurus_path
        .filter(|p| !p.trim().is_empty())
        .or_else(|| {
            storage::load_settings(&state.config_dir)
                .ok()
                .map(|s| s.thesaurus_path)
                .filter(|p| !p.trim().is_empty())
        })
        .ok_or("Kein Thesaurus in den Einstellungen konfiguriert.")?;
    let th = autorenwerkstatt_analysis::Thesaurus::from_file(&PathBuf::from(&path))
        .map_err(|e| format!("Thesaurus „{path}“ nicht ladbar: {e}"))?;
    Ok(th.lookup(&term, register.as_deref()))
}

#[tauri::command]
fn check_separations(
    state: State<AppState>,
    scene_id: String,
) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let (_, scene) = project
        .work
        .find_scene(&scene_id)
        .ok_or("Szene nicht gefunden")?;
    let issues =
        autorenwerkstatt_export::check_separations(&scene.text).map_err(|e| e.to_string())?;
    serde_json::to_value(&issues).map_err(|e| e.to_string())
}

// ---------- Review-Queue ----------

#[tauri::command]
fn enqueue_scene_review(state: State<AppState>, scene_id: String) -> Result<usize, String> {
    let mut guard = lock_state(&state.project)?;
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
    // Optional: Wörterbuch-Treffer ebenfalls als Review-Vorschläge einreihen, wenn konfiguriert.
    if let Ok(settings) = storage::load_settings(&state.config_dir) {
        if !settings.dict_path.trim().is_empty() {
            if let Ok(dict) =
                autorenwerkstatt_analysis::Dictionary::from_file(&PathBuf::from(&settings.dict_path))
            {
                for issue in dict.check(&text) {
                    let replacement = issue.suggestions.first().cloned();
                    let mut sug = autorenwerkstatt_core::Suggestion::new(
                        autorenwerkstatt_core::SuggestionKind::Spelling,
                        scene_ref.clone(),
                        issue.message,
                    );
                    if let Some(r) = replacement {
                        sug = sug.text_edit(issue.offset, issue.offset + issue.len, r);
                    }
                    queue.push(sug);
                }
            }
        }
    }
    storage::save_review_queue(&project.root, &queue).map_err(|e| e.to_string())?;
    Ok(queue.len() - before)
}

#[tauri::command]
fn review_queue(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let queue = storage::load_review_queue(&project.root).map_err(|e| e.to_string())?;
    serde_json::to_value(&queue).map_err(|e| e.to_string())
}

#[tauri::command]
fn resolve_suggestion(state: State<AppState>, id: String, accept: bool) -> Result<bool, String> {
    let mut guard = lock_state(&state.project)?;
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
        let before_snapshot = scene.clone();
        if autorenwerkstatt_editor::apply_suggestion(scene, &sug) {
            let after_scene = scene.clone();
            let _ = storage::snapshot_scene(&project.root, &before_snapshot);
            let _ = storage::save_scene(project, &after_scene);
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
fn clear_resolved_suggestions(state: State<AppState>) -> Result<usize, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let mut queue = storage::load_review_queue(&project.root).map_err(|e| e.to_string())?;
    let before = queue.len();
    queue.retain(|s| s.is_pending());
    let removed = before - queue.len();
    storage::save_review_queue(&project.root, &queue).map_err(|e| e.to_string())?;
    Ok(removed)
}

// ---------- Corkboard & Beat-Sheet ----------

#[tauri::command]
fn scene_cards(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    serde_json::to_value(autorenwerkstatt_continuity::scene_cards(&project.work))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn beat_sheet(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    serde_json::to_value(autorenwerkstatt_continuity::beat_sheet(&project.work))
        .map_err(|e| e.to_string())
}

// ---------- Export ----------

#[tauri::command]
fn export_work(state: State<AppState>, format: String) -> Result<String, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let format = match format.as_str() {
        "markdown" => autorenwerkstatt_export::ExportFormat::Markdown,
        "txt" => autorenwerkstatt_export::ExportFormat::PlainText,
        "stage" => autorenwerkstatt_export::ExportFormat::StageManuscript,
        other => return Err(format!("Unbekanntes Text-Format: {other}")),
    };
    autorenwerkstatt_export::export(&project.work, format).map_err(|e| e.to_string())
}

#[tauri::command]
fn export_to_file(
    state: State<AppState>,
    format: String,
    dest_path: String,
) -> Result<usize, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let bytes = match format.as_str() {
        "epub" => autorenwerkstatt_export::export_bytes(
            &project.work,
            autorenwerkstatt_export::ExportFormat::Epub,
        ),
        "pdf" => autorenwerkstatt_export::export_bytes(
            &project.work,
            autorenwerkstatt_export::ExportFormat::Pdf,
        ),
        "markdown" => autorenwerkstatt_export::export_bytes(
            &project.work,
            autorenwerkstatt_export::ExportFormat::Markdown,
        ),
        "txt" => autorenwerkstatt_export::export_bytes(
            &project.work,
            autorenwerkstatt_export::ExportFormat::PlainText,
        ),
        "stage" => autorenwerkstatt_export::export_bytes(
            &project.work,
            autorenwerkstatt_export::ExportFormat::StageManuscript,
        ),
        other => return Err(format!("Unbekanntes Format: {other}")),
    }
    .map_err(|e| e.to_string())?;
    std::fs::write(&dest_path, &bytes).map_err(|e| e.to_string())?;
    Ok(bytes.len())
}

#[tauri::command]
fn save_text_file(dest_path: String, content: String) -> Result<usize, String> {
    std::fs::write(&dest_path, content.as_bytes()).map_err(|e| e.to_string())?;
    Ok(content.len())
}

// ---------- Statistik & Prompts ----------

#[tauri::command]
fn record_stats(state: State<AppState>) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let daily_goal = storage::load_settings(&state.config_dir)
        .ok()
        .map(|s| s.daily_word_goal);
    let total_words = project.work.word_count();
    let stats = storage::record_word_count_with_goal(&project.root, total_words, daily_goal)
        .map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "total_words": total_words,
        "daily_goal": stats.daily_goal.unwrap_or(500),
        "entries": stats.entries,
        "progress": storage::goal_progress(&stats),
        "scene_count": project.work.scene_count(),
        "character_count": project.work.characters.len(),
        "glossary_count": project.work.glossary.len(),
    }))
}

#[tauri::command]
fn list_prompts(state: State<AppState>) -> Result<Vec<storage::PromptTemplate>, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    storage::load_prompts(&project.root).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_prompts(
    state: State<AppState>,
    prompts: Vec<storage::PromptTemplate>,
) -> Result<(), String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    storage::save_prompts(&project.root, &prompts).map_err(|e| e.to_string())
}

#[tauri::command]
fn render_prompt(
    state: State<AppState>,
    name: String,
    scene_text: String,
) -> Result<String, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let prompts = storage::load_prompts(&project.root).map_err(|e| e.to_string())?;
    let tmpl = prompts
        .iter()
        .find(|p| p.name == name)
        .ok_or("Prompt nicht gefunden")?;
    let mut vars = HashMap::new();
    vars.insert("scene".to_string(), scene_text);
    Ok(storage::render(&tmpl.template, &vars))
}

// ---------- Snapshots & Diff ----------

#[derive(Debug, Serialize, Deserialize)]
struct SnapshotInfo {
    index: usize,
    filename: String,
    timestamp_secs: u64,
    word_count: usize,
    preview: String,
}

#[tauri::command]
fn list_snapshots(state: State<AppState>, scene_id: String) -> Result<Vec<SnapshotInfo>, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let snaps = storage::list_snapshots(&project.root, &scene_id).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(snaps.len());
    for (index, path) in snaps.iter().enumerate() {
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let stem = path.file_stem().and_then(|n| n.to_str()).unwrap_or("0");
        let nanos = stem.parse::<u128>().unwrap_or(0);
        let timestamp_secs = (nanos / 1_000_000_000) as u64;
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let word_count = text.split_whitespace().count();
        let preview: String = text.chars().take(80).collect();
        out.push(SnapshotInfo {
            index,
            filename,
            timestamp_secs,
            word_count,
            preview,
        });
    }
    Ok(out)
}

#[tauri::command]
fn diff_snapshots(
    state: State<AppState>,
    scene_id: String,
    older: usize,
    newer: Option<usize>,
) -> Result<serde_json::Value, String> {
    let guard = lock_state(&state.project)?;
    let project = guard.as_ref().ok_or("Kein Projekt geöffnet")?;
    let snaps = storage::list_snapshots(&project.root, &scene_id).map_err(|e| e.to_string())?;
    if older >= snaps.len() {
        return Err("Ungültiger Snapshot-Index".into());
    }
    let old = std::fs::read_to_string(&snaps[older]).map_err(|e| e.to_string())?;
    let new = match newer {
        Some(idx) => {
            if idx >= snaps.len() {
                return Err("Ungültiger Vergleichs-Snapshot-Index".into());
            }
            std::fs::read_to_string(&snaps[idx]).map_err(|e| e.to_string())?
        }
        None => {
            let (_, scene) = project
                .work
                .find_scene(&scene_id)
                .ok_or("Szene nicht gefunden")?;
            scene.text.clone()
        }
    };
    serde_json::to_value(autorenwerkstatt_editor::diff_lines(&old, &new))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_snapshot(
    state: State<AppState>,
    scene_id: String,
    index: usize,
) -> Result<Scene, String> {
    let mut guard = lock_state(&state.project)?;
    let project = guard.as_mut().ok_or("Kein Projekt geöffnet")?;
    let snaps = storage::list_snapshots(&project.root, &scene_id).map_err(|e| e.to_string())?;
    if index >= snaps.len() {
        return Err("Ungültiger Snapshot-Index".into());
    }
    let restored_text = std::fs::read_to_string(&snaps[index]).map_err(|e| e.to_string())?;
    let updated = {
        let current = project
            .work
            .find_scene_mut(&scene_id)
            .ok_or("Szene nicht gefunden")?;
        let _ = storage::snapshot_scene(&project.root, current);
        current.text = restored_text;
        current.clone()
    };
    storage::save_scene(project, &updated).map_err(|e| e.to_string())?;
    Ok(updated)
}

// ---------- Einstellungen & KI ----------

#[tauri::command]
fn get_settings(state: State<AppState>) -> Result<storage::AppSettings, String> {
    storage::load_settings(&state.config_dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_ai_status(state: State<AppState>) -> Result<serde_json::Value, String> {
    let settings = storage::load_settings(&state.config_dir).map_err(|e| e.to_string())?;
    let local_compiled = cfg!(feature = "local-llama");
    let mistral_configured = !settings.mistral_api_key.trim().is_empty();
    Ok(serde_json::json!({
        "mistral_configured": mistral_configured,
        "mistral_model": settings.mistral_model,
        "local_compiled": local_compiled,
        "local_enabled": settings.use_local && local_compiled,
    }))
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
    *lock_state(&state.router)? = Some(router);

    let mut summary = vec!["KI-Router aktualisiert.".to_string()];
    #[cfg(feature = "local-llama")]
    if settings.use_local {
        let model_path = if settings.local_model_file.trim().is_empty() {
            state
                .models_dir
                .join(autorenwerkstatt_ai::DEFAULT_MODEL.filename())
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
    #[cfg(not(feature = "local-llama"))]
    if settings.use_local {
        summary.push(
            "Hinweis: Lokale KI ist in diesem Standard-Build nicht einkompiliert (Feature local-llama).".to_string(),
        );
    }
    let _ = on_progress.send(1.0);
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
    let router = lock_state(&state.router)?
        .clone()
        .ok_or("KI nicht konfiguriert – bitte in den Einstellungen einen API-Key hinterlegen.")?;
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
    let (router, scene_text, scene_ref, existing_chars, existing_terms) = {
        let project_guard = lock_state(&state.project)?;
        let project = project_guard.as_ref().ok_or("Kein Projekt geöffnet")?;
        let (chapter, scene) = project
            .work
            .find_scene(&scene_id)
            .ok_or("Szene nicht gefunden")?;
        let router = lock_state(&state.router)?
            .clone()
            .ok_or("KI nicht konfiguriert – bitte in den Einstellungen einen API-Key hinterlegen.")?;
        (
            router,
            scene.text.clone(),
            autorenwerkstatt_core::SceneRef {
                chapter_id: chapter.id.clone(),
                scene_id: scene.id.clone(),
            },
            project
                .work
                .characters
                .iter()
                .map(|c| c.name.clone())
                .collect::<Vec<_>>(),
            project
                .work
                .glossary
                .iter()
                .map(|g| g.term.clone())
                .collect::<Vec<_>>(),
        )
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
    let mut guard = lock_state(&state.project)?;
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
    storage::save_work_meta(project).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "log": log, "glossary_added": added }))
}

// ---------- Updater ----------

#[tauri::command]
fn get_app_version() -> String {
    updater::CURRENT_VERSION.to_string()
}

#[tauri::command]
async fn check_for_update() -> Result<updater::UpdateInfo, String> {
    updater::check_for_update().await
}

#[tauri::command]
async fn download_and_install_update(
    app: AppHandle,
    download_url: String,
    asset_name: String,
    exit_after_launch: bool,
    on_progress: Channel<f32>,
) -> Result<String, String> {
    let path = updater::download_installer(&download_url, &asset_name, |p| {
        let _ = on_progress.send(p);
    })
    .await?;
    updater::launch_installer(&path)?;
    let display = path.to_string_lossy().into_owned();
    if exit_after_launch {
        app.exit(0);
    }
    Ok(display)
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    updater::open_in_browser(&url)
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
    let initial_router = storage::load_settings(&config_dir)
        .ok()
        .map(|s| build_router(&s, &models_dir));

    tauri::Builder::default()
        .manage(AppState {
            project: Mutex::new(None),
            router: Mutex::new(initial_router),
            models_dir,
            config_dir,
        })
        .invoke_handler(tauri::generate_handler![
            // Dialoge
            pick_folder,
            pick_file,
            pick_save_file,
            // Projekt & Werk
            create_project,
            open_project,
            update_work_meta,
            get_structure,
            // Struktur-CRUD
            add_part,
            rename_part,
            delete_part,
            move_part,
            add_chapter,
            update_chapter,
            delete_chapter,
            move_chapter,
            add_scene,
            delete_scene,
            move_scene,
            get_scene,
            save_scene,
            // Figuren, Glossar, Timeline
            upsert_character,
            delete_character,
            upsert_glossary_entry,
            delete_glossary_entry,
            upsert_timeline_event,
            delete_timeline_event,
            // Analyse & Handwerk
            analyze_scene,
            continuity_report,
            series_context,
            spellcheck_text,
            thesaurus_lookup,
            check_separations,
            // Review-Queue
            enqueue_scene_review,
            review_queue,
            resolve_suggestion,
            clear_resolved_suggestions,
            // Corkboard & Beat-Sheet
            scene_cards,
            beat_sheet,
            // Export
            export_work,
            export_to_file,
            save_text_file,
            // Statistik & Prompts
            record_stats,
            list_prompts,
            save_prompts,
            render_prompt,
            // Snapshots
            list_snapshots,
            diff_snapshots,
            restore_snapshot,
            // Einstellungen & KI
            get_settings,
            get_ai_status,
            apply_settings,
            ensure_local_model,
            ai_complete,
            extract_scene_entities,
            apply_extracted_entities,
            // Updater
            get_app_version,
            check_for_update,
            download_and_install_update,
            open_url,
        ])
        .run(tauri::generate_context!())
        .expect("Fehler beim Starten der App");
}
