//! Schreibstatistik: tägliche Wortzahlen im Projekt (`stats.json`).

use super::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const STATS_FILE: &str = "stats.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatEntry {
    /// Tage seit 1970-01-01 (UTC, ohne chrono berechnet).
    pub day: u64,
    pub words: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub entries: Vec<StatEntry>,
    pub daily_goal: Option<u64>,
}

pub fn load_stats(root: &Path) -> Result<Stats> {
    let path = root.join(STATS_FILE);
    if !path.is_file() {
        return Ok(Stats::default());
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

pub fn save_stats(root: &Path, stats: &Stats) -> Result<()> {
    std::fs::write(root.join(STATS_FILE), serde_json::to_string_pretty(stats)?)?;
    Ok(())
}

pub fn today_day() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0)
}

/// Erfasst die aktuelle Gesamtwortzahl für heute.
pub fn record_word_count(root: &Path, total_words: u64) -> Result<Stats> {
    record_word_count_with_goal(root, total_words, None)
}

/// Erfasst die aktuelle Gesamtwortzahl für heute und aktualisiert optional das Tagesziel.
pub fn record_word_count_with_goal(
    root: &Path,
    total_words: u64,
    daily_goal: Option<u64>,
) -> Result<Stats> {
    let mut stats = load_stats(root)?;
    if let Some(goal) = daily_goal {
        stats.daily_goal = Some(goal);
    }
    let day = today_day();
    match stats.entries.iter_mut().find(|e| e.day == day) {
        Some(e) => e.words = total_words,
        None => stats.entries.push(StatEntry {
            day,
            words: total_words,
        }),
    }
    stats.entries.sort_by_key(|e| e.day);
    save_stats(root, &stats)?;
    Ok(stats)
}

/// Tagesziel-Erreichung der letzten 7 Einträge.
pub fn goal_progress(stats: &Stats) -> Vec<(u64, u64, Option<u64>)> {
    stats
        .entries
        .iter()
        .rev()
        .take(7)
        .map(|e| (e.day, e.words, stats.daily_goal))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_and_progress() {
        let dir = std::env::temp_dir().join(format!("aw-stats-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut stats = record_word_count(&dir, 250).unwrap();
        stats.daily_goal = Some(500);
        assert_eq!(stats.entries.len(), 1);
        assert_eq!(stats.entries[0].words, 250);
        let progress = goal_progress(&stats);
        assert_eq!(progress.len(), 1);
        assert_eq!(progress[0].2, Some(500));
        std::fs::remove_dir_all(&dir).ok();
    }
}
