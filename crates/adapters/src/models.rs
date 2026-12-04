//! Lokal vorhandene Modelle (MDL-001), allein aus dem Dateisystem, ohne Netzverbindung.
//!
//! Aufbau des Hugging-Face-Caches geprüft an huggingface_hub 2.6.0 (`constants.py`,
//! `utils/_cache_manager.py`): Ordner `models--<org>--<name>` mit `blobs/`, `refs/` und
//! `snapshots/<revision>/`; belegt ist die Summe der Blobs.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Ein Modell im lokalen Cache.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedModel {
    /// Bezeichner, z. B. `Qwen/Qwen3-8B`
    pub id: String,
    pub size_bytes: u64,
    /// Ordner des aktuellen Snapshots
    pub location: String,
    /// Herkunft, z. B. `huggingface`
    pub source: String,
    /// Kennungen der Engines, die das Modell verwenden können (MDL-001/AK5)
    pub engines: Vec<String>,
}

/// Cache-Verzeichnis wie bei huggingface_hub: `HF_HUB_CACHE`, `HUGGINGFACE_HUB_CACHE`,
/// `$HF_HOME/hub`, `$XDG_CACHE_HOME/huggingface/hub`, `~/.cache/huggingface/hub`.
pub fn hf_hub_cache_dir(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let var = |k: &str| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("HF_HUB_CACHE")
        .or_else(|| var("HUGGINGFACE_HUB_CACHE"))
        .or_else(|| var("HF_HOME").map(|h| h.join("hub")))
        .or_else(|| var("XDG_CACHE_HOME").map(|c| c.join("huggingface").join("hub")))
        .or_else(|| var("HOME").map(|h| h.join(".cache").join("huggingface").join("hub")))
}

fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| {
            let p = e.path();
            match std::fs::symlink_metadata(&p) {
                Ok(m) if m.is_dir() => dir_size(&p),
                Ok(m) if m.is_file() => m.len(),
                _ => 0,
            }
        })
        .sum()
}

/// Aktueller Snapshot: der in `refs/main` genannte, sonst der zuletzt geänderte.
fn current_snapshot(repo: &Path) -> Option<PathBuf> {
    let snapshots = repo.join("snapshots");
    if let Ok(rev) = std::fs::read_to_string(repo.join("refs").join("main")) {
        let p = snapshots.join(rev.trim());
        if p.is_dir() {
            return Some(p);
        }
    }
    std::fs::read_dir(&snapshots)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

/// Alle Modelle im Cache, nach Bezeichner sortiert.
pub fn scan_hf_cache(hub: &Path) -> Vec<CachedModel> {
    let Ok(entries) = std::fs::read_dir(hub) else {
        return Vec::new();
    };
    let mut models: Vec<CachedModel> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let repo_id = name.strip_prefix("models--")?;
            let path = e.path();
            if !path.is_dir() {
                return None;
            }
            let snapshot = current_snapshot(&path)?;
            Some(CachedModel {
                id: repo_id.replacen("--", "/", 1),
                size_bytes: dir_size(&path.join("blobs")),
                location: snapshot.display().to_string(),
                source: "huggingface".into(),
                engines: Vec::new(),
            })
        })
        .collect();
    models.sort_by(|a, b| a.id.cmp(&b.id));
    models
}

/// Modelle aller bekannten Orte mit den Engines, die sie verwenden können (MDL-001/AK5).
pub fn list_models(
    adapters: &[Box<dyn crate::engines::EngineAdapter>],
    env: &dyn Fn(&str) -> Option<String>,
) -> Vec<CachedModel> {
    let hf_engines: Vec<String> = adapters
        .iter()
        .filter(|a| a.uses_hf_cache())
        .map(|a| a.profile().kind)
        .collect();
    hf_hub_cache_dir(env)
        .map(|dir| scan_hf_cache(&dir))
        .unwrap_or_default()
        .into_iter()
        .map(|mut m| {
            m.engines = hf_engines.clone();
            m
        })
        .collect()
}
