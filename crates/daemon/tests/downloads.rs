//! Empfehlungsliste, Downloads, Image-Bezug und Vorlagen im Dienst gegen simulierte Werkzeuge
//! ohne Netz (DL-003/AK8; DL-001 bis DL-009, ENG-028, CMD-009; Spec v1.10 §9). Alle Aufträge
//! laufen ohne verbundene Oberfläche; die Abfrage `downloads.list` zeigt sie (DL-003/AK4).
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use infvr_adapters::files::DataDirs;
use infvr_adapters::secrets::{MemoryStore, SecretStore};
use infvr_adapters::syscheck::SystemEnv;
use infvr_core::preset::ServerPreset;
use infvr_core::recommend::{DownloadJob, DownloadState};
use infvr_core::settings::ParamPath;
use infvr_core::state::StateKind;
use infvr_daemon::app::App;
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{Event, Snapshot};
use infvr_daemon::supervisor::Supervisor;
use serde_json::{Value, json};

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");
const TOKEN: &str = "hf_geheim_0815";

fn sibling(name: &str) -> PathBuf {
    Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{name} nicht gefunden"))
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Env {
    root: PathBuf,
    rt: PathBuf,
    app: App,
}

impl Env {
    fn new(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("infvr-dl-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let rt = root.join("rt");
        std::fs::create_dir_all(&rt).unwrap();
        std::fs::create_dir_all(root.join("dev/dri")).unwrap();
        std::fs::write(root.join("dev/dri/renderD128"), b"").unwrap();
        script(
            &root.join("docker"),
            &format!(
                "export MOCK_CONTAINER_STATE='{}'\nexport MOCK_CONTAINER_ENGINE='{}'\nexport MOCK_PULL_DELAY_MS=${{MOCK_PULL_DELAY_MS:-0}}\nexec '{}' \"$@\"\n",
                rt.display(),
                sibling("mock-engine").display(),
                sibling("mock-container").display()
            ),
        );
        // Werkzeuge hf und git: Verhalten aus Dateien, damit jeder Aufruf es neu liest
        for tool in ["hf", "git"] {
            script(
                &root.join(tool),
                &format!(
                    "export MOCK_DL_MODE=$(cat '{r}/mode' 2>/dev/null || echo ok)\nexport MOCK_DL_BYTES=$(cat '{r}/bytes' 2>/dev/null || echo 300000)\nexport MOCK_DL_STEP_MS=$(cat '{r}/step' 2>/dev/null || echo 100)\nexport MOCK_DL_LOG='{r}/aufrufe.log'\nexec '{}' \"$@\"\n",
                    sibling("mock-download").display(),
                    r = root.display()
                ),
            );
        }
        let secrets = MemoryStore::default();
        secrets.set("hf_token", TOKEN).unwrap();
        let app = Env::app_at(&root, Box::new(secrets));
        Env { root, rt, app }
    }

    fn app_at(root: &Path, secrets: Box<dyn SecretStore>) -> App {
        let app = App::with_secrets(
            DataDirs {
                config: root.join("config"),
                cache: root.join("cache"),
                data: root.join("data"),
            },
            Paths {
                runtime_dir: root.join("run"),
                state_dir: root.join("state"),
            },
            Supervisor::new(Default::default()),
            secrets,
        );
        app.set_telemetry_source(infvr_adapters::telemetry::source_by_name("none").unwrap());
        app.set_system_env(SystemEnv {
            container: false,
            dev_root: root.join("dev"),
            model_root: root.join("modelle"),
            mountinfo: root.join("mountinfo"),
            sys_root: root.join("sys"),
            osrelease: root.join("osrelease"),
            container_programs: vec![root.join("docker").display().to_string()],
            terminal: Default::default(),
            docker_contexts_meta: root.join("docker-contexts"),
        });
        app
    }

    fn set(&self, file: &str, value: &str) {
        std::fs::write(self.root.join(file), value).unwrap();
    }

    /// Eigene Liste mit den simulierten Werkzeugen (DL-009)
    fn list(&self, extra: &str) -> String {
        format!(
            r#"version = 1

[actions.docker_pull]
tool = "container"
run = ["pull", "{{image}}"]

[actions.hf_download]
tool = "{r}/hf"
run = ["download", "{{repo}}", "{{file}}", "--local-dir", "{{target}}"]
secret_env = {{ HF_TOKEN = "hf_token" }}
hint = "hf nach der Anleitung installieren"

[actions.git_clone]
tool = "{r}/git"
run = ["clone", "--depth", "1", "{{url}}", "{{target}}"]

[[entries]]
id = "modell-a"
group = "B"
title = "Modell A"
action = "hf_download"
repo = "pub/repo-a"
file = "a.rad"
source_url = "https://example.org/a"
engine = "radiance"
why = "Test"
disk_bytes = 300000

[[entries]]
id = "modell-b"
group = "B"
title = "Modell B"
action = "hf_download"
repo = "pub/repo-b"
file = "b.rad"
source_url = "https://example.org/b"
engine = "radiance"
why = "Test"
disk_bytes = 300000

[[entries]]
id = "quelle"
group = "A"
title = "Quelle"
action = "git_clone"
url = "https://example.org/quelle.git"
source_url = "https://example.org/quelle"
engine = "paiton"
why = "Test"
disk_bytes = 300000

[[entries]]
id = "paiton-image-qwen4"
group = "A"
title = "Paiton-Image"
action = "docker_pull"
image = "example/paiton:qwen4-test"
source_url = "https://example.org/paiton"
engine = "paiton"
why = "Test"
disk_bytes = 1000

[[entries]]
id = "nur-verweis"
group = "A"
title = "Nur ein Verweis"
action = "manual_only"
source_url = "https://example.org/verweis"
engine = "paiton"
why = "Test"
{extra}"#,
            r = self.root.display()
        )
    }

    async fn call(&self, method: &str, p: Value) -> Result<Value, String> {
        self.app.dispatch(method, p).await.map_err(|e| e.message)
    }

    async fn setup(&self) {
        let text = self.list("");
        self.call("recommendations.save", json!({ "text": text }))
            .await
            .unwrap();
        self.call(
            "settings.set",
            json!({ "key": "download_reserve_gb", "value": 0 }),
        )
        .await
        .unwrap();
    }

    async fn jobs(&self) -> Vec<DownloadJob> {
        serde_json::from_value(self.call("downloads.list", Value::Null).await.unwrap()).unwrap()
    }

    async fn job(&self, id: &str) -> DownloadJob {
        self.jobs().await.into_iter().find(|j| j.id == id).unwrap()
    }

    async fn wait_state(&self, id: &str, state: DownloadState) -> DownloadJob {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let j = self.job(id).await;
            if j.state == state {
                return j;
            }
            assert!(
                Instant::now() < deadline,
                "Zustand {state:?} nicht erreicht: {j:?}"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn start(&self, entry: &str) -> DownloadJob {
        let v = self
            .call(
                "downloads.start",
                json!({ "entry": entry, "confirm": true }),
            )
            .await
            .unwrap();
        serde_json::from_value(v).unwrap()
    }

    async fn state_of(&self, entry: &str) -> Value {
        let v = self
            .call("recommendations.list", Value::Null)
            .await
            .unwrap();
        v["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["entry"]["id"] == entry)
            .unwrap()
            .clone()
    }

    fn model(&self, rel: &str) -> PathBuf {
        self.root.join("data/modelle").join(rel)
    }

    async fn status(&self) -> Snapshot {
        serde_json::from_value(self.call("status", Value::Null).await.unwrap()).unwrap()
    }

    async fn wait_server(&self, kind: StateKind) -> Snapshot {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let s = self.status().await;
            if s.state.kind() == kind {
                return s;
            }
            assert!(
                Instant::now() < deadline,
                "Zustand {kind:?} nicht erreicht: {:?}
{}",
                s.state,
                s.lines.join(
                    "
"
                )
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// DL-003/AK1, AK3, AK5, AK7; DL-005/AK1, AK3, AK5; DL-007/AK1, AK2, AK3; DL-002/AK2, AK3, AK4;
/// DL-008/AK4: Rückfrage ohne Bezug; zwei Aufträge nacheinander in der Reihenfolge des
/// Eingangs, nur mit dem Werkzeug der Liste; Fortschritt aus der Größe am Ziel, höchstens ein
/// Ereignis je Sekunde; Ablage nach Herausgeber und Repository; danach „vorhanden“ und im
/// Katalog mit Verweis; gelöscht wird nur Eigenes, mit Rückfrage.
#[tokio::test]
async fn dl_003_dl_005_dl_007_auftraege_nacheinander() {
    let env = Env::new("reihe");
    env.setup().await;
    let (_, mut events) = env.app.supervisor().attach();

    let ask = env
        .call("downloads.start", json!({ "entry": "modell-a" }))
        .await
        .unwrap();
    assert_eq!(ask["confirm"]["source"], "https://example.org/a");
    assert_eq!(ask["confirm"]["size_bytes"], 300000);
    let target = env.model("pub/repo-a");
    assert_eq!(ask["confirm"]["target"], target.display().to_string());
    assert!(env.jobs().await.is_empty(), "ohne Bestätigung kein Auftrag");

    let a = env.start("modell-a").await;
    let b = env.start("modell-b").await;
    assert_eq!(env.job(&b.id).await.state, DownloadState::Queued);
    assert!(
        env.call(
            "downloads.start",
            json!({ "entry": "modell-a", "confirm": true })
        )
        .await
        .unwrap_err()
        .contains("schon ein Auftrag")
    );
    let state = env.state_of("modell-a").await;
    assert_eq!(state["state"]["kind"], "downloading");
    env.wait_state(&a.id, DownloadState::Done).await;
    let b_done = env.wait_state(&b.id, DownloadState::Done).await;
    assert_eq!(b_done.bytes_done, Some(300000));
    // Reihenfolge: A vor B
    let log = std::fs::read_to_string(env.root.join("aufrufe.log")).unwrap();
    let order: Vec<&str> = log.lines().map(|l| l.split(' ').nth(2).unwrap()).collect();
    assert_eq!(order, ["a.rad", "b.rad"]);
    // Ablage und Zustand
    assert!(env.model("pub/repo-a/a.rad").is_file());
    let state = env.state_of("modell-a").await;
    assert_eq!(state["state"]["kind"], "installed");
    assert_eq!(
        state["path"],
        env.model("pub/repo-a/a.rad").display().to_string()
    );
    assert!(state["free_bytes"].as_u64().unwrap() > 0);
    // nur das Werkzeug der Liste (DL-008/AK4)
    assert!(
        a.command
            .starts_with(&format!("{}/hf ", env.root.display())),
        "{}",
        a.command
    );
    // letzte Zeilen mit dem Befehl, ohne Token
    let job = env.job(&a.id).await;
    assert!(
        job.lines
            .iter()
            .any(|l| l.starts_with("$ ") && l.contains("download pub/repo-a a.rad"))
    );
    // Ereignisse: Fortschritt höchstens einmal je Sekunde, Abschluss eigenes Ereignis
    let mut progress = Vec::new();
    let mut done = false;
    while let Ok(ev) = events.try_recv() {
        if let Event::Download { job } = ev
            && job.id == a.id
        {
            match job.state {
                DownloadState::Running if job.bytes_done.is_some() => {
                    progress.push((Instant::now(), job.bytes_done.unwrap()));
                }
                DownloadState::Done => done = true,
                _ => {}
            }
        }
    }
    assert!(done, "Abschluss fehlt");
    assert!(!progress.is_empty(), "kein Fortschritt");
    let ratio = progress
        .iter()
        .filter(|(_, b)| *b > 0 && *b < 300000)
        .count();
    assert!(ratio >= 1, "Zwischenstand fehlt: {progress:?}");
    assert!(
        progress.len() <= 6,
        "zu viele Ereignisse: {}",
        progress.len()
    );
    // DL-007/AK2: im Katalog mit Verweis auf den Eintrag
    let cat = env.call("catalog.scan", Value::Null).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut found = false;
    while Instant::now() < deadline && !found {
        let cat = env.call("catalog.list", Value::Null).await.unwrap();
        found = cat["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["recommendation"] == "modell-a");
        if !found {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    assert!(found, "nicht im Katalog: {cat}");

    // DL-007/AK3, AK4: Fremdes wird nicht gelöscht; Eigenes nur nach Rückfrage. Die Liste
    // sagt, was InfVR selbst geladen hat, damit die Oberfläche nur dort „Löschen“ anbietet.
    assert_eq!(env.state_of("modell-a").await["owned"], true);
    assert!(env.state_of("quelle").await.get("owned").is_none());
    std::fs::create_dir_all(env.model("pub/fremd")).unwrap();
    std::fs::write(env.model("pub/fremd/f.rad"), b"fremd").unwrap();
    let e = env
        .call(
            "downloads.delete",
            json!({ "entry": "quelle", "confirm": true }),
        )
        .await
        .unwrap_err();
    assert!(e.contains("nicht selbst geladen"), "{e}");
    let ask = env
        .call("downloads.delete", json!({ "entry": "modell-a" }))
        .await
        .unwrap();
    assert_eq!(ask["confirm"]["size_bytes"], 300000);
    assert!(env.model("pub/repo-a/a.rad").is_file());
    let gone = env
        .call(
            "downloads.delete",
            json!({ "entry": "modell-a", "confirm": true }),
        )
        .await
        .unwrap();
    assert_eq!(gone["freed_bytes"], 300000);
    assert!(!env.model("pub/repo-a/a.rad").exists());
    assert!(env.model("pub/fremd/f.rad").is_file());
    assert!(env.model("pub/repo-b/b.rad").is_file());
    assert_eq!(
        env.state_of("modell-a").await["state"]["kind"],
        "not_installed"
    );
}

/// DL-006/AK1, AK2, AK3: Abbruch beendet das Werkzeug rasch, der Eintrag ist „unvollständig“;
/// ein neuer Auftrag setzt fort; Teile entfernt nur die eigene Aktion mit Angabe des Platzes.
#[tokio::test]
async fn dl_006_ak1_ak2_ak3_abbrechen_und_fortsetzen() {
    let env = Env::new("abbruch");
    env.setup().await;
    env.set("mode", "hang");
    let a = env.start("modell-a").await;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let j = env.job(&a.id).await;
        if j.bytes_done.unwrap_or(0) > 0 {
            break;
        }
        assert!(Instant::now() < deadline, "kein Fortschritt: {j:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let t0 = Instant::now();
    env.call("downloads.cancel", json!({ "id": a.id }))
        .await
        .unwrap();
    let j = env.wait_state(&a.id, DownloadState::Cancelled).await;
    assert!(t0.elapsed() < Duration::from_secs(10));
    assert!(j.message.contains("abgebrochen"));
    assert_eq!(env.state_of("modell-a").await["state"]["kind"], "partial");
    let part = env.model("pub/repo-a/.cache/huggingface/download/a.rad.incomplete");
    let size = std::fs::metadata(&part).unwrap().len();
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(
        std::fs::metadata(&part).unwrap().len(),
        size,
        "Werkzeug schreibt weiter"
    );

    // fortsetzen
    env.set("mode", "ok");
    let again = env.start("modell-a").await;
    let done = env.wait_state(&again.id, DownloadState::Done).await;
    assert!(
        done.lines.iter().any(|l| l.contains("Resuming download")),
        "{:?}",
        done.lines
    );
    assert_eq!(env.state_of("modell-a").await["state"]["kind"], "installed");

    // Teile entfernen: nur bei unvollständigen Einträgen, mit Platzangabe
    env.set("mode", "hang");
    let b = env.start("modell-b").await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    env.call("downloads.cancel", json!({ "id": b.id }))
        .await
        .unwrap();
    env.wait_state(&b.id, DownloadState::Cancelled).await;
    assert!(
        env.call("downloads.remove_partial", json!({ "entry": "modell-a" }))
            .await
            .unwrap_err()
            .contains("nicht unvollständig")
    );
    let r = env
        .call("downloads.remove_partial", json!({ "entry": "modell-b" }))
        .await
        .unwrap();
    assert!(r["freed_bytes"].as_u64().unwrap() > 0);
    assert!(!env.model("pub/repo-b/.cache").exists());
    assert_eq!(
        env.state_of("modell-b").await["state"]["kind"],
        "not_installed"
    );
}

/// DL-006/AK5, DL-008/AK3: Scheitert das Werkzeug (etwa ohne Netz), ist der Eintrag „Fehler“
/// mit den letzten Zeilen, die den Grund nennen; kein Wiederholversuch. DL-008/AK2: Das Token geht über die Umgebung und erscheint nirgends.
#[tokio::test]
async fn dl_006_ak5_dl_008_ak2_fehler_und_token() {
    let env = Env::new("fehler");
    env.setup().await;
    env.set("mode", "fail");
    let a = env.start("modell-a").await;
    let j = env.wait_state(&a.id, DownloadState::Failed).await;
    assert!(j.message.contains("Connection refused"), "{}", j.message);
    let state = env.state_of("modell-a").await;
    assert_eq!(state["state"]["kind"], "error");
    assert!(
        state["state"]["reason"]
            .as_str()
            .unwrap()
            .contains("Connection refused")
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    let log = std::fs::read_to_string(env.root.join("aufrufe.log")).unwrap();
    assert_eq!(log.lines().count(), 1, "kein Wiederholversuch");

    env.set("mode", "token");
    env.set("bytes", "20000");
    let (_, mut events) = env.app.supervisor().attach();
    let b = env.start("modell-b").await;
    let j = env.wait_state(&b.id, DownloadState::Done).await;
    assert!(
        j.lines.iter().any(|l| l == "using token ***"),
        "{:?}",
        j.lines
    );
    let mut seen = String::new();
    while let Ok(ev) = events.try_recv() {
        seen.push_str(&serde_json::to_string(&ev).unwrap());
    }
    let all = format!(
        "{seen}{}",
        serde_json::to_string(&env.jobs().await).unwrap()
    );
    assert!(!all.contains(TOKEN), "Token sichtbar");
    assert!(!j.command.contains(TOKEN));
}

/// DL-004/AK1, AK4: zu wenig Platz verhindert den Beginn, die Meldung nennt Bedarf, freien
/// Platz und Ziel; geprüft wird beim Beginn, eingereiht ist der Auftrag schon. DL-003/AK2: fehlendes Werkzeug mit Hinweis. DL-001/AK4, AK6: nur Einträge der
/// Liste, `manual_only` ohne Bezug.
#[tokio::test]
async fn dl_004_dl_003_ak2_dl_001_ak6_sperren() {
    let env = Env::new("sperren");
    let huge = env.list("").replace(
        "disk_bytes = 300000\n\n[[entries]]\nid = \"modell-b\"",
        "disk_bytes = 900000000000000000\n\n[[entries]]\nid = \"modell-b\"",
    );
    env.call("recommendations.save", json!({ "text": huge }))
        .await
        .unwrap();
    let a = env.start("modell-a").await;
    let j = env.wait_state(&a.id, DownloadState::Failed).await;
    assert!(
        j.message.contains("zu wenig Platz") && j.message.contains("pub/repo-a"),
        "{}",
        j.message
    );
    assert!(!env.root.join("aufrufe.log").exists(), "Werkzeug gestartet");

    let e = env
        .call(
            "downloads.start",
            json!({ "entry": "gibt-es-nicht", "confirm": true }),
        )
        .await
        .unwrap_err();
    assert!(e.contains("steht nicht in der Empfehlungsliste"));
    let e = env
        .call(
            "downloads.start",
            json!({ "entry": "nur-verweis", "confirm": true }),
        )
        .await
        .unwrap_err();
    assert!(e.contains("nur die Quelle https://example.org/verweis"));
    assert_eq!(env.state_of("nur-verweis").await["state"]["kind"], "manual");

    let missing = env.list("").replace(
        &format!("{}/git", env.root.display()),
        "/nicht-vorhanden/git",
    );
    env.call("recommendations.save", json!({ "text": missing }))
        .await
        .unwrap();
    let e = env
        .call(
            "downloads.start",
            json!({ "entry": "quelle", "confirm": true }),
        )
        .await
        .unwrap_err();
    assert!(
        e.contains("Werkzeug /nicht-vorhanden/git nicht gefunden"),
        "{e}"
    );
}

/// DL-009/AK1, AK2, AK3; DL-001/AK3; DL-008/AK1: eigene Fassung vor der Vorlage, fehlerhafte
/// wird nicht übernommen, zurücksetzen stellt die Vorlage her; die Liste ruft kein Werkzeug
/// auf. DL-002/AK5: Vermerke überleben einen
/// Neustart; ein unterbrochener Auftrag ist „unvollständig“.
#[tokio::test]
async fn dl_009_dl_002_ak5_pflege_und_neustart() {
    let env = Env::new("pflege");
    let shipped = env.call("recommendations.list", Value::Null).await.unwrap();
    assert_eq!(shipped["origin"], "shipped");
    let e = env
        .call(
            "recommendations.save",
            json!({ "text": "version = 1\n[[entries]]\nid = \"x\"\naction = \"git_clone\"\n" }),
        )
        .await
        .unwrap_err();
    assert!(e.contains("Eintrag „x“"), "{e}");
    assert_eq!(
        env.call("recommendations.list", Value::Null).await.unwrap()["origin"],
        "shipped"
    );
    let text = env.list("").replace("version = 1", "version = 0");
    env.call("recommendations.save", json!({ "text": text }))
        .await
        .unwrap();
    let own = env.call("recommendations.list", Value::Null).await.unwrap();
    assert_eq!(own["origin"], "own");
    assert!(own["notes"].to_string().contains("neuer als die eigene"));
    let got = env.call("recommendations.get", Value::Null).await.unwrap();
    assert!(got["text"].as_str().unwrap().contains("modell-a"));

    // unterbrochener Auftrag aus einem früheren Lauf
    std::fs::create_dir_all(env.root.join("data")).unwrap();
    std::fs::write(
        env.root.join("data/downloads.json"),
        r#"{ "modell-a": { "running": true } }"#,
    )
    .unwrap();
    let restarted = Env::app_at(&env.root, Box::new(MemoryStore::default()));
    let v = restarted
        .dispatch("recommendations.list", Value::Null)
        .await
        .unwrap();
    let a = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["entry"]["id"] == "modell-a")
        .unwrap();
    assert_eq!(a["state"]["kind"], "partial");

    // DL-008/AK1: Liste und Zustände ohne Werkzeug und ohne Bezug
    assert!(!env.root.join("aufrufe.log").exists());
    let calls = std::fs::read_to_string(env.rt.join("calls.log")).unwrap_or_default();
    assert!(!calls.contains("\"pull\""), "{calls}");

    env.call("recommendations.reset", Value::Null)
        .await
        .unwrap();
    assert_eq!(
        env.call("recommendations.list", Value::Null).await.unwrap()["origin"],
        "shipped"
    );
}

const RECIPE: &str = r#"format = 1
engine = "mock"
title = "Simulierte Engine"

[[variants]]
id = "bild"
title = "Image"
runtime = "container"
source = "Test"
checked = "Test"

[variants.container]
image = "example/mock:{tag}"
container_port = 8000

[variants.latest]
run = ["sh", "-c", "echo 'tags: 1.0.0 2.0.0'"]
extract = { regex = '([0-9][0-9.]+)' }
source = "Test"

[[variants.inputs]]
id = "tag"
title = "Marke"
default = "1"
"#;

/// ENG-028/AK1, AK2, AK3, AK4: Bezug einer Container-Variante als Auftrag und Eintragen; eine
/// Aktualisierung behält das vorige Image als Vorversion; Zurückgehen tauscht; Entfernen
/// nennt vorher den Platz und entfernt das Image bei der Laufzeit.
#[tokio::test]
async fn eng_028_bezug_aktualisierung_vorversion() {
    let env = Env::new("bild");
    env.setup().await;
    std::fs::create_dir_all(env.root.join("config/recipes")).unwrap();
    std::fs::write(env.root.join("config/recipes/mock.toml"), RECIPE).unwrap();
    let v = env
        .call(
            "engines.install",
            json!({ "kind": "mock", "variant": "bild", "inputs": {} }),
        )
        .await
        .unwrap();
    let job: DownloadJob = serde_json::from_value(v).unwrap();
    assert_eq!(job.entry, "engine:mock/bild");
    assert!(
        job.command.ends_with("pull example/mock:1"),
        "{}",
        job.command
    );
    let done = env.wait_state(&job.id, DownloadState::Done).await;
    assert!(done.message.contains("eingetragen"), "{}", done.message);
    assert_eq!(done.layers_done, Some(2));
    let list = env.call("engines.list", Value::Null).await.unwrap();
    let inst = list.as_array().unwrap()[0].clone();
    let id = inst["id"].as_str().unwrap().to_string();
    let first = inst["container"]["digest"].as_str().unwrap().to_string();
    assert!(first.starts_with("example/mock@sha256:"), "{first}");

    // Aktualisierung derselben Marke: neuer Inhalt
    let v = env
        .call("engines.upgrade", json!({ "id": id }))
        .await
        .unwrap();
    let job: DownloadJob = serde_json::from_value(v).unwrap();
    let done = env.wait_state(&job.id, DownloadState::Done).await;
    assert!(done.message.contains("Vorversion"), "{}", done.message);
    let inst = env.call("engines.list", Value::Null).await.unwrap()[0].clone();
    let second = inst["container"]["digest"].as_str().unwrap().to_string();
    assert_ne!(first, second);
    assert_eq!(inst["container"]["previous"]["digest"], first.as_str());
    assert!(
        inst["container"]["previous"]["size_bytes"]
            .as_u64()
            .unwrap()
            > 0
    );

    let back = env
        .call("engines.rollback", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(back["container"]["digest"], first.as_str());
    assert_eq!(back["container"]["previous"]["digest"], second.as_str());

    let removed = env
        .call("engines.previous.remove", json!({ "id": id }))
        .await
        .unwrap();
    assert!(removed["container"]["previous"].is_null());
    let calls = std::fs::read_to_string(env.rt.join("calls.log")).unwrap();
    assert!(
        calls.contains(&format!("[\"image\",\"rm\",\"{second}\"]")),
        "{calls}"
    );

    // AK2: Suche nach dem Rezept der Variante; aktualisiert wird erst auf Aktion
    let found = env
        .call("engines.updates.check", Value::Null)
        .await
        .unwrap();
    let info = found
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["installation_id"] == id.as_str())
        .unwrap()
        .clone();
    assert_eq!(info["available"], "2.0.0", "{info}");
    let inst = env.call("engines.list", Value::Null).await.unwrap()[0].clone();
    assert_eq!(inst["container"]["digest"], first.as_str());
    let v = env
        .call("engines.upgrade", json!({ "id": id, "version": "2.0.0" }))
        .await
        .unwrap();
    let job: DownloadJob = serde_json::from_value(v).unwrap();
    assert!(
        job.command.ends_with("pull example/mock:2.0.0"),
        "{}",
        job.command
    );
    env.wait_state(&job.id, DownloadState::Done).await;
    let inst = env.call("engines.list", Value::Null).await.unwrap()[0].clone();
    assert_eq!(inst["container"]["image"], "example/mock:2.0.0");
    assert_eq!(inst["container"]["previous"]["digest"], first.as_str());
}

/// CMD-009/AK2, AK3, AK4, AK5, AK6, AK8 und DL-007/AK5: Vorlagen mit Quelle und Prüfstand; nach dem
/// Bezug werden die Vorlagen des Eintrags angeboten; das Preset trägt vorläufige Werte und
/// den abgeschalteten Regelsatz und ist ein gewöhnliches Preset.
#[tokio::test]
async fn cmd_009_dl_007_ak5_vorlage_nach_dem_bezug() {
    let env = Env::new("vorlage");
    env.setup().await;
    let t = env.call("templates.list", Value::Null).await.unwrap();
    let ids: Vec<&str> = t["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["template"]["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"paiton-qwen4-4bit") && ids.contains(&"radiance-qwen4-iq4r"));
    assert!(t["templates"][0]["template"]["source"].as_str().is_some());

    // Paiton-Image laden: danach die Vorlagen des Eintrags
    let job = env.start("paiton-image-qwen4").await;
    let done = env.wait_state(&job.id, DownloadState::Done).await;
    assert_eq!(done.templates, ["paiton-qwen4-3bit", "paiton-qwen4-4bit"]);
    // ENG-028/AK1: Das Image ist danach als Installation eingetragen
    assert!(done.message.contains("eingetragen"), "{}", done.message);

    // Installation eintragen (ohne /dev/kfd im Testcontainer)
    let shipped = infvr_adapters::engines::by_kind("paiton")
        .unwrap()
        .default_recipe()
        .unwrap()
        .replace(
            r#"devices = ["/dev/kfd", "{render}"]"#,
            r#"devices = ["{render}"]"#,
        )
        .replace(
            r#"group_add = ["{gid:/dev/kfd}", "{gid:{render}}"]"#,
            r#"group_add = ["{gid:{render}}"]"#,
        );
    std::fs::create_dir_all(env.root.join("config/recipes")).unwrap();
    std::fs::write(env.root.join("config/recipes/paiton.toml"), shipped).unwrap();
    let v = env
        .call(
            "engines.register",
            json!({
                "image": "example/paiton:qwen4-test",
                "name": "Paiton",
                "kind": "paiton",
                "container_program": env.root.join("docker"),
                "options": "qwen4-35b",
            }),
        )
        .await
        .unwrap();
    let inst = v["installation"]["id"].as_str().unwrap().to_string();

    // eine GPU mit Bildschirm
    let drm = env.root.join("sys/class/drm/card1-DP-1");
    std::fs::create_dir_all(&drm).unwrap();
    std::fs::write(drm.join("status"), "connected\n").unwrap();
    let r = env
        .call(
            "templates.preset",
            json!({ "template": "paiton-qwen4-4bit", "installation": inst }),
        )
        .await
        .unwrap();
    let preset = &r["preset"];
    assert_eq!(preset["template"], "paiton-qwen4-4bit");
    assert_eq!(preset["settings"]["values"]["--weights"], "4bit");
    assert_eq!(preset["settings"]["values"]["--max-model-len"], 262144);
    assert_eq!(preset["provisional"], json!(["--max-model-len"]));
    assert_eq!(
        preset["guard"],
        json!({ "id": "qwen4-denken", "enabled": false })
    );
    assert!(r["deviations"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["notes"].to_string().contains("ungeprüft"));
    // gewöhnliches Preset: in der Liste; eine Änderung nimmt den Vermerk „vorläufig“
    let list = env.call("presets.list", Value::Null).await.unwrap();
    assert!(list.to_string().contains("paiton-qwen4-4bit"));
    let mut changed = preset.clone();
    changed["settings"]["values"]["--max-model-len"] = json!(131072);
    env.call("presets.save", json!({ "preset": changed }))
        .await
        .unwrap();
    let list = env.call("presets.list", Value::Null).await.unwrap();
    // nur die eigenen: Standard-Presets behalten ihren Vermerk
    let text = list["groups"].to_string();
    assert!(
        text.contains("paiton-qwen4-4bit"),
        "Vermerk der Vorlage fehlt: {text}"
    );
    assert!(!text.contains("\"provisional\""), "noch vorläufig: {text}");
    // CMD-009/AK9: Paiton ist nicht Standard-Ziel; der feste Modellname bleibt ohne Ziel
    let target = env.call("gateway.target", Value::Null).await.unwrap();
    assert!(target["target"].is_null(), "{target}");
    // eine eigene Vorlage als Standard-Ziel: das erste Preset daraus wird Ziel, ein zweites nicht
    let shipped = infvr_adapters::assets::TEMPLATES
        .iter()
        .find(|(file, _)| file.contains("paiton-qwen4-3bit"))
        .unwrap()
        .1;
    let own = shipped
        .replace(
            "id = \"paiton-qwen4-3bit\"",
            "id = \"paiton-ziel\"\ndefault_target = true",
        )
        .replace(
            "model_name = \"qwen4-35b-a3b-3bit\"",
            "model_name = \"qwen4-35b-a3b\"",
        );
    std::fs::create_dir_all(env.root.join("data/vorlagen")).unwrap();
    std::fs::write(env.root.join("data/vorlagen/paiton-ziel.toml"), own).unwrap();
    let first = env
        .call(
            "templates.preset",
            json!({ "template": "paiton-ziel", "installation": inst }),
        )
        .await
        .unwrap();
    assert!(
        first["notes"].to_string().contains("local-default"),
        "{first}"
    );
    let target = env.call("gateway.target", Value::Null).await.unwrap();
    assert_eq!(target["target"]["id"], first["preset"]["id"], "{target}");
    let second = env
        .call(
            "templates.preset",
            json!({ "template": "paiton-ziel", "installation": inst }),
        )
        .await
        .unwrap();
    assert!(
        !second["notes"].to_string().contains("local-default"),
        "{second}"
    );
    // CMD-009/AK10: der Modellname der Vorlage, beim zweiten Preset ein freier
    assert_eq!(first["preset"]["aliases"], json!(["qwen4-35b-a3b"]));
    let other = second["preset"]["aliases"][0].as_str().unwrap_or_default();
    assert!(
        !other.is_empty() && other != "qwen4-35b-a3b",
        "{}",
        second["preset"]
    );
    let target = env.call("gateway.target", Value::Null).await.unwrap();
    assert_eq!(
        target["target"]["id"], first["preset"]["id"],
        "gewähltes Ziel bleibt"
    );

    // CMD-009/AK3: zwei GPUs wie am Zielrechner (E-004): card1 und renderD128 an
    // 0000:03:00.0 mit Bildschirm, card0 und renderD129 an 0000:7b:00.0 ohne. Ohne Angabe
    // gilt die Karte der GPU mit dem ersten Render-Gerät, gefunden über /dev/dri/by-path.
    let dri = env.root.join("dev/dri");
    std::fs::write(dri.join("renderD129"), b"").unwrap();
    std::fs::create_dir_all(dri.join("by-path")).unwrap();
    for (name, to) in [
        ("pci-0000:03:00.0-card", "../card1"),
        ("pci-0000:03:00.0-render", "../renderD128"),
        ("pci-0000:7b:00.0-card", "../card0"),
        ("pci-0000:7b:00.0-render", "../renderD129"),
    ] {
        std::os::unix::fs::symlink(to, dri.join("by-path").join(name)).unwrap();
    }
    let hdmi = env.root.join("sys/class/drm/card0-HDMI-A-1");
    std::fs::create_dir_all(&hdmi).unwrap();
    std::fs::write(hdmi.join("status"), "disconnected\n").unwrap();
    let variants = shipped.replace(r#"id = "paiton-qwen4-3bit""#, "id = \"paiton-bildschirm\"")
        + "\n[[variants]]\nwhen = \"display_on_gpu\"\nvalues = { max-model-len = 4096 }\n\n[[variants]]\nwhen = \"gpu_headless\"\nvalues = { max-model-len = 8192 }\n";
    std::fs::write(
        env.root.join("data/vorlagen/paiton-bildschirm.toml"),
        variants,
    )
    .unwrap();
    let r = env
        .call(
            "templates.preset",
            json!({ "template": "paiton-bildschirm", "installation": inst }),
        )
        .await
        .unwrap();
    let decided = r["decided_by"].as_str().unwrap_or_default();
    assert!(
        decided.contains("card1") && decided.contains("renderD128"),
        "{r}"
    );
    assert_eq!(
        r["preset"]["settings"]["values"]["--max-model-len"], 4096,
        "{r}"
    );
    // ausdrücklich gewählte Karte geht vor
    let r = env
        .call(
            "templates.preset",
            json!({ "template": "paiton-bildschirm", "installation": inst, "card": "card0" }),
        )
        .await
        .unwrap();
    assert_eq!(
        r["preset"]["settings"]["values"]["--max-model-len"], 8192,
        "{r}"
    );
}

/// ENG-032/AK6: Wählt das Rezept die Marke des Images nach der Version, lädt der Bezug ohne
/// Angabe die neueste, und die Aktualisierung die dann neueste.
#[tokio::test]
async fn eng_032_ak6_neueste_version_des_images() {
    let env = Env::new("marke");
    env.setup().await;
    let recipe = |version: &str| {
        let text = format!(
            r#"format = 1
engine = "mock"
title = "Simulierte Engine"

[[variants]]
id = "bild"
title = "In Docker"
runtime = "container"
source = "Test"

[variants.container]
image = "example/mock:{{version}}"

[variants.latest]
run = ["echo", "v{version}"]
extract = {{ regex = "([0-9.]+)" }}
source = "Testabfrage"
"#
        );
        std::fs::create_dir_all(env.root.join("config/recipes")).unwrap();
        std::fs::write(env.root.join("config/recipes/mock.toml"), text).unwrap();
    };
    recipe("2.10.1");
    let v = env
        .call(
            "engines.install",
            json!({ "kind": "mock", "variant": "bild", "inputs": {} }),
        )
        .await
        .unwrap();
    let job: DownloadJob = serde_json::from_value(v).unwrap();
    assert!(
        job.command.ends_with("pull example/mock:2.10.1"),
        "{}",
        job.command
    );
    env.wait_state(&job.id, DownloadState::Done).await;
    let inst = env.call("engines.list", Value::Null).await.unwrap()[0].clone();
    assert_eq!(inst["container"]["image"], "example/mock:2.10.1");

    recipe("2.11.0");
    let v = env
        .call("engines.upgrade", json!({ "id": inst["id"] }))
        .await
        .unwrap();
    let job: DownloadJob = serde_json::from_value(v).unwrap();
    assert!(
        job.command.ends_with("pull example/mock:2.11.0"),
        "{}",
        job.command
    );
    env.wait_state(&job.id, DownloadState::Done).await;
}

/// START-003/AK6, AK7: Der Dienst liefert die Wege zu einer Engine geordnet; ohne erkannte GPU
/// ist genau die Variante ohne GPU empfohlen, und die Laufzeit des Rechners ist berücksichtigt.
#[tokio::test]
async fn start_003_ak6_ak7_wege_zu_einer_engine() {
    let env = Env::new("wege");
    env.setup().await;
    let r = env.call("setup.engines", Value::Null).await.unwrap();
    assert_eq!(r["gpus"], json!([]));
    let options = r["options"].as_array().unwrap();
    let recommended: Vec<String> = options
        .iter()
        .filter(|o| o["recommended"] == true)
        .map(|o| format!("{}/{}", o["kind"], o["variant"]).replace('"', ""))
        .collect();
    assert_eq!(recommended, ["vllm/cpu"]);
    let docker = options
        .iter()
        .find(|o| o["kind"] == "radiance" && o["variant"] == "docker")
        .unwrap();
    assert_eq!(docker["runtime"], "container");
    let names = docker["needs"].to_string();
    assert!(
        !names.contains("Docker"),
        "simulierte Laufzeit antwortet: {names}"
    );
}

/// DL-003/AK6: Ein laufender Server wird durch einen Auftrag weder beendet noch neu gestartet.
/// DL-007/AK4: Ein Modell, das das laufende Preset nutzt, wird nicht gelöscht.
#[tokio::test]
async fn dl_003_ak6_dl_007_ak4_laufender_server() {
    let env = Env::new("server");
    env.setup().await;
    env.set("step", "10");
    let a = env.start("modell-a").await;
    env.wait_state(&a.id, DownloadState::Done).await;

    let docker = env.root.join("docker");
    let pulled = std::process::Command::new(&docker)
        .args(["pull", "example/mock:1"])
        .output()
        .unwrap();
    assert!(pulled.status.success(), "{pulled:?}");
    let v = env
        .call(
            "engines.register",
            json!({
                "image": "example/mock:1",
                "name": "Mock im Container",
                "kind": "mock",
                "container_program": docker,
                "options": "",
            }),
        )
        .await
        .unwrap();
    let engine = serde_json::from_value(v["installation"]["id"].clone()).unwrap();
    let path = env.model("pub/repo-a/a.rad").display().to_string();
    let mut p = ServerPreset::new(uuid::Uuid::new_v4(), "Mit Modell A", engine);
    p.settings.model_ref = Some(path.clone());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    env.call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let before = env.wait_server(StateKind::Ready).await;

    let b = env.start("modell-b").await;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let s = env.status().await;
        assert_eq!(
            s.state.kind(),
            StateKind::Ready,
            "Server angetastet: {:?}",
            s.state
        );
        if env.job(&b.id).await.state == DownloadState::Done {
            break;
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let after = env.status().await;
    assert_eq!(
        serde_json::to_value(&before.state).unwrap(),
        serde_json::to_value(&after.state).unwrap(),
        "Server neu gestartet"
    );

    let e = env
        .call(
            "downloads.delete",
            json!({ "entry": "modell-a", "confirm": true }),
        )
        .await
        .unwrap_err();
    assert!(e.contains("nutzt der laufende Server"), "{e}");
    assert!(env.model("pub/repo-a/a.rad").is_file());
    env.call("stop", Value::Null).await.unwrap();
    env.wait_server(StateKind::Idle).await;
    env.call(
        "downloads.delete",
        json!({ "entry": "modell-a", "confirm": true }),
    )
    .await
    .unwrap();
}

/// MDL-018/AK3, AK4; DL-007/AK3: Downloads landen im abweichenden Ordner ihrer Engine, sonst im
/// Modellordner. Nach einem Wechsel bleibt ein geladenes Modell bekannt und löschbar; was der
/// Benutzer selbst dort liegen hat, wird nicht überschrieben.
#[tokio::test]
async fn mdl_018_ak3_ak4_ordner_und_downloads() {
    let env = Env::new("ordner");
    env.setup().await;
    env.set("mode", "ok");
    let a = env.start("modell-a").await;
    env.wait_state(&a.id, DownloadState::Done).await;
    assert!(env.model("pub/repo-a/a.rad").is_file());

    let (all, rad) = (env.root.join("alle"), env.root.join("nur-radiance"));
    std::fs::create_dir_all(all.join("pub/repo-b")).unwrap();
    std::fs::write(all.join("pub/repo-b/b.rad"), b"vom Benutzer").unwrap();
    let set = async |key: &str, value: Value| {
        env.call("settings.set", json!({ "key": key, "value": value }))
            .await
            .unwrap();
    };
    set("download_dir", json!(all)).await;
    // schon geladen, am alten Ort
    let view = env.state_of("modell-a").await;
    assert_eq!(view["state"]["kind"], "installed");
    assert_eq!(view["path"], json!(env.model("pub/repo-a/a.rad")));
    assert_eq!(view["owned"], true);
    // eigene Datei des Benutzers: vorhanden, aber nicht unsere
    let view = env.state_of("modell-b").await;
    assert_eq!(view["state"]["kind"], "installed");
    assert!(view.get("owned").is_none());
    let e = env
        .call(
            "downloads.start",
            json!({ "entry": "modell-b", "confirm": true }),
        )
        .await
        .unwrap_err();
    assert!(e.contains("liegt schon unter"), "{e}");

    set("engine_model_dirs", json!({ "radiance": rad })).await;
    std::fs::remove_file(all.join("pub/repo-b/b.rad")).unwrap();
    let b = env.start("modell-b").await;
    env.wait_state(&b.id, DownloadState::Done).await;
    assert!(rad.join("pub/repo-b/b.rad").is_file());

    // gelöscht wird am vermerkten Ort, nie eine gleichnamige Datei im neuen Ordner
    std::fs::create_dir_all(rad.join("pub/repo-a")).unwrap();
    std::fs::write(rad.join("pub/repo-a/a.rad"), b"vom Benutzer").unwrap();
    env.call(
        "downloads.delete",
        json!({ "entry": "modell-a", "confirm": true }),
    )
    .await
    .unwrap();
    assert!(!env.model("pub/repo-a/a.rad").exists());
    assert!(rad.join("pub/repo-a/a.rad").is_file());
}

/// Kleiner lokaler HTTP-Antwortgeber für Offline-Tests (DL-011, DL-012/AK3).
async fn local_http(
    routes: Vec<(String, String)>,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let hits_bg = hits.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let routes = routes.clone();
            let hits_bg = hits_bg.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                hits_bg.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let body = routes
                    .iter()
                    .find(|(prefix, _)| path.starts_with(prefix))
                    .map(|(_, b)| b.as_str());
                let resp = match body {
                    Some(b) => format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        b.len(),
                        b
                    ),
                    None => {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_string()
                    }
                };
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });
    (format!("http://{addr}"), hits)
}

/// DL-011/AK1, AK2, AK3, AK4: Fern-Aktualisierung über einstellbare Adresse, Ablehnung
/// ungültiger Listen, Schutz eigener Fassungen samt Zusammenführen, 24h-Opt-in-Sync und
/// Prüfung von Begleitdateien (`extra_files`).
#[tokio::test]
async fn dl_011_ak1_ak2_ak3_ak4_fernaktualisierung_und_begleitdateien() {
    let remote_toml = r#"
version = 99

[actions.hf_download]
tool = "hf"
run = ["download", "{repo}", "{file}", "--local-dir", "{target}"]

[[entries]]
id = "remote-muse"
group = "Für Radiance"
title = "Muse Fern-Test"
action = "hf_download"
repo = "Org/Muse-Test"
file = "muse.rad"
extra_files = ["muse15.jinja"]
source_url = "https://huggingface.co/Org/Muse-Test"
engine = "radiance"
tier = "empfohlen"
disk_bytes = 2048
vram_mib = 2048
why = "Über Fern-Aktualisierung geladen."
checked = ["repo", "file", "source_url", "engine", "disk_bytes"]
"#;
    let (base, hits) = local_http(vec![
        ("/good.toml".into(), remote_toml.into()),
        (
            "/bad.toml".into(),
            "version = 99\n[[entries]]\nid = \"x\"\naction = \"git_clone\"\n".into(),
        ),
    ])
    .await;
    let env = Env::new("remote-sync");
    env.call(
        "settings.set",
        json!({ "key": "recommendations_url", "value": format!("{base}/good.toml") }),
    )
    .await
    .unwrap();

    // AK3: ohne Zustimmung keine Netzverbindung bei sync_auto
    let auto = env
        .call("recommendations.sync_auto", Value::Null)
        .await
        .unwrap();
    assert_eq!(auto["synced"], false);
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 0);

    // AK1: ungültige Antwort wird abgewiesen, Stand bleibt mitgeliefert
    env.call(
        "settings.set",
        json!({ "key": "recommendations_url", "value": format!("{base}/bad.toml") }),
    )
    .await
    .unwrap();
    let err = env
        .call("recommendations.sync", Value::Null)
        .await
        .unwrap_err();
    assert!(err.contains("Eintrag „x“"), "{err}");
    assert_eq!(
        env.call("recommendations.list", Value::Null).await.unwrap()["origin"],
        "shipped"
    );

    // AK1, AK2: gültige Liste übernimmt origin = "remote", Version 99
    env.call(
        "settings.set",
        json!({ "key": "recommendations_url", "value": format!("{base}/good.toml") }),
    )
    .await
    .unwrap();
    let synced = env.call("recommendations.sync", Value::Null).await.unwrap();
    assert_eq!(synced["origin"], "remote");
    assert_eq!(synced["version"], 99);
    assert!(synced["synced_at"].as_u64().is_some());

    // AK4: Begleitdatei muse15.jinja zählt zur Vollständigkeit
    let dir = env.root.join("data/modelle/Org/Muse-Test");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("muse.rad"), b"rad").unwrap();
    assert_eq!(
        env.state_of("remote-muse").await["state"]["kind"],
        "not_installed"
    );
    std::fs::write(dir.join("muse15.jinja"), b"jinja").unwrap();
    assert_eq!(
        env.state_of("remote-muse").await["state"]["kind"],
        "installed"
    );

    // AK2: eigene Fassung bleibt vorrangig; curated_updates meldet neue Einträge; merge_curated ergänzt
    let own_text = env.list("").replace("version = 1", "version = 2");
    env.call("recommendations.save", json!({ "text": own_text }))
        .await
        .unwrap();
    let own = env.call("recommendations.list", Value::Null).await.unwrap();
    assert_eq!(own["origin"], "own");
    assert_eq!(own["curated_updates"], 1);
    let merged = env
        .call("recommendations.merge_curated", Value::Null)
        .await
        .unwrap();
    assert_eq!(merged["added"], 1);
    assert_eq!(merged["recommendations"]["version"], 99);
    assert!(
        merged["recommendations"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["entry"]["id"] == "remote-muse")
    );
    assert!(
        merged["recommendations"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["entry"]["id"] == "modell-a")
    );

    // AK3: nach Zustimmung ruft sync_auto genau einmal innerhalb von 24h ab
    let _ = std::fs::remove_file(env.root.join("data/recommendations-sync.json"));
    env.call(
        "settings.set",
        json!({ "key": "update_search", "value": "allowed" }),
    )
    .await
    .unwrap();
    let before = hits.load(std::sync::atomic::Ordering::SeqCst);
    let first = env
        .call("recommendations.sync_auto", Value::Null)
        .await
        .unwrap();
    assert_eq!(first["synced"], true);
    let after_first = hits.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(after_first, before + 1);
    let second = env
        .call("recommendations.sync_auto", Value::Null)
        .await
        .unwrap();
    assert_eq!(second["synced"], false);
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), after_first);
}

/// DL-012/AK1, AK2, AK3: Hugging-Face-Entdeckung und Ein-Klick-Übernahme gegen lokalen
/// Test-Server (`INFVR_HF_API_BASE`) ohne Internetverbindung.
#[tokio::test]
async fn dl_012_ak1_ak2_ak3_hf_entdecken_und_uebernehmen() {
    let models_json = r#"[
        {
            "id": "Community/Live-Test-Radiance",
            "likes": 42,
            "downloads": 300,
            "lastModified": "2026-12-21T06:00:00.000Z",
            "gated": false,
            "siblings": [
                { "rfilename": "README.md" },
                { "rfilename": "live-test-iq5r.rad" },
                { "rfilename": "live.jinja" }
            ]
        },
        {
            "id": "Community/Ignore-Me",
            "likes": 1,
            "downloads": 1,
            "siblings": [{ "rfilename": "weights.safetensors" }]
        }
    ]"#;
    let tree_json = r#"[
        { "path": "live-test-iq5r.rad", "size": 100, "lfs": { "size": 10737418240 } },
        { "path": "live.jinja", "size": 4096 }
    ]"#;
    let (base, _hits) = local_http(vec![
        (
            "/api/models/Community/Live-Test-Radiance/tree/main".into(),
            tree_json.into(),
        ),
        ("/api/models?".into(), models_json.into()),
    ])
    .await;
    // Test läuft isoliert mit lokalem Endpunkt (DL-012/AK3)
    unsafe {
        std::env::set_var("INFVR_HF_API_BASE", &base);
    }
    let env = Env::new("hf-discover");
    let found = env
        .call(
            "recommendations.discover",
            json!({ "query": "live", "sort": "likes", "limit": 10 }),
        )
        .await
        .unwrap();
    let items = found["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["repo"], "Community/Live-Test-Radiance");
    assert_eq!(items[0]["file"], "live-test-iq5r.rad");
    assert_eq!(items[0]["extra_files"], json!(["live.jinja"]));
    assert_eq!(items[0]["in_marketplace"], false);

    let imported = env
        .call(
            "recommendations.import_hf",
            json!({
                "repo": "Community/Live-Test-Radiance",
                "file": "live-test-iq5r.rad",
                "extra_files": ["live.jinja"]
            }),
        )
        .await
        .unwrap();
    assert_eq!(imported["entry"]["id"], "radiance-live-test-iq5r");
    assert_eq!(imported["entry"]["disk_bytes"], 10_737_418_240u64 + 4096);
    assert_eq!(imported["entry"]["extra_files"], json!(["live.jinja"]));
    assert_eq!(imported["recommendations"]["origin"], "own");

    let again = env
        .call(
            "recommendations.discover",
            json!({ "query": "live", "sort": "likes" }),
        )
        .await
        .unwrap();
    assert_eq!(again["items"][0]["in_marketplace"], true);
    unsafe {
        std::env::remove_var("INFVR_HF_API_BASE");
    }
}
