//! Ordnerbasiertes Projektformat.
//!
//! Layout eines Projekts:
//! ```text
//! <root>/
//!   work.json                  # Metadaten des Werks (Szenentexte ausgelassen)
//!   scenes/<scene_id>.json     # Szenen-Metadaten (text-Feld leer)
//!   scenes/<scene_id>.md       # Szenentext in Markdown
//!   snapshots/<scene_id>/<ts>.md  # Versions-Snapshots je Szene
//! ```

pub mod backup;
pub mod prompts;
pub mod recovery;
pub mod search;
pub mod settings;
pub mod stats;

pub use backup::{backup_project_zip, import_manuscript};
pub use prompts::{default_prompts, load_prompts, render, save_prompts, PromptTemplate};
pub use recovery::{clear_all_recoveries, clear_recovery, list_recoveries, write_recovery, RecoveryEntry};
pub use search::{replace_in_work, search_work, SearchHit, SearchQuery};
pub use settings::{load_settings, save_settings, AppSettings, SETTINGS_FILE};
pub use stats::{
    goal_progress, load_stats, record_word_count, record_word_count_with_goal, save_stats,
    today_day, StatEntry, Stats,
};

use autorenwerkstatt_core::{Scene, Suggestion, Work, WorkKind};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Projektpfad ist kein Autorenwerkstatt-Projekt: {0}")]
    NotAProject(PathBuf),
    #[error("I/O-Fehler: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON-Fehler: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, StorageError>;

pub const WORK_FILE: &str = "work.json";
pub const SCENES_DIR: &str = "scenes";
pub const SNAPSHOTS_DIR: &str = "snapshots";
pub const REVIEW_FILE: &str = "review.json";
const MAX_SNAPSHOTS_PER_SCENE: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WorkFile {
    format_version: u32,
    #[serde(flatten)]
    work: Work,
}

const FORMAT_VERSION: u32 = 1;

#[derive(Debug)]
pub struct Project {
    pub root: PathBuf,
    pub work: Work,
}

pub fn create_project(root: &Path, kind: WorkKind, title: impl Into<String>) -> Result<Project> {
    if root.exists() && root.read_dir()?.next().is_some() {
        return Err(StorageError::Io(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("Verzeichnis ist nicht leer: {}", root.display()),
        )));
    }
    std::fs::create_dir_all(root.join(SCENES_DIR))?;
    std::fs::create_dir_all(root.join(SNAPSHOTS_DIR))?;
    let project = Project {
        root: root.to_path_buf(),
        work: Work::new(kind, title),
    };
    save_project(&project)?;
    Ok(project)
}

pub fn open_project(root: &Path) -> Result<Project> {
    let work_file = root.join(WORK_FILE);
    if !work_file.is_file() {
        return Err(StorageError::NotAProject(root.to_path_buf()));
    }
    let raw = std::fs::read_to_string(&work_file)?;
    let file: WorkFile = serde_json::from_str(&raw)?;
    if file.format_version != FORMAT_VERSION {
        return Err(StorageError::Json(serde_json::Error::io(
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Unbekannte Formatversion {}", file.format_version),
            ),
        )));
    }
    let mut work = file.work;
    // Szenentexte aus den Markdown-Dateien nachladen (O(N) direkt über die Struktur).
    for part in &mut work.parts {
        for chapter in &mut part.chapters {
            for scene in &mut chapter.scenes {
                let md = root.join(SCENES_DIR).join(format!("{}.md", scene.id));
                if let Ok(text) = std::fs::read_to_string(&md) {
                    scene.text = text;
                }
            }
        }
    }
    Ok(Project {
        root: root.to_path_buf(),
        work,
    })
}

/// Speichert ausschließlich `work.json` (Metadaten, Struktur, Figuren, Glossar, Timeline),
/// ohne alle unveränderten Szenen-Markdown-Dateien neu zu schreiben.
pub fn save_work_meta(project: &Project) -> Result<()> {
    let mut work = project.work.clone();
    work.touch();
    for part in &mut work.parts {
        for chapter in &mut part.chapters {
            for scene in &mut chapter.scenes {
                scene.text.clear();
            }
        }
    }
    let file = WorkFile {
        format_version: FORMAT_VERSION,
        work,
    };
    let json = serde_json::to_string_pretty(&file)?;
    std::fs::write(project.root.join(WORK_FILE), json)?;
    Ok(())
}

pub fn save_project(project: &Project) -> Result<()> {
    let mut work = project.work.clone();
    work.touch();
    // Szenentexte separat als Markdown speichern, im work.json auslassen.
    for part in &mut work.parts {
        for chapter in &mut part.chapters {
            for scene in &mut chapter.scenes {
                write_scene_text(&project.root, scene)?;
                scene.text.clear();
            }
        }
    }
    let file = WorkFile {
        format_version: FORMAT_VERSION,
        work,
    };
    let json = serde_json::to_string_pretty(&file)?;
    std::fs::write(project.root.join(WORK_FILE), json)?;
    Ok(())
}

pub fn save_scene(project: &Project, scene: &Scene) -> Result<()> {
    let meta_path = project.root.join(SCENES_DIR).join(format!("{}.json", scene.id));
    let mut meta = scene.clone();
    meta.text.clear();
    std::fs::write(meta_path, serde_json::to_string_pretty(&meta)?)?;
    write_scene_text(&project.root, scene)?;
    save_work_meta(project)
}

