//! Bezug, Aktualisierung und Rezeptverwaltung über den Dienst (ENG-014, ENG-008, ENG-017).
//! Die Rezepte dieser Tests installieren die simulierte Engine mit gewöhnlichen Befehlen.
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
use infvr_daemon::client::{Client, ClientError};
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{ErrorKind, Event, JobState};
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
        let root = std::env::temp_dir().join(format!("infvr-inst-{}-{name}", std::process::id()));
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

    fn engines_dir(&self) -> PathBuf {
        self.root.join("data/engines")
    }

    async fn client(&mut self) -> Client {
        self.client_with_idle(3000).await
    }

    async fn client_with_idle(&mut self, idle_ms: u64) -> Client {
        let args: Vec<String> = [
            "--idle-timeout-ms",
            &idle_ms.to_string(),
            "--config-dir",
            &self.root.join("config").display().to_string(),
            "--cache-dir",
            &self.root.join("cache").display().to_string(),
            "--data-dir",
            &self.root.join("data").display().to_string(),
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

/// Rezept für die simulierte Engine; `extra` hängt weitere Varianten an.
fn mock_recipe(prereq_check: &str, extra: &str) -> String {
    let mock = mock_engine().display().to_string();
    format!(
        r#"format = 1
engine = "mock"
title = "Mock"

[[prerequisites]]
id = "werkzeug"
title = "Werkzeug"
check = ["{prereq_check}"]
needed_for = ["install"]

[[variants]]
id = "ok"
title = "Funktioniert"
source = "lokal (Test)"
program = "{{dir}}/bin/mock-engine"

[[variants.steps]]
title = "Verzeichnis anlegen"
run = ["mkdir", "-p", "{{dir}}/bin"]

[[variants.steps]]
title = "Programm kopieren"
run = ["cp", "{mock}", "{{dir}}/bin/mock-engine"]

[[variants.steps]]
title = "Abschluss"
run = ["echo", "fertig installiert"]

[[variants.update_steps]]
title = "Verzeichnis anlegen"
run = ["mkdir", "-p", "{{dir}}/bin"]

[[variants.update_steps]]
title = "Neue Version mit geändertem Schema"
run = ["sh", "-c", "printf '#!/bin/sh\nMOCK_SECTIONS=1 exec {mock} \"$@\"\n' > {{dir}}/bin/mock-engine && chmod +x {{dir}}/bin/mock-engine"]

[[variants]]
id = "kaputt"
title = "Scheitert"
source = "lokal (Test)"
program = "{{dir}}/x"

[[variants.steps]]
title = "Fehlschlag"
run = ["sh", "-c", "echo kaputt gegangen; exit 3"]

[[variants]]
id = "langsam"
title = "Dauert"
source = "lokal (Test)"
program = "{{dir}}/x"

[[variants.steps]]
title = "Warten"
run = ["sleep", "60"]
{extra}"#
    )
}

async fn save(c: &mut Client, kind: &str, text: &str) -> Result<Value, ClientError> {
    c.call("recipes.save", json!({ "kind": kind, "text": text }))
        .await
}

/// Wartet auf das Ende des Auftrags und sammelt seine Ausgabe.
async fn finish(c: &mut Client) -> (JobState, String) {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut output = String::new();
    while Instant::now() < deadline {
        match c.next_event(Duration::from_millis(500)).await {
            Some(Event::JobOutput { text }) => output.push_str(&text),
            Some(Event::Job { job: Some(job) }) if !job.running() => return (job.state, output),
            _ => {}
        }
    }
    panic!("Auftrag endet nicht; Ausgabe:\n{output}");
}

async fn install(c: &mut Client, variant: &str) -> Result<Value, ClientError> {
    c.call(
        "engines.install",
        json!({ "kind": "mock", "variant": variant }),
    )
    .await
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

/// PROC-012/AK3, ENG-014/AK3: Ein laufender Bezug gehört dem Dienst wie ein Server. Ohne
/// verbundene Oberfläche beendet sich der Dienst nicht, bevor der Auftrag geendet hat; die
/// wieder verbundene Oberfläche sieht denselben Dienst und das Ergebnis.
#[tokio::test]
async fn proc_012_ak3_laufender_bezug_haelt_den_dienst() {
    let mut env = Env::new("job-idle");
    let extra = r#"
[[variants]]
id = "gemaechlich"
title = "Dauert kurz"
source = "lokal (Test)"
program = "{dir}/bin/mock-engine"

[[variants.steps]]
title = "Warten"
run = ["sh", "-c", "mkdir -p {dir}/bin && sleep 1.5"]

[[variants.steps]]
title = "Programm kopieren"
run = ["cp", "MOCK", "{dir}/bin/mock-engine"]
"#
    .replace("MOCK", &mock_engine().display().to_string());
    let mut c = env.client_with_idle(300).await;
    let pid = c.welcome.daemon_pid;
    save(&mut c, "mock", &mock_recipe("true", &extra))
        .await
        .unwrap();
    install(&mut c, "gemaechlich").await.unwrap();
    drop(c);

    // weit über die Leerlauffrist hinaus; der Auftrag läuft noch
    tokio::time::sleep(Duration::from_millis(1_000)).await;
    let mut c = env.client_with_idle(300).await;
    assert_eq!(
        c.welcome.daemon_pid, pid,
        "der Dienst hat sich trotz laufendem Bezug beendet"
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let state = loop {
        let job = c.status().await.unwrap().job.expect("Auftrag ist bekannt");
        if !job.running() {
            break job.state;
        }
        assert!(Instant::now() < deadline, "Auftrag endet nicht");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(matches!(state, JobState::Succeeded { .. }), "{state:?}");
}

/// ENG-014/AK2: Fehlt eine Voraussetzung, startet der Bezug nicht.
#[tokio::test]
async fn eng_014_ak2_voraussetzungen_vor_dem_bezug() {
    let mut env = Env::new("prereq");
    let mut c = env.client().await;
    save(&mut c, "mock", &mock_recipe("gibt-es-nicht-xyz", ""))
        .await
        .unwrap();
    let err = install(&mut c, "ok").await.unwrap_err();
    assert!(
        matches!(&err, ClientError::Remote(e) if e.kind == ErrorKind::NotAllowed && e.message.contains("Werkzeug")),
        "{err}"
    );
    assert!(c.status().await.unwrap().job.is_none(), "kein Auftrag");
    assert!(subdirs(&env.engines_dir()).is_empty());
}

/// ENG-014/AK3: Die Ausgabe erscheint wie bei einem Server. ENG-014/AK4: Danach ist die
/// Installation geprüft und registriert, ohne Pfadangabe. ENG-014/AK5: eigenes
/// Unterverzeichnis, vollständig entfernbar, ohne anderes zu berühren.
#[tokio::test]
async fn eng_014_ak3_ak4_ak5_bezug_registrieren_entfernen() {
    let mut env = Env::new("ok");
    let mut c = env.client().await;
    save(&mut c, "mock", &mock_recipe("true", ""))
        .await
        .unwrap();
    c.attach().await.unwrap();
    let view: Value = install(&mut c, "ok").await.unwrap();
    assert_eq!(view["kind"], "install");
    let (state, output) = finish(&mut c).await;
    let JobState::Succeeded { installation_id } = state else {
        panic!("{state:?}\n{output}");
    };
    assert!(output.contains("fertig installiert"), "{output}");
    assert!(
        output.contains("Schritt 2/3: Programm kopieren"),
        "{output}"
    );

    let list: Value = c.call("engines.list", Value::Null).await.unwrap();
    let inst = list
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == installation_id.as_str())
        .unwrap()
        .clone();
    assert_eq!(inst["origin"]["kind"], "managed");
    assert_eq!(inst["origin"]["variant"], "ok");
    let dir = PathBuf::from(inst["origin"]["dir"].as_str().unwrap());
    assert!(dir.starts_with(env.engines_dir()), "{}", dir.display());
    assert!(
        inst["program"]
            .as_str()
            .unwrap()
            .starts_with(dir.to_str().unwrap())
    );
    assert_eq!(inst["detected_version"], "1.0.0", "geprüft");
    // Snapshot für eine wieder verbundene Oberfläche enthält Auftrag und Ausgabe.
    let snap = c.status().await.unwrap();
    assert!(snap.job.is_some());
    assert!(
        snap.job_lines
            .iter()
            .any(|l| l.contains("fertig installiert"))
    );

    // Ein Nachbar im selben Ort bleibt beim Entfernen unberührt.
    let neighbour = env.engines_dir().join("fremd");
    std::fs::create_dir_all(&neighbour).unwrap();
    let removed: Value = c
        .call("engines.remove", json!({ "id": installation_id }))
        .await
        .unwrap();
    assert_eq!(removed, true);
    assert!(!dir.exists(), "Verzeichnis entfernt");
    assert!(neighbour.exists(), "Nachbar unberührt");
}

/// ENG-014/AK3: Ein Abbruch beendet den Schritt und hinterlässt keine nutzbare
/// Installation.
#[tokio::test]
async fn eng_014_ak3_abbruch() {
    let mut env = Env::new("cancel");
    let mut c = env.client().await;
    save(&mut c, "mock", &mock_recipe("true", ""))
        .await
        .unwrap();
    c.attach().await.unwrap();
    install(&mut c, "langsam").await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(Event::Job { job: Some(job) }) = c.next_event(Duration::from_millis(500)).await
            && matches!(job.state, JobState::Running { step: 1, .. })
        {
            break;
        }
        assert!(Instant::now() < deadline, "Schritt 1 startet nicht");
    }
    let started = Instant::now();
    let _: Value = c.call("jobs.cancel", Value::Null).await.unwrap();
    let (state, _) = finish(&mut c).await;
    assert_eq!(state, JobState::Cancelled);
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "sleep wurde beendet"
    );
    assert!(
        subdirs(&env.engines_dir()).is_empty(),
        "kein Verzeichnis übrig"
    );
    let list: Value = c.call("engines.list", Value::Null).await.unwrap();
    assert_eq!(list, json!([]), "nichts registriert");
    let err = c
        .call::<Value>("jobs.cancel", Value::Null)
        .await
        .unwrap_err();
    assert!(matches!(err, ClientError::Remote(ref e) if e.kind == ErrorKind::NotAllowed));
}

/// ENG-014/AK7: Scheitert ein Schritt, zeigt der Auftrag ihn und seine Ausgabe; manuelles
/// Registrieren bleibt möglich.
#[tokio::test]
async fn eng_014_ak7_fehlschlag_und_rueckfall() {
    let mut env = Env::new("fail");
    let mut c = env.client().await;
    save(&mut c, "mock", &mock_recipe("true", ""))
        .await
        .unwrap();
    c.attach().await.unwrap();
    install(&mut c, "kaputt").await.unwrap();
    let (state, output) = finish(&mut c).await;
    let JobState::Failed { message } = state else {
        panic!("{state:?}");
    };
    assert!(
        message.contains("Schritt 1") && message.contains("Fehlschlag"),
        "{message}"
    );
    assert!(message.contains("Exit-Code 3"), "{message}");
    assert!(output.contains("kaputt gegangen"), "{output}");
    assert!(subdirs(&env.engines_dir()).is_empty());
    let reg: Value = c
        .call(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Selbst installiert" }),
        )
        .await
        .unwrap();
    assert_eq!(reg["installation"]["origin"]["kind"], "external");
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// ENG-008/AK1, AK3: Die Aktualisierung läuft nach Rezept mit Ausgabe, stellt dieselbe
/// Installation auf das neue Verzeichnis um und meldet Änderungen am Schema (ENG-007).
/// ENG-008/AK2: nicht, solange ein Server dieser Installation läuft.
#[tokio::test]
async fn eng_008_ak1_ak2_ak3_aktualisierung() {
    let mut env = Env::new("upgrade");
    let mut c = env.client().await;
    save(&mut c, "mock", &mock_recipe("true", ""))
        .await
        .unwrap();
    c.attach().await.unwrap();
    install(&mut c, "ok").await.unwrap();
    let (JobState::Succeeded { installation_id }, _) = finish(&mut c).await else {
        panic!("Bezug gescheitert");
    };
    let id: Uuid = installation_id.parse().unwrap();
    let before: Value = c
        .call("engines.schema", json!({ "id": id, "refresh": false }))
        .await
        .unwrap();
    let old_dir = PathBuf::from(
        c.call::<Value>("engines.list", Value::Null).await.unwrap()[0]["origin"]["dir"]
            .as_str()
            .unwrap(),
    );

    // AK2: mit laufendem Server abgelehnt
    let mut p = ServerPreset::new(Uuid::new_v4(), "Läuft", id);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let err = c
        .call::<Value>("engines.upgrade", json!({ "id": id }))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ClientError::Remote(e) if e.kind == ErrorKind::NotAllowed && e.message.contains("Server")),
        "{err}"
    );
    c.stop().await.unwrap();

    let _: Value = c
        .call("engines.upgrade", json!({ "id": id }))
        .await
        .unwrap();
    let (state, output) = finish(&mut c).await;
    assert!(
        matches!(state, JobState::Succeeded { .. }),
        "{state:?}\n{output}"
    );
    assert!(output.contains("Neue Version"), "{output}");
    let list: Value = c.call("engines.list", Value::Null).await.unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1, "dieselbe Installation");
    let new_dir = PathBuf::from(list[0]["origin"]["dir"].as_str().unwrap());
    assert_ne!(new_dir, old_dir);
    assert!(!old_dir.exists(), "altes Verzeichnis entfernt");
    let after: Value = c
        .call("engines.schema", json!({ "id": id, "refresh": false }))
        .await
        .unwrap();
    assert!(before["changes"].is_null());
    assert!(!after["changes"].is_null(), "Änderungen am Schema: {after}");
}

