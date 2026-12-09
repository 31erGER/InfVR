//! Geheime Werte über den lokalen Kanal (FLAG-011, MDL-002, TERM-005/AK3, CMD-005/AK4,
//! ENG-009/AK3).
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
use infvr_core::secrets::secret_value;
use infvr_core::settings::ParamPath;
use infvr_core::state::StateKind;
use infvr_daemon::client::{Client, ClientError};
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::ErrorKind;
use serde_json::{Value, json};
use uuid::Uuid;

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");
const TOKEN: &str = "hf_echt_7f3a9";
const KEY: &str = "sk-geheim-41c2";

fn mock_engine() -> PathBuf {
    Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .unwrap()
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
        let root = std::env::temp_dir().join(format!("infvr-sec-{}-{name}", std::process::id()));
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

    async fn client(&mut self, store: &str) -> Client {
        self.client_with(store, &[]).await
    }

    /// Wie [`Env::client`], mit zusätzlichen Schaltern des Dienstes.
    async fn client_with(&mut self, store: &str, extra: &[&str]) -> Client {
        let args: Vec<String> = [
            "--idle-timeout-ms",
            "500",
            "--secret-store",
            store,
            "--config-dir",
            &self.root.join("config").display().to_string(),
            "--cache-dir",
            &self.root.join("cache").display().to_string(),
        ]
        .iter()
        .chain(extra)
        .map(|s| s.to_string())
        .collect();
        let c = Client::connect_or_spawn_with(&self.paths, Path::new(DAEMON), &args)
            .await
            .unwrap();
        self.pid = Some(c.welcome.daemon_pid);
        c
    }

    /// Alle Dateien, die das Produkt geschrieben hat, als Text.
    fn all_files(&self) -> String {
        fn walk(dir: &Path, out: &mut String) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if let Ok(bytes) = std::fs::read(&p) {
                    out.push_str(&String::from_utf8_lossy(&bytes));
                }
            }
        }
        let mut out = String::new();
        walk(&self.root, &mut out);
        out
    }
}

impl Env {
    /// Beendet den Dienst, wie es ein Neustart des Containers tut.
    fn stop_daemon(&mut self) {
        if let Some(pid) = self.pid.take() {
            let _ = Command::new("kill").arg(pid.to_string()).status();
            let deadline = Instant::now() + Duration::from_secs(15);
            while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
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
            json!({ "program": mock_engine(), "name": "m", "kind": "mock" }),
        )
        .await
        .unwrap();
    serde_json::from_value(v["installation"]["id"].clone()).unwrap()
}

fn preset(engine: Uuid, port: u16) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), "Mit Geheimnis", engine);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(port));
    p.settings.set(ParamPath::top("--host"), json!("127.0.0.1"));
    p.settings
        .set(ParamPath::top("--mock-origins"), json!(["a"]));
    p.settings
        .set(ParamPath::top("--mock-legacy"), secret_value("api_key"));
    p.settings.raw_extra = vec!["--print-env".into(), "HF_TOKEN".into()];
    p
}

async fn wait_ready(c: &mut Client) -> infvr_daemon::protocol::Snapshot {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let snap = c.status().await.unwrap();
        if snap.state.kind() == StateKind::Ready {
            return snap;
        }
        assert!(Instant::now() < deadline, "{:?}", snap.state);
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// FLAG-011/AK1, AK2: Die Vorschau zeigt Platzhalter, echte Werte nur auf ausdrückliche
/// Anforderung. MDL-002/AK2: Beim Start enthält die Umgebung das Token.
/// FLAG-011/AK3, TERM-005/AK3, MDL-002/AK1, AK3, CMD-005/AK4, ENG-009/AK3: Weder
/// Ausgabe, Anzeige, Sitzungsprotokoll noch eine Datei des Produkts enthält einen
/// geheimen Wert im Klartext.
#[tokio::test]
async fn flag_011_mdl_002_geheime_werte_von_ende_zu_ende() {
    let mut env = Env::new("e2e");
    let mut c = env.client("memory").await;
    let engine = register(&mut c).await;
    for (name, value) in [("hf_token", TOKEN), ("api_key", KEY)] {
        let _: Value = c
            .call("secrets.set", json!({ "name": name, "value": value }))
            .await
            .unwrap();
    }
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "session_logs", "value": true }),
        )
        .await
        .unwrap();
    let listed: Value = c.call("secrets.list", Value::Null).await.unwrap();
    assert_eq!(
        listed["secrets"],
        json!([
            {"name": "api_key", "stored": true, "external": false},
            {"name": "hf_token", "stored": true, "external": false}
        ])
    );

    let p = preset(engine, free_port());
    let _: Value = c
        .call("presets.save", json!({ "preset": p }))
        .await
        .unwrap();

    let masked: Value = c
        .call("command.preview", json!({ "preset": p }))
        .await
        .unwrap();
    let line = masked["line"].as_str().unwrap();
    assert!(
        line.contains("‹geheim:api_key›") && line.contains("HF_TOKEN='‹geheim:hf_token›'"),
        "{line}"
    );
    assert!(!line.contains(KEY) && !line.contains(TOKEN));
    let revealed: Value = c
        .call("command.preview", json!({ "preset": p, "reveal": true }))
        .await
        .unwrap();
    let line = revealed["line"].as_str().unwrap();
    assert!(line.contains(KEY) && line.contains(TOKEN), "{line}");

    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let snap = wait_ready(&mut c).await;
    let pid = snap.state.pid().unwrap();
    let environ = std::fs::read(format!("/proc/{pid}/environ")).unwrap();
    assert!(String::from_utf8_lossy(&environ).contains(&format!("HF_TOKEN={TOKEN}")));
    assert!(
        snap.lines
            .iter()
            .any(|l| l.contains("ENV HF_TOKEN=‹geheim›")),
        "{:?}",
        snap.lines
    );
    let run = snap.run.unwrap();
    assert!(!run.command_line.contains(KEY) && run.command_line.contains("‹geheim:api_key›"));
    c.stop().await.unwrap();

    let files = env.all_files();
    assert!(
        files.contains("ENV HF_TOKEN=‹geheim›"),
        "Sitzungsprotokoll wurde geschrieben"
    );
    assert!(
        !files.contains(TOKEN) && !files.contains(KEY),
        "Klartext in einer Datei"
    );
}

