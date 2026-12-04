//! Optionale Git-Integration für das geöffnete Projektverzeichnis.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitStatusInfo {
    pub git_available: bool,
    pub is_repo: bool,
    pub branch: String,
    pub changed_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitCommitEntry {
    pub hash: String,
    pub date: String,
    pub message: String,
}

fn run_git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("Git konnte nicht ausgeführt werden: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub fn status(root: &Path) -> GitStatusInfo {
    let git_available = Command::new("git").arg("--version").output().is_ok();
    if !git_available {
        return GitStatusInfo {
            git_available: false,
            is_repo: false,
            branch: String::new(),
            changed_files: Vec::new(),
        };
    }
    let is_repo = run_git(root, &["rev-parse", "--is-inside-work-tree"])
        .map(|s| s == "true")
        .unwrap_or(false);
    if !is_repo {
        return GitStatusInfo {
            git_available: true,
            is_repo: false,
            branch: String::new(),
            changed_files: Vec::new(),
        };
    }
    let branch = run_git(root, &["branch", "--show-current"]).unwrap_or_else(|_| "main".into());
    let changed_files = run_git(root, &["status", "--porcelain"])
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect();
    GitStatusInfo {
        git_available: true,
        is_repo: true,
        branch,
        changed_files,
    }
}

pub fn init(root: &Path) -> Result<String, String> {
    let out = run_git(root, &["init"])?;
    let gi = root.join(".gitignore");
    if !gi.exists() {
        let _ = std::fs::write(&gi, "recovery/\n*.tmp\n");
    }
    Ok(out)
}

pub fn commit(root: &Path, message: &str) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        return Err("Commit-Nachricht darf nicht leer sein".into());
    }
    run_git(root, &["add", "-A"])?;
    run_git(root, &["commit", "-m", msg])
}

pub fn log(root: &Path, limit: usize) -> Result<Vec<GitCommitEntry>, String> {
    let n = format!("-n{}", limit.clamp(1, 50));
    let out = run_git(root, &["log", &n, "--pretty=format:%h|%ad|%s", "--date=short"])?;
    Ok(out
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '|');
            Some(GitCommitEntry {
                hash: parts.next()?.to_string(),
                date: parts.next()?.to_string(),
                message: parts.next()?.to_string(),
            })
        })
        .collect())
}

pub fn push(root: &Path) -> Result<String, String> {
    run_git(root, &["push"])
}

pub fn pull(root: &Path) -> Result<String, String> {
    run_git(root, &["pull"])
}
