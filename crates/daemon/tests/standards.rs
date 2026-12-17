//! Standard-Templates je Modell über den Dienst (CMD-010, CMD-004/AK2): Auflisten, Schutz vor
//! Überschreiben, Modellnamen am Endpunkt. Vorlagen und Modelle sind winzige Prüfdateien.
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

use infvr_daemon::client::{Client, ClientError};
use infvr_daemon::paths::Paths;
use serde_json::{Value, json};

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");

fn mock_engine() -> PathBuf {
    Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden")
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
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
    /// Zwei Modelle und zwei Vorlagen der simulierten Engine: `fein` gehört zu `gross`, mit
    /// einer zweiten Fassung, `allgemein` gilt für jedes Modell ohne eigene Vorlage.
    fn new(name: &str) -> Env {
        let root =
            std::env::temp_dir().join(format!("infvr-standard-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for model in ["gross", "klein"] {
            write(&root.join(format!("modelle/{model}.mockmodel")), "x");
        }
        write(&root.join("modelle/fremd.rad"), "x");
        write(
            &root.join("data/vorlagen/fein.toml"),
            &format!(
                r#"id = "fein"
title = "Groß, fein abgestimmt"
purpose = "Für mehrere Agenten."
engine = "mock"
entry = "eintrag-gross"
model_name = "gross"
checked = false
source = "Modellkarte"

[values]
port = {}
mock-parallel = 1

[[alternatives]]
id = "lang"
title = "Groß, eine Sitzung"
model_name = "gross-lang"
values = {{ mock-parallel = 2 }}
"#,
                free_port()
            ),
        );
        write(
            &root.join("data/vorlagen/allgemein.toml"),
            &format!(
                "id = \"allgemein\"\ntitle = \"Vorgaben\"\nengine = \"mock\"\nchecked = true\nsource = \"-\"\n[values]\nport = {}\n",
                free_port()
            ),
        );
        write(
            &root.join("data/empfehlungen.toml"),
            r#"version = 99

[[entries]]
id = "eintrag-gross"
group = "Test"
title = "Großes Modell"
action = "manual_only"
source_url = "https://example.org/gross"
engine = "mock"
why = "Test"
file = "gross.mockmodel"
checked = []
"#,
        );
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
        let r = |p: &str| self.root.join(p).display().to_string();
        let args: Vec<String> = [
            "--idle-timeout-ms".into(),
            "1000".into(),
            "--config-dir".into(),
            r("config"),
            "--cache-dir".into(),
            r("cache"),
            "--data-dir".into(),
            r("data"),
            "--set-env".into(),
            format!("HF_HUB_CACHE={}", r("hub")),
        ]
        .to_vec();
        let c = Client::connect_or_spawn_with(&self.paths, Path::new(DAEMON), &args)
            .await
            .unwrap();
        self.pid = Some(c.welcome.daemon_pid);
        c
    }

    fn stop(&mut self) {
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
        self.stop();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

async fn call(c: &mut Client, method: &str, params: Value) -> Value {
    c.call(method, params)
        .await
        .unwrap_or_else(|e| panic!("{method}: {e}"))
}

async fn setup(env: &mut Env) -> Client {
    let mut c = env.client().await;
    let dir = env.root.join("modelle").display().to_string();
    call(
        &mut c,
        "settings.set",
        json!({ "key": "download_dir", "value": dir }),
    )
    .await;
    call(
        &mut c,
        "engines.register",
        json!({ "program": mock_engine(), "name": "Mock", "kind": "mock" }),
    )
    .await;
    c
}

/// Wartet, bis die Standard-Presets da sind: Einlesen und Schema laufen im Hintergrund.
async fn standards(c: &mut Client, wanted: usize) -> Vec<Value> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let list = call(c, "presets.list", Value::Null).await;
        let found = list["standards"].as_array().unwrap().clone();
        if found.len() == wanted {
            return found;
        }
        assert!(Instant::now() < deadline, "{wanted} erwartet: {list}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn by_name<'a>(list: &'a [Value], name: &str) -> &'a Value {
    list.iter()
        .find(|s| s["preset"]["name"] == name)
        .unwrap_or_else(|| panic!("{name} fehlt in {list:?}"))
}

/// Namen am Endpunkt, sobald sie `wanted` sind
async fn endpoint_names(c: &mut Client, wanted: &[&str]) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let s = call(c, "gateway.status", Value::Null).await;
        if s["models"] == json!(wanted) {
            return;
        }
        assert!(Instant::now() < deadline, "{wanted:?} erwartet: {s}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// CMD-010/AK1, AK2, AK5, CMD-009/AK11, AK12, CMD-004/AK2: je Modell die passenden Vorlagen,
/// auch gleich nach dem Eintragen der Engine; nichts davon liegt als Datei vor, lässt sich
/// überschreiben oder löschen; unter neuer Kennung entsteht ein eigenes Preset.
#[tokio::test]
async fn cmd_010_ak1_ak2_sammlung_je_modell() {
    let mut env = Env::new("sammlung");
    let mut c = setup(&mut env).await;
    let list = standards(&mut c, 3).await;

    let fine = by_name(&list, "Groß, fein abgestimmt");
    assert_eq!(fine["model"], "gross.mockmodel", "{fine}");
    assert_eq!(fine["purpose"], "Für mehrere Agenten.");
    assert_eq!(
        (&fine["checked"], &fine["source"]),
        (&json!(false), &json!("Modellkarte"))
    );
    assert_eq!(fine["preset"]["template"], "fein");
    assert_eq!(fine["preset"]["aliases"], json!(["gross"]));
    assert_eq!(fine["preset"]["settings"]["values"]["--mock-parallel"], 1);
    let model = env.root.join("modelle/gross.mockmodel");
    assert_eq!(
        fine["preset"]["settings"]["model_ref"],
        model.display().to_string()
    );
    assert!(fine["preset"]["settings"]["model_entry"].is_string());
    let long = by_name(&list, "Groß, eine Sitzung");
    assert_eq!(long["preset"]["aliases"], json!(["gross-lang"]));
    assert_eq!(long["preset"]["settings"]["values"]["--mock-parallel"], 2);
    // die allgemeine Vorlage nur für das Modell ohne eigene; der Name kommt aus der Datei
    let plain = by_name(&list, "Vorgaben");
    assert_eq!(plain["model"], "klein.mockmodel");
    assert_eq!(plain["preset"]["aliases"], json!([plain["model_name"]]));

    // AK2: ablehnen, auch mit geänderten Werten; die Liste bleibt gleich
    let mut changed = fine["preset"].clone();
    changed["settings"]["values"]["--mock-parallel"] = json!(7);
    let e = c
        .call::<Value>("presets.save", json!({ "preset": changed }))
        .await
        .unwrap_err();
    assert!(
        matches!(&e, ClientError::Remote(r) if r.message.contains("Speichern unter") && r.message.contains("Groß, fein abgestimmt")),
        "{e}"
    );
    let e = c
        .call::<Value>("presets.delete", json!({ "id": fine["preset"]["id"] }))
        .await
        .unwrap_err();
    assert!(e.to_string().contains("nicht löschen"), "{e}");
    assert_eq!(standards(&mut c, 3).await, list);
    let files = std::fs::read_dir(env.root.join("config/presets"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(files, 0, "Standard-Preset als Datei");

    // CMD-004/AK2: unter neuer Kennung ein eigenes; das Standard-Preset bleibt
    changed["id"] = json!("6f1d2c1e-0c43-4c7c-9f0e-2d8f4f6a1b11");
    changed["name"] = json!("Mein Groß");
    changed["aliases"] = json!(["mein-gross"]);
    call(&mut c, "presets.save", json!({ "preset": changed })).await;
    let all = call(&mut c, "presets.list", Value::Null).await;
    let own = &all["groups"][0]["presets"][0];
    assert_eq!(
        (&own["name"], &own["settings"]["values"]["--mock-parallel"]),
        (&json!("Mein Groß"), &json!(7))
    );
    assert_eq!(all["standards"], json!(list));

    // feste Kennung auch nach einem Neustart
    drop(c);
    env.stop();
    let mut c = env.client().await;
    assert_eq!(standards(&mut c, 3).await, list);
}

/// CMD-010/AK4, AK5: erreichbar unter dem Modellnamen, nach einem Neustart ohne Zutun der
/// Oberfläche; ein eigenes Preset mit diesem Namen geht vor; als Ziel des festen Namens wählbar.
#[tokio::test]
async fn cmd_010_ak4_ak5_am_endpunkt() {
    let mut env = Env::new("endpunkt");
    let mut c = setup(&mut env).await;
    let list = standards(&mut c, 3).await;
    let port = free_port();
    for (key, value) in [
        ("gateway_port", json!(port)),
        ("gateway_enabled", json!(true)),
    ] {
        call(
            &mut c,
            "settings.set",
            json!({ "key": key, "value": value }),
        )
        .await;
    }
    let plain = by_name(&list, "Vorgaben")["model_name"]
        .as_str()
        .unwrap()
        .to_string();
    endpoint_names(&mut c, &["gross", "gross-lang", &plain]).await;

    // die Anfrage startet das Standard-Preset
    let test = json!({ "model": "gross-lang", "prompt": "Hallo" });
    let answer = call(&mut c, "gateway.test", test.clone()).await;
    assert!(
        !answer["text"].as_str().unwrap_or_default().is_empty(),
        "{answer}"
    );
    let running = |s: &Value| s["run"]["preset_id"].clone();
    let status = call(&mut c, "status", Value::Null).await;
    let long = by_name(&list, "Groß, eine Sitzung")["preset"].clone();
    assert_eq!(running(&status), long["id"], "{status}");

    // ein eigenes mit demselben Namen übernimmt ihn; das Standard-Preset nennt den Träger
    let mut own = long.clone();
    own["id"] = json!("6f1d2c1e-0c43-4c7c-9f0e-2d8f4f6a1b22");
    own["name"] = json!("Meine Sitzung");
    call(&mut c, "presets.save", json!({ "preset": own })).await;
    let now = standards(&mut c, 3).await;
    let taken = by_name(&now, "Groß, eine Sitzung");
    assert_eq!(taken["taken_by"], "Meine Sitzung", "{taken}");
    assert!(taken["preset"].get("aliases").is_none(), "{taken}");
    call(&mut c, "gateway.test", test).await;
    let status = call(&mut c, "status", Value::Null).await;
    assert_eq!(running(&status), own["id"], "{status}");

    // GW-016: als Ziel des festen Namens wählbar, auch ohne eigenen Modellnamen
    let target = call(
        &mut c,
        "gateway.set_target",
        json!({ "preset_id": long["id"], "start": false }),
    )
    .await;
    assert_eq!(target["target"]["name"], "Groß, eine Sitzung", "{target}");
    call(
        &mut c,
        "gateway.test",
        json!({ "model": "local-default", "prompt": "Hallo" }),
    )
    .await;
    let status = call(&mut c, "status", Value::Null).await;
    assert_eq!(running(&status), long["id"], "{status}");
    call(&mut c, "stop", Value::Null).await;

    // nach einem Neustart ohne `presets.list` und ohne `catalog.list`
    drop(c);
    env.stop();
    let mut c = env.client().await;
    endpoint_names(&mut c, &["gross", "gross-lang", &plain]).await;
}