/// MDL-002/AK4: Ohne Schlüsselbund wird nichts ersatzweise im Klartext gespeichert, und
/// der Benutzer erfährt es.
#[tokio::test]
async fn mdl_002_ak4_ohne_schluesselbund() {
    let mut env = Env::new("nostore");
    let mut c = env.client("unavailable").await;
    let err = c
        .call::<Value>("secrets.set", json!({ "name": "hf_token", "value": TOKEN }))
        .await
        .unwrap_err();
    assert!(
        matches!(err, ClientError::Remote(ref e) if e.kind == ErrorKind::NotAllowed && e.message.contains("nicht gespeichert")),
        "{err}"
    );
    assert!(!env.all_files().contains(TOKEN));
    let listed: Value = c.call("secrets.list", Value::Null).await.unwrap();
    assert_eq!(listed["store"], "kein Schlüsselbund");
}

/// Fehlt ein geheimer Wert, startet der Server nicht (kein Start mit leerem Wert).
#[tokio::test]
async fn fehlender_geheimer_wert_verhindert_den_start() {
    let mut env = Env::new("missing");
    let mut c = env.client("memory").await;
    let engine = register(&mut c).await;
    let err = c
        .call::<Value>(
            "server.start",
            json!({ "preset": preset(engine, free_port()) }),
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("api_key"), "{err}");
}

