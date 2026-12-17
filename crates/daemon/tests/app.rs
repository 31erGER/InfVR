//! Anwendungslogik des Dienstes über den lokalen Kanal (CMD-003, PROC-006, PROC-007,
//! PROC-011/AK2, FLAG-009/AK4, RES-006, TERM-005, ENG-012/AK3).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_core::preset::ServerPreset;
use infvr_core::settings::ParamPath;
use infvr_core::state::StateKind;
use infvr_daemon::client::{Client, ClientError};
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{ErrorKind, Snapshot};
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

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

struct Env {
    root: PathBuf,
    paths: Paths,
    pid: Option<u32>,
}

impl Env {
    fn new(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("infvr-app-{}-{name}", std::process::id()));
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
            "500",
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
            let deadline = Instant::now() + Duration::from_secs(15);
            while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

async fn register(c: &mut Client) -> Uuid {
    let v: Value = c
        .call(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Mock" }),
        )
        .await
        .unwrap();
    serde_json::from_value(v["installation"]["id"].clone()).unwrap()
}

fn preset(engine: Uuid, port: u16, extra: &[&str]) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), "Test", engine);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(port));
    p.settings.raw_extra = extra.iter().map(|s| s.to_string()).collect();
    p
}

async fn wait_kind(c: &mut Client, kind: StateKind) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let snap = c.status().await.unwrap();
        if snap.state.kind() == kind {
            return snap;
        }
        assert!(
            Instant::now() < deadline,
            "{kind:?} nicht erreicht: {:?}",
            snap.state
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// CMD-003/AK2: Start eines Presets ohne weiteren Dialog.
/// PROC-011/AK2: Zustand, Preset mit allen Parametern, Befehlsvorschau und Adresse
/// entsprechen dem laufenden Server.
#[tokio::test]
async fn cmd_003_ak2_proc_011_ak2_start_aus_preset() {
    let mut env = Env::new("start");
    let mut c = env.client().await;
    let engine = register(&mut c).await;
    let port = free_port();
    let p = preset(engine, port, &[]);
    let preview: Value = c
        .call("command.preview", json!({ "preset": p }))
        .await
        .unwrap();
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let snap = wait_kind(&mut c, StateKind::Ready).await;
    let run = snap.run.unwrap();
    assert_eq!(run.command_line, preview["line"].as_str().unwrap());
    assert_eq!(run.settings.as_ref(), Some(&p.settings));
    assert_eq!(run.preset_id, Some(p.id.to_string()));
    assert_eq!(run.endpoint_url, format!("http://127.0.0.1:{port}"));
    c.stop().await.unwrap();
}

/// ENG-016/AK3: Das Produkt liegt nicht im Anfragepfad – die Adresse ist der Port der
/// Engine, dort antwortet deren Prozess, und nach dessen Ende antwortet dort niemand mehr.
#[tokio::test]
async fn eng_016_ak3_nicht_im_anfragepfad() {
    use std::io::{Read, Write};
    let mut env = Env::new("direkt");
    let mut c = env.client().await;
    let engine = register(&mut c).await;
    let port = free_port();
    let _: Value = c
        .call(
            "server.start",
            json!({ "preset": preset(engine, port, &[]) }),
        )
        .await
        .unwrap();
    let snap = wait_kind(&mut c, StateKind::Ready).await;
    assert_eq!(
        snap.run.unwrap().endpoint_url,
        format!("http://127.0.0.1:{port}")
    );
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(
        b"GET /health HTTP/1.0

",
    )
    .unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1."), "{answer}");
    c.stop().await.unwrap();
    wait_kind(&mut c, StateKind::Idle).await;
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "nach dem Ende der Engine hält niemand ihren Port"
    );
}

/// FLAG-009/AK4: Ein Preset mit Abweichungen vom Schema startet nicht.
#[tokio::test]
async fn flag_009_ak4_kein_start_mit_abweichungen() {
    let mut env = Env::new("deviation");
    let mut c = env.client().await;
    let engine = register(&mut c).await;
    let mut p = preset(engine, free_port(), &[]);
    p.settings.set(ParamPath::top("--gibt-es-nicht"), json!(1));
    let deviations: Value = c
        .call("presets.check", json!({ "preset": p }))
        .await
        .unwrap();
    assert_eq!(deviations.as_array().unwrap().len(), 1);
    let err = c
        .call::<Value>("server.start", json!({ "preset": p }))
        .await
        .unwrap_err();
    assert!(
        matches!(err, ClientError::Remote(ref e) if e.kind == ErrorKind::NotAllowed),
        "{err}"
    );
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);
}