/// ENG-008/AK4: Scheitert die Aktualisierung, bleibt die bisherige Installation nutzbar.
/// ENG-008/AK5: Ohne Aktion des Benutzers läuft kein Auftrag.
#[tokio::test]
async fn eng_008_ak4_ak5_scheitern_ohne_schaden() {
    let mut env = Env::new("upgrade-fail");
    let mut c = env.client().await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(
        c.status().await.unwrap().job.is_none(),
        "nichts selbsttätig"
    );
    save(&mut c, "mock", &mock_recipe("true", ""))
        .await
        .unwrap();
    c.attach().await.unwrap();
    install(&mut c, "ok").await.unwrap();
    let (JobState::Succeeded { installation_id }, _) = finish(&mut c).await else {
        panic!("Bezug gescheitert");
    };
    let before: Value = c.call("engines.list", Value::Null).await.unwrap();
    // Aktualisierungsschritt, der scheitert
    let broken = mock_recipe("true", "").replace(
        "title = \"Neue Version mit geändertem Schema\"\nrun = [\"sh\", \"-c\"",
        "title = \"Neue Version mit geändertem Schema\"\nrun = [\"false\", \"-c\"",
    );
    save(&mut c, "mock", &broken).await.unwrap();
    let _: Value = c
        .call("engines.upgrade", json!({ "id": installation_id }))
        .await
        .unwrap();
    let (state, _) = finish(&mut c).await;
    assert!(matches!(state, JobState::Failed { .. }), "{state:?}");
    let after: Value = c.call("engines.list", Value::Null).await.unwrap();
    assert_eq!(after, before, "Installation unverändert");
    let dir = PathBuf::from(after[0]["origin"]["dir"].as_str().unwrap());
    assert!(dir.join("bin/mock-engine").exists(), "weiter nutzbar");
    assert_eq!(
        subdirs(&env.engines_dir()).len(),
        1,
        "neues Verzeichnis entfernt"
    );
}

