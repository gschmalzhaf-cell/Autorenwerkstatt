//! Crash-Recovery: speichert ungesicherte Editor-Entwürfe unter
//! `<projekt>/recovery/<scene_id>.md` und erkennt sie beim nächsten Start.

use super::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const RECOVERY_DIR: &str = "recovery";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryEntry {
    pub scene_id: String,
    pub text: String,
    pub word_count: usize,
}

pub fn write_recovery(root: &Path, scene_id: &str, text: &str) -> Result<()> {
    let dir = root.join(RECOVERY_DIR);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{scene_id}.md")), text)?;
    Ok(())
}

pub fn clear_recovery(root: &Path, scene_id: &str) {
    let _ = std::fs::remove_file(root.join(RECOVERY_DIR).join(format!("{scene_id}.md")));
}

pub fn clear_all_recoveries(root: &Path) {
    let _ = std::fs::remove_dir_all(root.join(RECOVERY_DIR));
}

pub fn list_recoveries(root: &Path) -> Result<Vec<RecoveryEntry>> {
    let dir = root.join(RECOVERY_DIR);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Some(scene_id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let text = std::fs::read_to_string(&path)?;
        let word_count = text.split_whitespace().count();
        out.push(RecoveryEntry {
            scene_id: scene_id.to_string(),
            text,
            word_count,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_write_list_clear() {
        let dir = std::env::temp_dir().join(format!("aw-rec-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(list_recoveries(&dir).unwrap().is_empty());
        write_recovery(&dir, "sc-1", "Ungespeicherter Text hier").unwrap();
        let list = list_recoveries(&dir).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].scene_id, "sc-1");
        assert_eq!(list[0].word_count, 3);
        clear_recovery(&dir, "sc-1");
        assert!(list_recoveries(&dir).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }
}