/// PROC-007/AK2: Ist der Port belegt, wird nicht gestartet und der belegende Prozess genannt.
/// PROC-007/AK3: Ein nicht existierender Pfad ergibt eine Warnung.
#[tokio::test]
async fn proc_007_ak2_ak3_pruefung_vor_dem_start() {
    let mut env = Env::new("precheck");
    let mut c = env.client().await;
    let engine = register(&mut c).await;
    let blocker = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = blocker.local_addr().unwrap().port();
    let err = c
        .call::<Value>(
            "server.start",
            json!({ "preset": preset(engine, port, &[]) }),
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(
        err.contains(&format!("Port {port}")) && err.contains("PID"),
        "{err}"
    );
    drop(blocker);

    let mut p = preset(engine, free_port(), &[]);
    p.settings.model_ref = Some("/gibt/es/nicht/modell".into());
    let started: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    assert!(
        started["warnings"][0]
            .as_str()
            .unwrap()
            .contains("/gibt/es/nicht/modell")
    );
    wait_kind(&mut c, StateKind::Ready).await;
    c.stop().await.unwrap();
}

/// PROC-006/AK2: „Neu starten" beendet und startet mit den aktuellen Parametern.
#[tokio::test]
async fn proc_006_ak2_neustart() {
    let mut env = Env::new("restart");
    let mut c = env.client().await;
    let engine = register(&mut c).await;
    let p = preset(engine, free_port(), &[]);
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let first = wait_kind(&mut c, StateKind::Ready).await.state.pid();
    let port2 = free_port();
    let p2 = preset(engine, port2, &[]);
    let _: Value = c
        .call("server.restart", json!({ "preset": p2 }))
        .await
        .unwrap();
    let snap = wait_kind(&mut c, StateKind::Ready).await;
    assert_ne!(snap.state.pid(), first, "neuer Prozess");
    assert_eq!(
        snap.run.unwrap().endpoint_url,
        format!("http://127.0.0.1:{port2}")
    );
    c.stop().await.unwrap();
}

/// RES-006/AK3: Eine geänderte Zeilenzahl gilt sofort; kleiner verwirft die ältesten.
/// RES-006/AK6: Die Einstellung gilt auch für einen neu gestarteten Dienst.
/// RES-006/AK4: Werte außerhalb des Bereichs werden mit Bereich abgelehnt.
#[tokio::test]
async fn res_006_ak3_ak4_ak6_einstellungen_wirken() {
    let mut env = Env::new("settings");
    let mut c = env.client().await;
    let engine = register(&mut c).await;
    let p = preset(engine, free_port(), &["--simulate-log-flood", "500"]);
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    wait_kind(&mut c, StateKind::Ready).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(c.status().await.unwrap().lines.len() > 300);

    let err = c
        .call::<Value>("settings.set", json!({ "key": "ring_lines", "value": 5 }))
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("100") && err.contains("1000000"), "{err}");
    let set: Value = c
        .call("settings.set", json!({ "key": "ring_lines", "value": 200 }))
        .await
        .unwrap();
    assert!(set["describe_ring"].as_str().unwrap().contains("MB"));
    let snap = c.status().await.unwrap();
    assert_eq!(snap.ring_capacity, 200);
    assert!(snap.lines.len() <= 200);
    c.stop().await.unwrap();

    // neuer Dienst liest die gespeicherte Einstellung
    let old = env.pid.unwrap();
    let _ = Command::new("kill").arg(old.to_string()).status();
    drop(c);
    let deadline = Instant::now() + Duration::from_secs(10);
    while Path::new(&format!("/proc/{old}")).exists() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut c = env.client().await;
    assert_ne!(c.welcome.daemon_pid, old);
    assert_eq!(c.status().await.unwrap().ring_capacity, 200);
    let reset: Value = c
        .call("settings.reset", json!({ "key": "ring_lines" }))
        .await
        .unwrap();
    assert_eq!(reset["settings"]["ring_lines"], 5000);
}