/// CMD-006/AK1, AK3: Das exportierte Skript startet ohne InfVR dieselbe Engine mit
/// denselben Argumenten und Umgebungsvariablen; geheime Werte stehen nicht darin und
/// kommen aus der Umgebung.
#[tokio::test]
async fn cmd_006_ak1_ak3_exportiertes_skript_laeuft() {
    let mut env = Env::new("export");
    let mut c = env.client("memory").await;
    let engine = register(&mut c).await;
    for (name, value) in [("hf_token", TOKEN), ("api_key", KEY)] {
        let _: Value = c
            .call("secrets.set", json!({ "name": name, "value": value }))
            .await
            .unwrap();
    }
    let dump = env.root.join("argv.json");
    let mut p = preset(engine, free_port());
    p.settings.env.insert("PLAIN".into(), "a b $c".into());
    p.settings.raw_extra = vec!["--dump-invocation".into(), dump.display().to_string()];

    let export: Value = c
        .call(
            "presets.export",
            json!({ "preset": p, "kind": "shell_script" }),
        )
        .await
        .unwrap();
    let script = export["files"][0]["content"].as_str().unwrap();
    assert!(!script.contains(TOKEN) && !script.contains(KEY), "{script}");
    let path = env.root.join("start.sh");
    std::fs::write(&path, script).unwrap();

    let without = Command::new("sh").arg(&path).output().unwrap();
    assert!(
        !without.status.success(),
        "ohne geheime Werte bricht das Skript ab"
    );
    assert!(String::from_utf8_lossy(&without.stderr).contains("fehlt – vor dem Start setzen"));

    let mut child = Command::new("sh")
        .arg(&path)
        .env("HF_TOKEN", TOKEN)
        .env("INFVR_API_KEY", KEY)
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !dump.exists() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let _ = child.kill();
    let _ = child.wait();

    let real: Value = c
        .call("command.preview", json!({ "preset": p, "reveal": true }))
        .await
        .unwrap();
    let dumped: Value = serde_json::from_str(&std::fs::read_to_string(&dump).unwrap()).unwrap();
    let argv: Vec<String> = serde_json::from_value(dumped["argv"].clone()).unwrap();
    let expected: Vec<String> = real["segments"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["kind"] != "env")
        .skip(1)
        .map(|s| s["text"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(&argv[1..], &expected[..]);
    assert_eq!(dumped["env"]["PLAIN"], "a b $c");
    assert_eq!(dumped["env"]["HF_TOKEN"], TOKEN);
}

/// DIST-014/AK3: Ein Geheimnis aus einer Umgebungsvariable oder einer eingehängten
/// Geheimnis-Datei erreicht die Umgebung des Engine-Prozesses. DIST-014/AK4: Es steht
/// danach in keiner Datei des Produkts, weder in Presets, Einstellungen noch Protokollen,
/// und nicht im Klartext in der Ausgabe.
#[tokio::test]
async fn dist_014_ak3_ak4_geheimnis_von_aussen_erreicht_die_engine() {
    let mut env = Env::new("aussen");
    // eingehängte Geheimnis-Datei, außerhalb der Verzeichnisse des Produkts
    let mounted =
        std::env::temp_dir().join(format!("infvr-sec-{}-run-secrets", std::process::id()));
    let _ = std::fs::remove_dir_all(&mounted);
    std::fs::create_dir_all(&mounted).unwrap();
    std::fs::write(mounted.join("api_key"), format!("{KEY}\n")).unwrap();
    let mut c = env
        .client_with(
            "environment",
            &[
                "--set-env",
                &format!("HF_TOKEN={TOKEN}"),
                "--set-env",
                &format!("INFVR_SECRETS_DIR={}", mounted.display()),
            ],
        )
        .await;
    let engine = register(&mut c).await;
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "session_logs", "value": true }),
        )
        .await
        .unwrap();

    // Die Oberfläche sieht, was von außen kommt, aber keine Werte.
    let listed: Value = c.call("secrets.list", Value::Null).await.unwrap();
    assert_eq!(listed["persistent"], json!(false));
    assert_eq!(
        listed["secrets"],
        json!([
            {"name": "api_key", "stored": true, "external": true},
            {"name": "hf_token", "stored": true, "external": true}
        ])
    );
    assert!(!listed.to_string().contains(TOKEN) && !listed.to_string().contains(KEY));

    let p = preset(engine, free_port());
    let _: Value = c
        .call("presets.save", json!({ "preset": p }))
        .await
        .unwrap();
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let snap = wait_ready(&mut c).await;
    let pid = snap.state.pid().unwrap();
    let environ = std::fs::read(format!("/proc/{pid}/environ")).unwrap();
    assert!(String::from_utf8_lossy(&environ).contains(&format!("HF_TOKEN={TOKEN}")));
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap();
    assert!(
        String::from_utf8_lossy(&cmdline).contains(KEY),
        "Geheimnis aus der Datei erreicht die Engine nicht"
    );
    assert!(
        snap.lines
            .iter()
            .any(|l| l.contains("ENV HF_TOKEN=‹geheim›")),
        "{:?}",
        snap.lines
    );
    assert!(!snap.lines.iter().any(|l| l.contains(TOKEN)));
    c.stop().await.unwrap();

    let files = env.all_files();
    assert!(
        files.contains("ENV HF_TOKEN=‹geheim›"),
        "Sitzungsprotokoll wurde geschrieben"
    );
    assert!(
        !files.contains(TOKEN) && !files.contains(KEY),
        "Klartext in einer Datei"
    );
    let _ = std::fs::remove_dir_all(&mounted);
}

/// DIST-014/AK5: Ein in der Oberfläche eingegebenes Geheimnis gilt nur, solange der Dienst
/// läuft, und wird nirgends gespeichert; die Antwort sagt der Oberfläche, dass es so ist.
#[tokio::test]
async fn dist_014_ak5_eingegebenes_geheimnis_gilt_bis_zum_neustart() {
    let mut env = Env::new("eingabe");
    let mut c = env.client("environment").await;
    let _: Value = c
        .call("secrets.set", json!({ "name": "hf_token", "value": TOKEN }))
        .await
        .unwrap();
    let listed: Value = c.call("secrets.list", Value::Null).await.unwrap();
    assert_eq!(listed["persistent"], json!(false));
    assert_eq!(
        listed["secrets"],
        json!([{"name": "hf_token", "stored": true, "external": false}])
    );
    assert!(!env.all_files().contains(TOKEN), "Klartext in einer Datei");

    drop(c);
    env.stop_daemon();
    let mut c = env.client("environment").await;
    let listed: Value = c.call("secrets.list", Value::Null).await.unwrap();
    assert_eq!(
        listed["secrets"],
        json!([{"name": "hf_token", "stored": false, "external": false}]),
        "das Geheimnis hat den Neustart überdauert"
    );
}