/// Entfernt Szenendateien (`scenes/<id>.md` & `.json`) beim Löschen einer Szene.
pub fn delete_scene_files(root: &Path, scene_id: &str) {
    let _ = std::fs::remove_file(root.join(SCENES_DIR).join(format!("{scene_id}.md")));
    let _ = std::fs::remove_file(root.join(SCENES_DIR).join(format!("{scene_id}.json")));
}

fn write_scene_text(root: &Path, scene: &Scene) -> Result<()> {
    std::fs::write(
        root.join(SCENES_DIR).join(format!("{}.md", scene.id)),
        &scene.text,
    )?;
    Ok(())
}

/// Snapshot des aktuellen Szenentexts; behält die neuesten MAX_SNAPSHOTS_PER_SCENE.
pub fn snapshot_scene(root: &Path, scene: &Scene) -> Result<PathBuf> {
    let dir = root.join(SNAPSHOTS_DIR).join(&scene.id);
    std::fs::create_dir_all(&dir)?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = dir.join(format!("{nanos}.md"));
    std::fs::write(&path, &scene.text)?;
    prune_snapshots(&dir)?;
    Ok(path)
}

fn prune_snapshots(dir: &Path) -> Result<()> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|e| e == "md").unwrap_or(false))
        .collect();
    files.sort();
    while files.len() > MAX_SNAPSHOTS_PER_SCENE {
        std::fs::remove_file(&files.remove(0))?;
    }
    Ok(())
}

pub fn load_review_queue(root: &Path) -> Result<Vec<Suggestion>> {
    let path = root.join(REVIEW_FILE);
    if !path.is_file() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

pub fn save_review_queue(root: &Path, queue: &[Suggestion]) -> Result<()> {
    std::fs::write(root.join(REVIEW_FILE), serde_json::to_string_pretty(queue)?)?;
    Ok(())
}

pub fn list_snapshots(root: &Path, scene_id: &str) -> Result<Vec<PathBuf>> {
    let dir = root.join(SNAPSHOTS_DIR).join(scene_id);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|e| e == "md").unwrap_or(false))
        .collect();
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorenwerkstatt_core::{Chapter, Scene};

    fn sample_project(root: &Path) -> Project {
        let mut p = create_project(root, WorkKind::Novel, "Testroman").unwrap();
        let part = autorenwerkstatt_core::Part::new("Teil 1", 1);
        let mut chapter = Chapter::new("Kapitel 1", 1);
        let mut scene = Scene::new("Eröffnung");
        scene.text = "Es war einmal ein Autor. Er schrieb.".to_string();
        chapter.scenes.push(scene);
        let part = {
            let mut part = part;
            part.chapters.push(chapter);
            part
        };
        p.work.parts.push(part);
        save_project(&p).unwrap();
        p
    }

    #[test]
    fn create_open_save_roundtrip() {
        let dir = std::env::temp_dir().join(format!("aw-test-{}", uuid::Uuid::new_v4()));
        let p = sample_project(&dir);
        assert!(dir.join(WORK_FILE).is_file());
        assert!(dir.join(SCENES_DIR).is_dir());

        let loaded = open_project(&dir).unwrap();
        assert_eq!(loaded.work.title, "Testroman");
        assert_eq!(loaded.work.scene_count(), 1);
        let (_, scene) = loaded.work.iter_scenes().next().unwrap();
        assert_eq!(scene.text, "Es war einmal ein Autor. Er schrieb.");
        assert_eq!(scene.word_count(), 7);
        assert_eq!(p.work.word_count(), 7);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_non_project_dir() {
        let dir = std::env::temp_dir().join(format!("aw-empty-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(matches!(
            open_project(&dir),
            Err(StorageError::NotAProject(_))
        ));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn review_queue_roundtrip() {
        let dir = std::env::temp_dir().join(format!("aw-review-{}", uuid::Uuid::new_v4()));
        let p = sample_project(&dir);
        assert!(load_review_queue(&p.root).unwrap().is_empty());
        let sug = autorenwerkstatt_core::Suggestion::new(
            autorenwerkstatt_core::SuggestionKind::Punctuation,
            autorenwerkstatt_core::SceneRef {
                chapter_id: "c".into(),
                scene_id: "s".into(),
            },
            "Komma fehlt",
        );
        save_review_queue(&p.root, &[sug.clone()]).unwrap();
        let loaded = load_review_queue(&p.root).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, sug.id);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn snapshot_and_prune() {
        let dir = std::env::temp_dir().join(format!("aw-snap-{}", uuid::Uuid::new_v4()));
        let p = sample_project(&dir);
        let (_, scene) = p.work.iter_scenes().next().unwrap();
        let id = scene.id.clone();
        for i in 0..3 {
            let mut s = scene.clone();
            s.text = format!("Version {i}");
            snapshot_scene(&p.root, &s).unwrap();
        }
        let snaps = list_snapshots(&p.root, &id).unwrap();
        assert_eq!(snaps.len(), 3);
        std::fs::remove_dir_all(&dir).ok();
    }
}