/// UI-001/AK4: Das Erscheinungsbild liegt beim Dienst: Jeder Client desselben Dienstes
/// (Desktop-App, Browser) liest dieselbe Wahl, und sie überdauert einen Neustart des
/// Dienstes. UI-001/AK1: Vorgabe System; unbekannte Werte werden abgelehnt.
#[tokio::test]
async fn ui_001_ak1_ak4_erscheinungsbild_beim_dienst() {
    let mut env = Env::new("appearance");
    let mut c = env.client().await;
    let got: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(got["settings"]["appearance"], "system");
    let err = c
        .call::<Value>(
            "settings.set",
            json!({ "key": "appearance", "value": "sepia" }),
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("system, light oder dark"), "{err}");
    let set: Value = c
        .call(
            "settings.set",
            json!({ "key": "appearance", "value": "light" }),
        )
        .await
        .unwrap();
    assert_eq!(set["settings"]["appearance"], "light");
    // ein zweiter Client desselben Dienstes sieht dieselbe Wahl
    let mut other = env.client().await;
    let got: Value = other.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(got["settings"]["appearance"], "light");
    drop(other);

    // neuer Dienst liest die gespeicherte Wahl
    let old = env.pid.unwrap();
    let _ = Command::new("kill").arg(old.to_string()).status();
    drop(c);
    let deadline = Instant::now() + Duration::from_secs(10);
    while Path::new(&format!("/proc/{old}")).exists() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut c = env.client().await;
    assert_ne!(c.welcome.daemon_pid, old);
    let got: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(got["settings"]["appearance"], "light");
}

/// UI-011/AK3: Die Wahl der Oberfläche liegt beim Dienst: Jeder Client liest dieselbe, und ein
/// unbekannter Wert wird abgelehnt. UI-011/AK1: Vorgabe Neu.
#[tokio::test]
async fn ui_011_ak1_ak3_oberflaeche_beim_dienst() {
    let mut env = Env::new("interface");
    let mut c = env.client().await;
    let got: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(got["settings"]["interface"], "new");
    let err = c
        .call::<Value>(
            "settings.set",
            json!({ "key": "interface", "value": "alt" }),
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("new oder classic"), "{err}");
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "interface", "value": "classic" }),
        )
        .await
        .unwrap();
    let mut other = env.client().await;
    let got: Value = other.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(got["settings"]["interface"], "classic");
}

/// TERM-005/AK1, AK2: Die vollständige Ausgabe liegt als Datei vor, auch wenn der Verlauf
/// im Speicher Zeilen verworfen hat; ältere Protokolle werden entfernt.
#[tokio::test]
async fn term_005_ak1_ak2_sitzungsprotokolle() {
    let mut env = Env::new("logs");
    let mut c = env.client().await;
    let engine = register(&mut c).await;
    for (key, value) in [
        ("session_logs", json!(true)),
        ("log_sessions_kept", json!(2)),
        ("ring_lines", json!(100)),
    ] {
        let _: Value = c
            .call("settings.set", json!({ "key": key, "value": value }))
            .await
            .unwrap();
    }
    for _ in 0..3 {
        let p = preset(engine, free_port(), &["--simulate-log-flood", "1000"]);
        let _: Value = c
            .call("server.start", json!({ "preset": p }))
            .await
            .unwrap();
        wait_kind(&mut c, StateKind::Ready).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        c.stop().await.unwrap();
    }
    let snap = c.status().await.unwrap();
    assert!(snap.dropped > 0, "Verlauf im Speicher hat Zeilen verworfen");
    let log = snap.run.unwrap().session_log.unwrap();
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(
        text.contains("Zeile 0 ") && text.contains("Zeile 999 "),
        "vollständige Ausgabe"
    );
    let count = std::fs::read_dir(Path::new(&log).parent().unwrap())
        .unwrap()
        .count();
    assert_eq!(count, 2, "nur die letzten zwei Sitzungen bleiben");
}

/// ENG-007/AK3 über den Kanal und ENG-015/AK1: Registrieren liefert die Voraussetzungen,
/// das Schema kommt gruppiert.
#[tokio::test]
async fn schema_und_gruppen_ueber_den_kanal() {
    let mut env = Env::new("schema");
    let mut c = env.client().await;
    let engine = register(&mut c).await;
    let first: Value = c
        .call("engines.schema", json!({ "id": engine }))
        .await
        .unwrap();
    assert_eq!(first["from_cache"], false);
    assert!(
        first["grouping"]["groups"][0]["params"]
            .as_array()
            .unwrap()
            .len()
            >= 8
    );
    let second: Value = c
        .call("engines.schema", json!({ "id": engine }))
        .await
        .unwrap();
    assert_eq!(second["from_cache"], true);
    let forced: Value = c
        .call("engines.schema", json!({ "id": engine, "refresh": true }))
        .await
        .unwrap();
    assert_eq!(forced["from_cache"], false);
}
