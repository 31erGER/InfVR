//! Echter Bezug von vLLM nach der mitgelieferten Vorlage (ENG-014/AK4, AK5, AK6), nur in
//! der Container-Umgebung Stufe 2 mit uv und Netzzugang: `pwsh tools/test-vllm.ps1 bezug`.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_daemon::client::Client;
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{Event, JobState};
use serde_json::{Value, json};

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");

/// ENG-014/AK4, AK5, AK6: Die Vorlage bezieht vLLM (Variante CPU) in ein eigenes
/// Verzeichnis; danach ist die Installation geprüft, registriert, ihr Schema ermittelbar,
/// und sie lässt sich vollständig entfernen.
#[tokio::test]
#[ignore = "lädt vLLM aus dem Netz; nur über tools/test-vllm.ps1 bezug"]
async fn eng_014_echter_bezug_von_vllm() {
    let root = std::env::temp_dir().join(format!("infvr-real-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths {
        runtime_dir: root.join("run"),
        state_dir: root.join("state"),
    };
    let args: Vec<String> = [
        "--idle-timeout-ms",
        "60000",
        "--config-dir",
        &root.join("config").display().to_string(),
        "--cache-dir",
        &root.join("cache").display().to_string(),
        "--data-dir",
        &root.join("data").display().to_string(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut c = Client::connect_or_spawn_with(&paths, Path::new(DAEMON), &args)
        .await
        .unwrap();
    let daemon = c.welcome.daemon_pid;
    c.attach().await.unwrap();

    let started = Instant::now();
    let _: Value = c
        .call(
            "engines.install",
            json!({ "kind": "vllm", "variant": "cpu" }),
        )
        .await
        .unwrap();
    let mut output = String::new();
    let state = loop {
        assert!(
            started.elapsed() < Duration::from_secs(30 * 60),
            "Bezug endet nicht"
        );
        match c.next_event(Duration::from_secs(5)).await {
            Some(Event::JobOutput { text }) => output.push_str(&text),
            Some(Event::Job { job: Some(job) }) if !job.running() => break job.state,
            _ => {}
        }
    };
    let tail: String = output
        .lines()
        .rev()
        .take(40)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");
    let JobState::Succeeded { installation_id } = state else {
        panic!("Bezug gescheitert: {state:?}\n{tail}");
    };
    println!("PAKET Bezug in {:.0} s", started.elapsed().as_secs_f64());

    let list: Value = c.call("engines.list", Value::Null).await.unwrap();
    let inst = &list[0];
    assert_eq!(inst["id"], installation_id.as_str());
    assert_eq!(inst["origin"]["variant"], "cpu");
    assert_eq!(inst["default_env"]["VLLM_TARGET_DEVICE"], "cpu");
    let dir = PathBuf::from(inst["origin"]["dir"].as_str().unwrap());
    assert!(dir.starts_with(root.join("data/engines")));
    assert!(
        dir.join("python").is_dir(),
        "Python von uv liegt im Verzeichnis"
    );
    println!(
        "PAKET vLLM {} bezogen nach {}",
        inst["detected_version"].as_str().unwrap(),
        dir.display()
    );

    let schema: Value = c
        .call(
            "engines.schema",
            json!({ "id": installation_id, "refresh": false }),
        )
        .await
        .unwrap();
    let params: usize = schema["schema"]["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["params"].as_array().map_or(0, Vec::len))
        .sum();
    assert!(params > 200, "nur {params} Parameter");
    assert!(
        schema["schema"]["sections"][0]["params"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "--max-model-len")
    );

    let removed: Value = c
        .call("engines.remove", json!({ "id": installation_id }))
        .await
        .unwrap();
    assert_eq!(removed, true);
    assert!(!dir.exists(), "vollständig entfernt");

    let _ = Command::new("kill").arg(daemon.to_string()).status();
    std::thread::sleep(Duration::from_millis(500));
    let _ = std::fs::remove_dir_all(&root);
}
