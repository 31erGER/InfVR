//! Lokal vorhandene Modelle im Hugging-Face-Cache (MDL-001).
#![cfg(unix)]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use infvr_adapters::models::{hf_hub_cache_dir, scan_hf_cache};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-models-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Legt ein Modell im Aufbau von huggingface_hub an: Blobs, Snapshot mit Verweisen, refs.
fn add_model(hub: &Path, repo: &str, files: &[(&str, usize)]) {
    let dir = hub.join(format!("models--{}", repo.replace('/', "--")));
    std::fs::create_dir_all(dir.join("blobs")).unwrap();
    std::fs::create_dir_all(dir.join("refs")).unwrap();
    let snap = dir.join("snapshots").join("abc123");
    std::fs::create_dir_all(&snap).unwrap();
    std::fs::write(dir.join("refs").join("main"), "abc123").unwrap();
    for (i, (name, size)) in files.iter().enumerate() {
        let blob = dir.join("blobs").join(format!("blob{i}"));
        std::fs::write(&blob, vec![0u8; *size]).unwrap();
        std::os::unix::fs::symlink(&blob, snap.join(name)).unwrap();
    }
}

/// MDL-001/AK1, AK3: Alle Modelle des Caches mit Bezeichner und belegtem Speicherplatz,
/// allein aus dem Dateisystem (keine Netzverbindung).
#[test]
fn mdl_001_ak1_ak3_modelle_mit_groesse() {
    let hub = temp("scan");
    add_model(
        &hub,
        "Qwen/Qwen3-8B",
        &[("config.json", 100), ("model.safetensors", 5_000)],
    );
    add_model(&hub, "org/name--mit-strichen", &[("config.json", 10)]);
    std::fs::create_dir_all(hub.join("datasets--x--y/snapshots")).unwrap();
    std::fs::write(hub.join("version.txt"), "1").unwrap();
    let models = scan_hf_cache(&hub);
    let found: Vec<(String, u64)> = models
        .iter()
        .map(|m| (m.id.clone(), m.size_bytes))
        .collect();
    assert_eq!(
        found,
        vec![
            ("Qwen/Qwen3-8B".to_string(), 5_100),
            ("org/name--mit-strichen".to_string(), 10)
        ]
    );
    assert!(
        models[0].location.ends_with("snapshots/abc123"),
        "{}",
        models[0].location
    );
    assert!(scan_hf_cache(&hub.join("gibt-es-nicht")).is_empty());
}

/// MDL-001/AK4: Der Cache folgt HF_HOME, ersatzweise dem Standardpfad (Reihenfolge wie
/// huggingface_hub 2.6.0).
#[test]
fn mdl_001_ak4_ort_des_caches() {
    let env = |pairs: &[(&str, &str)]| {
        let map: BTreeMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        hf_hub_cache_dir(&|k| map.get(k).cloned())
    };
    assert_eq!(
        env(&[("HOME", "/h")]),
        Some(PathBuf::from("/h/.cache/huggingface/hub"))
    );
    assert_eq!(
        env(&[("HOME", "/h"), ("XDG_CACHE_HOME", "/x")]),
        Some(PathBuf::from("/x/huggingface/hub"))
    );
    assert_eq!(
        env(&[("HOME", "/h"), ("HF_HOME", "/hf")]),
        Some(PathBuf::from("/hf/hub"))
    );
    assert_eq!(
        env(&[("HF_HOME", "/hf"), ("HUGGINGFACE_HUB_CACHE", "/old")]),
        Some(PathBuf::from("/old"))
    );
    assert_eq!(
        env(&[
            ("HF_HOME", "/hf"),
            ("HUGGINGFACE_HUB_CACHE", "/old"),
            ("HF_HUB_CACHE", "/new")
        ]),
        Some(PathBuf::from("/new"))
    );
    assert_eq!(env(&[]), None);
}

/// MDL-001/AK5: Je Eintrag steht, für welche Engine er verwendbar ist.
#[test]
fn mdl_001_ak5_verwendbar_fuer_engines() {
    let hub = temp("engines");
    add_model(&hub, "a/b", &[("config.json", 1)]);
    let dir = hub.display().to_string();
    let models = infvr_adapters::models::list_models(&infvr_adapters::engines::all(), &|k| {
        (k == "HF_HUB_CACHE").then(|| dir.clone())
    });
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].engines, vec!["vllm", "mock"]);
}
