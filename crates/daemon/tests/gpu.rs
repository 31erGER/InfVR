//! Telemetrie und VRAM-Schätzung über den Dienst (RES-003, RES-004).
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

use infvr_core::preset::ServerPreset;
use infvr_daemon::client::Client;
use infvr_daemon::paths::Paths;
use serde_json::{Value, json};
use uuid::Uuid;

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");

fn mock_engine() -> PathBuf {
    Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden")
}

struct Env {
    root: PathBuf,
    paths: Paths,
    pid: Option<u32>,
}

impl Env {
    fn new(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("infvr-gpu-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Env {
            paths: Paths {
                runtime_dir: root.join("run"),
                state_dir: root.join("state"),
            },
            root,
            pid: None,
        }
    }

    async fn client(&mut self) -> Client {
        let args: Vec<String> = [
            "--idle-timeout-ms",
            "2000",
            "--telemetry",
            "simulated",
            "--config-dir",
            &self.root.join("config").display().to_string(),
            "--cache-dir",
            &self.root.join("cache").display().to_string(),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let c = Client::connect_or_spawn_with(&self.paths, Path::new(DAEMON), &args)
            .await
            .unwrap();
        self.pid = Some(c.welcome.daemon_pid);
        c
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        if let Some(pid) = self.pid {
            let _ = Command::new("kill").arg(pid.to_string()).status();
            let deadline = Instant::now() + Duration::from_secs(10);
            while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

async fn read(c: &mut Client) -> Value {
    c.call("telemetry.read", Value::Null).await.unwrap()
}

/// RES-003/AK7: Ohne Anfrage der Oberfläche wird nichts abgefragt – nach Sekunden ohne
/// Anfrage ist die erste Antwort auch die erste Abfrage. RES-003/AK3: höchstens einmal pro
/// Sekunde, schnellere Anfragen erhalten den letzten Stand. RES-003/AK6: simulierte Quelle.
#[tokio::test]
async fn res_003_ak3_ak6_ak7_abfrage_nur_auf_anfrage() {
    let mut env = Env::new("tele");
    let mut c = env.client().await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let first = read(&mut c).await;
    assert_eq!(first["samples"], 1, "{first}");
    assert_eq!(first["gpus"][0]["vendor"], "simulated");
    assert!(first["gpus"][0]["vram_total_bytes"].as_u64().unwrap() > 0);
    let again = read(&mut c).await;
    assert_eq!(again["samples"], 1, "gedrosselt");
    assert_eq!(again, first);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(read(&mut c).await["samples"], 2);
}

/// RES-004/AK5: Kann die Engine nicht schätzen, heißt die Antwort „keine Schätzung
/// möglich“ mit Begründung; der Start bleibt davon unberührt (AK6).
#[tokio::test]
async fn res_004_ak5_ak6_keine_schaetzung_ohne_berechnung() {
    let mut env = Env::new("vram");
    let mut c = env.client().await;
    let reg: Value = c
        .call(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Mock" }),
        )
        .await
        .unwrap();
    let engine: Uuid = serde_json::from_value(reg["installation"]["id"].clone()).unwrap();
    let mut p = ServerPreset::new(Uuid::new_v4(), "VRAM", engine);
    p.settings.model_ref = Some("org/model".into());
    let r: Value = c
        .call("vram.estimate", json!({ "preset": p }))
        .await
        .unwrap();
    assert!(r["estimate"].is_null(), "{r}");
    assert!(
        r["reason"].as_str().unwrap().contains("keine Berechnung"),
        "{r}"
    );
}