/// ENG-017/AK1, AK3, AK5, AK6 an der mitgelieferten vLLM-Vorlage: sichtbar, duplizierbar,
/// zurücksetzbar; die Vorschau zeigt die Schritte wie ausgeführt; Änderungen an der Datei
/// gelten beim nächsten Öffnen.
#[tokio::test]
async fn eng_017_ak1_ak3_ak5_ak6_vorlage_verwalten() {
    let mut env = Env::new("recipes");
    let mut c = env.client().await;
    let doc: Value = c
        .call("recipes.get", json!({ "kind": "vllm" }))
        .await
        .unwrap();
    assert_eq!(doc["customized"], false);
    assert_eq!(doc["has_template"], true);
    let variants: Vec<&str> = doc["recipe"]["variants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap())
        .collect();
    assert_eq!(variants, ["cuda", "rocm", "cpu"]);
    assert!(doc["recipe"]["prerequisites"][1]["hints"]["default"].is_string());

    let preview: Value = c
        .call(
            "engines.install.preview",
            json!({ "kind": "vllm", "variant": "rocm" }),
        )
        .await
        .unwrap();
    let step = &preview["plan"]["steps"][1];
    assert!(
        step["line"]
            .as_str()
            .unwrap()
            .contains("https://wheels.vllm.ai/rocm/")
    );
    assert!(
        step["line"]
            .as_str()
            .unwrap()
            .contains(env.engines_dir().to_str().unwrap())
    );
    assert_eq!(preview["customized"], false);
    assert_eq!(
        preview["prerequisites"][0]["id"], "uv",
        "nur Voraussetzungen des Bezugs"
    );

    let dup: Value = c
        .call(
            "recipes.duplicate_variant",
            json!({ "kind": "vllm", "variant": "cuda", "id": "cuda-nightly" }),
        )
        .await
        .unwrap();
    assert_eq!(dup["customized"], true);
    assert_eq!(
        dup["recipe"]["variants"][3]["title"],
        "NVIDIA (CUDA) (Kopie)"
    );
    let preview: Value = c
        .call(
            "engines.install.preview",
            json!({ "kind": "vllm", "variant": "cuda-nightly" }),
        )
        .await
        .unwrap();
    assert_eq!(preview["customized"], true, "als angepasst gekennzeichnet");

    // AK6: Änderung außerhalb der Oberfläche
    let file = env.root.join("config/recipes/vllm.toml");
    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace("(Kopie)", "(von Hand)");
    std::fs::write(&file, text).unwrap();
    let doc: Value = c
        .call("recipes.get", json!({ "kind": "vllm" }))
        .await
        .unwrap();
    assert_eq!(
        doc["recipe"]["variants"][3]["title"],
        "NVIDIA (CUDA) (von Hand)"
    );

    let reset: Value = c
        .call("recipes.reset", json!({ "kind": "vllm" }))
        .await
        .unwrap();
    assert_eq!(reset["customized"], false);
    assert_eq!(reset["recipe"]["variants"].as_array().unwrap().len(), 3);
    assert!(!file.exists());
}

/// ENG-017/AK2: Gespeicherte Änderungen gelten für den nächsten Bezug. ENG-017/AK4: Ein
/// ungültiges Rezept wird nicht gespeichert, die Meldung nennt die Stelle.
#[tokio::test]
async fn eng_017_ak2_ak4_speichern_und_ablehnen() {
    let mut env = Env::new("save");
    let mut c = env.client().await;
    let changed = mock_recipe("true", "").replace("fertig installiert", "neue Fassung");
    save(&mut c, "mock", &changed).await.unwrap();
    let preview: Value = c
        .call(
            "engines.install.preview",
            json!({ "kind": "mock", "variant": "ok" }),
        )
        .await
        .unwrap();
    assert_eq!(preview["plan"]["steps"][2]["line"], "echo 'neue Fassung'");

    let invalid = changed.replace("program = \"{dir}/x\"", "program = \"/usr/bin/x\"");
    let err = save(&mut c, "mock", &invalid)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("Variante \"kaputt\""), "{err}");
    let err = save(
        &mut c,
        "mock",
        "format = 1\nengine = \"vllm\"\ntitle = \"X\"\n",
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(err.contains("erwartet \"mock\""), "{err}");
    let doc: Value = c
        .call("recipes.get", json!({ "kind": "mock" }))
        .await
        .unwrap();
    assert!(
        doc["text"].as_str().unwrap().contains("neue Fassung"),
        "unverändert"
    );
}
