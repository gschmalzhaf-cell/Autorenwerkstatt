//! Tauri-Backend: exponiert die Core-/Storage-/Analyse-Crates als Commands.
//! Das Web-Frontend ruft sie per `invoke()` auf.

use autorenwerkstatt_core::{Scene, Work, WorkKind};
use autorenwerkstatt_storage as storage;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;

struct AppState {
    project: Mutex<Option<storage::Project>>,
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

fn main() {
    tauri::Builder::default()
        .manage(AppState {
            project: Mutex::new(None),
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
        ])
        .run(tauri::generate_context!())
        .expect("Fehler beim Starten der App");
}
