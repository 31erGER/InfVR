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
    assert!(
        message.contains("Exit-Code 3: ") && message.contains("kaputt gegangen"),
        "{message}"
    );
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
    // ENG-021/AK1: Die bisherige Version bleibt als Vorversion vorhanden.
    assert!(old_dir.exists(), "die bisherige Version bleibt vorgehalten");
    assert_eq!(
        list[0]["origin"]["previous"]["dir"],
        old_dir.display().to_string()
    );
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

// ---------------------------------------------------------------------------------------
// Phase 6: Suche nach Updates, Vorversion, bestimmte Version (ENG-018 bis ENG-022, ENG-024)
// ---------------------------------------------------------------------------------------

/// Rezept mit Versionsabfrage und Versionsplatzhalter für die simulierte Engine. Die
/// „neueste Version“ steht in einer Datei des Tests; jede Abfrage wird gezählt. Version 2
/// bringt ein geändertes Schema mit, Version 9 gibt es nicht.
fn versioned_recipe(env: &Env) -> String {
    r#"format = 1
engine = "mock"
title = "Mock"

[[variants]]
id = "v"
title = "Mit Version"
source = "lokal (Test)"
program = "{dir}/bin/mock-engine"

[variants.latest]
run = ["sh", "-c", "echo x >> ZAEHLER; cat NEUESTE"]
extract = { json = "info.version" }
source = "Testindex (lokal)"
changes = "https://example.invalid/aenderungen"

[[variants.steps]]
title = "Verzeichnis anlegen"
run = ["mkdir", "-p", "{dir}/bin"]

[[variants.steps]]
title = "Version einrichten"
run = ["sh", "-c", """
case {version} in 9.*) echo 'Version {version} gibt es nicht'; exit 4;; esac
extra=''; case {version} in 2.*) extra='MOCK_SECTIONS=1 ';; esac
printf '#!/bin/sh\\n%sMOCK_VERSION={version} exec MOCK "$@"\\n' "$extra" > {dir}/bin/mock-engine
dd if=/dev/zero of={dir}/ballast bs=1024 count=64 2>/dev/null
chmod +x {dir}/bin/mock-engine
"""]

[[variants]]
id = "fest"
title = "Ohne Versionswahl"
source = "lokal (Test)"
program = "{dir}/bin/mock-engine"

[[variants.steps]]
title = "Verzeichnis anlegen"
run = ["mkdir", "-p", "{dir}/bin"]

[[variants.steps]]
title = "Programm kopieren"
run = ["cp", "MOCK", "{dir}/bin/mock-engine"]
"#
    .replace("MOCK\"", &format!("{}\"", mock_engine().display()))
    .replace("exec MOCK ", &format!("exec {} ", mock_engine().display()))
    .replace("ZAEHLER", &env.root.join("abfragen").display().to_string())
    .replace(
        "NEUESTE",
        &env.root.join("neueste.json").display().to_string(),
    )
}

fn set_latest(env: &Env, version: &str) {
    std::fs::create_dir_all(&env.root).unwrap();
    std::fs::write(
        env.root.join("neueste.json"),
        format!(r#"{{"info":{{"version":"{version}"}}}}"#),
    )
    .unwrap();
}

/// Wie oft die Versionsabfrage des Rezepts gelaufen ist.
fn lookups(env: &Env) -> usize {
    std::fs::read_to_string(env.root.join("abfragen"))
        .map(|t| t.lines().count())
        .unwrap_or(0)
}

async fn install_version(c: &mut Client, variant: &str, version: Option<&str>) -> Uuid {
    c.attach().await.unwrap();
    let _: Value = c
        .call(
            "engines.install",
            json!({ "kind": "mock", "variant": variant, "version": version }),
        )
        .await
        .unwrap();
    let (state, output) = finish(c).await;
    let JobState::Succeeded { installation_id } = state else {
        panic!("Bezug gescheitert: {state:?}\n{output}");
    };
    installation_id.parse().unwrap()
}

async fn engine(c: &mut Client, id: Uuid) -> Value {
    let list: Value = c.call("engines.list", Value::Null).await.unwrap();
    list.as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id.to_string())
        .cloned()
        .unwrap_or_else(|| panic!("Installation {id} fehlt in {list}"))
}

fn update_of(list: &Value, id: Uuid) -> Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|u| u["installation_id"] == id.to_string())
        .cloned()
        .unwrap_or_else(|| panic!("kein Eintrag für {id} in {list}"))
}

/// ENG-019/AK1: „Nach Updates suchen“ fragt für jede Installation mit Angaben im Rezept.
/// ENG-018/AK2: Nur eine höhere Version ist ein Update. ENG-018/AK3: Scheitert die
/// Abfrage oder liefert sie nichts Lesbares, bleibt der letzte Stand, der Fehler ist
/// einsehbar und sonst ist nichts beeinträchtigt. ENG-022/AK1: Ohne Angabe wird die
/// neueste Version bezogen. ENG-020/AK1 (Dienst): installierte und verfügbare Version,
/// Zeitpunkt der letzten erfolgreichen Suche und Verweis auf die Änderungen.
#[tokio::test]
async fn eng_018_ak2_ak3_eng_019_ak1_suche_auf_knopfdruck() {
    let mut env = Env::new("suche");
    let mut c = env.client().await;
    save(&mut c, "mock", &versioned_recipe(&env)).await.unwrap();
    set_latest(&env, "1.5.0");
    let id = install_version(&mut c, "v", None).await;
    assert_eq!(
        engine(&mut c, id).await["detected_version"],
        "1.5.0",
        "ENG-022/AK1"
    );

    // vor der ersten Suche: nichts bekannt, aber gesagt, woher die Auskunft käme
    let known: Value = c.call("engines.updates.list", Value::Null).await.unwrap();
    let u = update_of(&known, id);
    assert_eq!(u["installed"], "1.5.0");
    assert!(u["available"].is_null() && u["checked_at"].is_null(), "{u}");
    assert_eq!(u["searchable"], true);
    assert_eq!(u["source"], "Testindex (lokal)");
    assert_eq!(u["changes"], "https://example.invalid/aenderungen");

    let before = lookups(&env);
    let found: Value = c.call("engines.updates.check", Value::Null).await.unwrap();
    assert_eq!(lookups(&env), before + 1, "AK1: es wurde gesucht");
    let u = update_of(&found, id);
    assert_eq!(u["available"], "1.5.0");
    assert_eq!(u["update_available"], false, "AK2: gleiche Version");
    assert!(u["checked_at"].is_string(), "{u}");
    assert!(u["error"].is_null(), "{u}");

    set_latest(&env, "2.0.0");
    let found: Value = c.call("engines.updates.check", Value::Null).await.unwrap();
    let u = update_of(&found, id);
    assert_eq!(u["available"], "2.0.0");
    assert_eq!(u["update_available"], true, "AK2: höhere Version");
    let checked = u["checked_at"].clone();

    set_latest(&env, "1.0.0");
    let found: Value = c.call("engines.updates.check", Value::Null).await.unwrap();
    assert_eq!(
        update_of(&found, id)["update_available"],
        false,
        "AK2: niedrigere Version"
    );
    set_latest(&env, "2.0.0");
    let _: Value = c.call("engines.updates.check", Value::Null).await.unwrap();

    // AK3: Unlesbares – der letzte bekannte Stand bleibt, der Fehler ist einsehbar
    std::fs::write(env.root.join("neueste.json"), "<html>Wartung</html>").unwrap();
    let found: Value = c.call("engines.updates.check", Value::Null).await.unwrap();
    let u = update_of(&found, id);
    assert_eq!(u["available"], "2.0.0", "letzter Stand bleibt");
    assert_eq!(u["update_available"], true);
    assert!(u["error"].as_str().unwrap().contains("JSON"), "{u}");
    assert!(u["checked_at"].is_string());
    let _ = checked;
    // AK3: Der Befehl scheitert (kein Netz sieht für das Produkt genauso aus)
    std::fs::remove_file(env.root.join("neueste.json")).unwrap();
    let found: Value = c.call("engines.updates.check", Value::Null).await.unwrap();
    let u = update_of(&found, id);
    assert_eq!(u["available"], "2.0.0");
    assert!(u["error"].as_str().unwrap().contains("Exit-Code"), "{u}");
    // nichts anderes ist beeinträchtigt
    let schema: Value = c
        .call("engines.schema", json!({ "id": id, "refresh": false }))
        .await
        .unwrap();
    assert!(schema["schema"]["sections"].is_array(), "{schema}");
    // der Stand überdauert die Suche und ist ohne neue Abfrage abrufbar
    let before = lookups(&env);
    let known: Value = c.call("engines.updates.list", Value::Null).await.unwrap();
    assert_eq!(update_of(&known, id)["available"], "2.0.0");
    assert_eq!(lookups(&env), before, "Anzeigen fragt nicht");
}

/// ENG-018/AK4: Ohne Angaben im Rezept wird für die Variante nicht gesucht, und der
/// Dienst sagt das. ENG-020/AK4: Eine außerhalb des Produkts installierte Engine wird
/// nicht über das Produkt aktualisiert; die Auskunft über Versionen gibt es trotzdem.
#[tokio::test]
async fn eng_018_ak4_eng_020_ak4_ohne_angaben_und_selbst_installiert() {
    let mut env = Env::new("ohne");
    let mut c = env.client().await;
    save(&mut c, "mock", &versioned_recipe(&env)).await.unwrap();
    set_latest(&env, "3.0.0");
    let fest = install_version(&mut c, "fest", None).await;
    let own: Value = c
        .call(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Selbst installiert", "kind": "mock" }),
        )
        .await
        .unwrap();
    let own: Uuid = own["installation"]["id"].as_str().unwrap().parse().unwrap();

    let before = lookups(&env);
    let found: Value = c.call("engines.updates.check", Value::Null).await.unwrap();
    let f = update_of(&found, fest);
    assert_eq!(f["searchable"], false, "AK4: {f}");
    assert!(f["available"].is_null());
    assert_eq!(f["managed"], true);
    let o = update_of(&found, own);
    assert_eq!(o["managed"], false);
    assert_eq!(o["searchable"], true);
    assert_eq!(o["available"], "3.0.0");
    assert_eq!(o["update_available"], true, "1.0.0 installiert");
    assert_eq!(
        lookups(&env),
        before + 1,
        "eine Abfrage je Quelle, keine für Varianten ohne Angaben"
    );
    let err = c
        .call::<Value>("engines.upgrade", json!({ "id": own }))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ClientError::Remote(e) if e.kind == ErrorKind::NotAllowed && e.message.contains("selbst")),
        "{err}"
    );
}

/// ENG-019/AK2: Ohne Antwort gilt Nein; die Stellen, die abgefragt würden, sind
/// abrufbar. ENG-019/AK3: Ohne Zustimmung gibt es ohne Knopfdruck keine Abfrage.
/// ENG-019/AK4: Mit Zustimmung wird beim Öffnen der Oberfläche gesucht, höchstens einmal
/// in 24 Stunden. ENG-019/AK5: Ohne verbundene Oberfläche wird nicht gesucht.
/// ENG-019/AK6: Die Entscheidung steht in den Einstellungen und ist umstellbar.
/// ENG-019/AK7, ENG-008/AK5: Installiert oder aktualisiert wird nie selbsttätig.
/// DIST-005/AK2: selbsttätige Suche nur nach Zustimmung.
#[tokio::test]
async fn eng_019_ak2_bis_ak7_selbsttaetig_nur_nach_zustimmung() {
    let mut env = Env::new("zustimmung");
    let mut c = env.client().await;
    save(&mut c, "mock", &versioned_recipe(&env)).await.unwrap();
    set_latest(&env, "1.0.0");
    let id = install_version(&mut c, "v", None).await;
    set_latest(&env, "2.0.0");
    let start = lookups(&env);

    let settings: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(
        settings["settings"]["update_search"], "unasked",
        "AK2: noch nicht gefragt"
    );
    let sources: Value = c
        .call("engines.updates.sources", Value::Null)
        .await
        .unwrap();
    assert!(
        sources
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["source"] == "Testindex (lokal)" && s["installed"] == true),
        "AK2: {sources}"
    );

    // AK3: ohne Antwort und nach einem Nein keine Abfrage beim Öffnen
    let auto: Value = c.call("engines.updates.auto", Value::Null).await.unwrap();
    assert_eq!(auto["searched"], false);
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "update_search", "value": "denied" }),
        )
        .await
        .unwrap();
    let auto: Value = c.call("engines.updates.auto", Value::Null).await.unwrap();
    assert_eq!(auto["searched"], false);
    assert_eq!(lookups(&env), start, "AK3: keine Abfrage ohne Zustimmung");

    // AK6: umstellbar und sichtbar
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "update_search", "value": "allowed" }),
        )
        .await
        .unwrap();
    let settings: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(settings["settings"]["update_search"], "allowed");

    // AK5: Das Umstellen allein und ein Dienst ohne Oberfläche suchen nicht.
    drop(c);
    tokio::time::sleep(Duration::from_millis(1_200)).await;
    assert_eq!(lookups(&env), start, "AK5: ohne Oberfläche keine Abfrage");
    let mut c = env.client().await;

    // AK4: beim Öffnen genau einmal, dann 24 Stunden nicht
    let auto: Value = c.call("engines.updates.auto", Value::Null).await.unwrap();
    assert_eq!(auto["searched"], true);
    assert_eq!(update_of(&auto["updates"], id)["update_available"], true);
    assert_eq!(lookups(&env), start + 1);
    let auto: Value = c.call("engines.updates.auto", Value::Null).await.unwrap();
    assert_eq!(auto["searched"], false, "höchstens einmal in 24 Stunden");
    assert_eq!(
        update_of(&auto["updates"], id)["update_available"],
        true,
        "der bekannte Stand wird trotzdem gezeigt"
    );
    assert_eq!(lookups(&env), start + 1);

    // nach mehr als 24 Stunden wieder
    let state_file = env.root.join("cache/updates.json");
    let mut state: Value =
        serde_json::from_str(&std::fs::read_to_string(&state_file).unwrap()).unwrap();
    let last = state["last_auto"].as_u64().unwrap();
    state["last_auto"] = json!(last - 25 * 3600);
    std::fs::write(&state_file, state.to_string()).unwrap();
    let auto: Value = c.call("engines.updates.auto", Value::Null).await.unwrap();
    assert_eq!(auto["searched"], true);
    assert_eq!(lookups(&env), start + 2);

    // AK7: Es liegt ein Update vor, aber nichts wurde installiert oder gestartet.
    assert!(c.status().await.unwrap().job.is_none_or(|j| !j.running()));
    assert_eq!(engine(&mut c, id).await["detected_version"], "1.0.0");
    assert_eq!(subdirs(&env.engines_dir()).len(), 1);
}

/// ENG-021/AK1: Nach der Aktualisierung ist die vorherige Version weiter vorhanden, mit
/// Versionsnummer und Platzbedarf. ENG-021/AK2: Zurückgehen stellt um; Kennung, Name und
/// Presets bleiben. ENG-021/AK3: Danach greift der Abgleich des Schemas. ENG-021/AK4:
/// höchstens eine Vorversion. ENG-021/AK5: Entfernen gibt den Platz frei und lässt die
/// aktuelle Version unberührt.
#[tokio::test]
async fn eng_021_ak1_bis_ak5_vorversion() {
    let mut env = Env::new("vorversion");
    let mut c = env.client().await;
    save(&mut c, "mock", &versioned_recipe(&env)).await.unwrap();
    set_latest(&env, "1.0.0");
    let id = install_version(&mut c, "v", None).await;
    let first = engine(&mut c, id).await;
    assert!(first["origin"]["previous"].is_null());
    let mut preset = ServerPreset::new(Uuid::new_v4(), "Bleibt", id);
    preset.settings.model_ref = Some("org/model".into());
    let _: Value = c
        .call("presets.save", json!({ "preset": preset }))
        .await
        .unwrap();
    let _: Value = c
        .call("engines.schema", json!({ "id": id, "refresh": false }))
        .await
        .unwrap();

    set_latest(&env, "2.0.0");
    let _: Value = c
        .call("engines.upgrade", json!({ "id": id }))
        .await
        .unwrap();
    let (state, output) = finish(&mut c).await;
    assert!(
        matches!(state, JobState::Succeeded { .. }),
        "{state:?}\n{output}"
    );
    let second = engine(&mut c, id).await;
    assert_eq!(second["detected_version"], "2.0.0");
    let previous = &second["origin"]["previous"];
    assert_eq!(previous["version"], "1.0.0", "AK1: {second}");
    assert!(
        previous["size_bytes"].as_u64().unwrap() >= 64 * 1024,
        "AK1: Platzbedarf {previous}"
    );
    assert_eq!(previous["dir"], first["origin"]["dir"]);
    assert!(Path::new(previous["dir"].as_str().unwrap()).exists());
    let _: Value = c
        .call("engines.schema", json!({ "id": id, "refresh": false }))
        .await
        .unwrap();

    // AK2: zurück – dieselbe Installation mit der alten Version
    let back: Value = c
        .call("engines.rollback", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(back["id"], id.to_string());
    assert_eq!(back["name"], first["name"]);
    assert_eq!(back["detected_version"], "1.0.0");
    assert_eq!(back["program"], first["program"]);
    assert_eq!(back["origin"]["dir"], first["origin"]["dir"]);
    assert_eq!(back["origin"]["previous"]["version"], "2.0.0");
    let presets: Value = c.call("presets.list", Value::Null).await.unwrap();
    assert!(
        presets.to_string().contains("Bleibt"),
        "AK2: Presets bleiben: {presets}"
    );
    // AK3: Abgleich des Schemas wie nach einer Aktualisierung
    let schema: Value = c
        .call("engines.schema", json!({ "id": id, "refresh": false }))
        .await
        .unwrap();
    assert!(!schema["changes"].is_null(), "AK3: {schema}");

    // wieder vor, dann die nächste Aktualisierung: Sie löst die Vorversion ab (AK4).
    let forth: Value = c
        .call("engines.rollback", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(forth["detected_version"], "2.0.0");
    assert_eq!(forth["origin"]["previous"]["version"], "1.0.0");
    set_latest(&env, "3.0.0");
    let _: Value = c
        .call("engines.upgrade", json!({ "id": id }))
        .await
        .unwrap();
    let (state, output) = finish(&mut c).await;
    assert!(
        matches!(state, JobState::Succeeded { .. }),
        "{state:?}\n{output}"
    );
    let third = engine(&mut c, id).await;
    assert_eq!(third["detected_version"], "3.0.0");
    assert_eq!(third["origin"]["previous"]["version"], "2.0.0");
    assert!(
        !Path::new(first["origin"]["dir"].as_str().unwrap()).exists(),
        "AK4: die abgelöste Vorversion ist entfernt"
    );
    assert_eq!(subdirs(&env.engines_dir()).len(), 2, "AK4");

    // AK5: Vorversion entfernen
    let kept: Value = c
        .call("engines.previous.remove", json!({ "id": id }))
        .await
        .unwrap();
    assert!(kept["origin"]["previous"].is_null());
    assert_eq!(kept["detected_version"], "3.0.0");
    assert_eq!(subdirs(&env.engines_dir()).len(), 1, "AK5: Platz frei");
    assert!(Path::new(kept["program"].as_str().unwrap()).exists());
    let err = c
        .call::<Value>("engines.rollback", json!({ "id": id }))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ClientError::Remote(e) if e.kind == ErrorKind::NotAllowed),
        "{err}"
    );

    // Entfernen der Installation nimmt auch eine Vorversion mit (ENG-014/AK5).
    set_latest(&env, "4.0.0");
    let _: Value = c
        .call("engines.upgrade", json!({ "id": id }))
        .await
        .unwrap();
    assert!(matches!(finish(&mut c).await.0, JobState::Succeeded { .. }));
    assert_eq!(subdirs(&env.engines_dir()).len(), 2);
    let _: Value = c.call("engines.remove", json!({ "id": id })).await.unwrap();
    assert!(subdirs(&env.engines_dir()).is_empty());
}

/// ENG-022/AK2: Mit Angabe ist genau diese Version installiert. ENG-022/AK3: Sieht das
/// Rezept keine Versionsangabe vor, gibt es die Wahl nicht. ENG-022/AK4: Ist die Version
/// nicht beziehbar, scheitert der Bezug mit der Meldung des Schritts und die bisherige
/// Installation bleibt nutzbar.
#[tokio::test]
async fn eng_022_ak2_ak3_ak4_bestimmte_version() {
    let mut env = Env::new("version");
    let mut c = env.client().await;
    save(&mut c, "mock", &versioned_recipe(&env)).await.unwrap();
    set_latest(&env, "2.0.0");

    // AK3: Die Vorschau sagt, ob eine Version wählbar ist – und fragt dafür nirgends an.
    let preview: Value = c
        .call(
            "engines.install.preview",
            json!({ "kind": "mock", "variant": "v" }),
        )
        .await
        .unwrap();
    assert_eq!(preview["version_selectable"], true);
    assert!(
        preview["plan"]["steps"][1]["line"]
            .as_str()
            .unwrap()
            .contains("{version}"),
        "ohne Angabe bleibt der Platzhalter sichtbar: {preview}"
    );
    let preview: Value = c
        .call(
            "engines.install.preview",
            json!({ "kind": "mock", "variant": "v", "version": "1.2.0" }),
        )
        .await
        .unwrap();
    assert!(
        preview["plan"]["steps"][1]["line"]
            .as_str()
            .unwrap()
            .contains("MOCK_VERSION=1.2.0")
    );
    let preview: Value = c
        .call(
            "engines.install.preview",
            json!({ "kind": "mock", "variant": "fest" }),
        )
        .await
        .unwrap();
    assert_eq!(preview["version_selectable"], false, "AK3");
    assert_eq!(lookups(&env), 0, "die Vorschau fragt nicht an");
    let err = c
        .call::<Value>(
            "engines.install",
            json!({ "kind": "mock", "variant": "fest", "version": "1.0.0" }),
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("keine Wahl"), "AK3: {err}");

    // AK2: genau diese Version, ohne Abfrage der neuesten
    let id = install_version(&mut c, "v", Some("1.2.0")).await;
    assert_eq!(engine(&mut c, id).await["detected_version"], "1.2.0");
    assert_eq!(lookups(&env), 0);

    // AK4: nicht beziehbar
    let before = engine(&mut c, id).await;
    let _: Value = c
        .call("engines.upgrade", json!({ "id": id, "version": "9.9.9" }))
        .await
        .unwrap();
    let (state, output) = finish(&mut c).await;
    let JobState::Failed { message } = state else {
        panic!("{state:?}");
    };
    assert!(message.contains("Schritt 2"), "{message}");
    assert!(output.contains("Version 9.9.9 gibt es nicht"), "{output}");
    assert_eq!(engine(&mut c, id).await, before, "AK4: unverändert");
    assert!(Path::new(before["program"].as_str().unwrap()).exists());
    assert_eq!(subdirs(&env.engines_dir()).len(), 1);

    // auch beim Aktualisieren gilt die Angabe (hier: eine ältere Version)
    let _: Value = c
        .call("engines.upgrade", json!({ "id": id, "version": "1.1.0" }))
        .await
        .unwrap();
    assert!(matches!(finish(&mut c).await.0, JobState::Succeeded { .. }));
    let now = engine(&mut c, id).await;
    assert_eq!(now["detected_version"], "1.1.0");
    assert_eq!(now["origin"]["previous"]["version"], "1.2.0");
    // AK1: ohne Angabe die neueste
    let _: Value = c
        .call("engines.upgrade", json!({ "id": id }))
        .await
        .unwrap();
    let (state, output) = finish(&mut c).await;
    assert!(
        matches!(state, JobState::Succeeded { .. }),
        "{state:?}\n{output}"
    );
    assert!(
        output.contains("Neueste Version") && output.contains("2.0.0"),
        "die ermittelte Version steht in der Ausgabe: {output}"
    );
    assert_eq!(engine(&mut c, id).await["detected_version"], "2.0.0");
}

/// ENG-024/AK1: Läuft ein Server dieser Installation, wird nur auf ausdrückliche Annahme
/// zuerst beendet und danach aktualisiert; ohne Annahme geschieht nichts (ENG-008/AK2).
/// ENG-024/AK3: Der Server wird danach nicht von selbst wieder gestartet. Zurückgehen
/// (ENG-021/AK2) ist bei laufendem Server ebenso gesperrt.
#[tokio::test]
async fn eng_024_ak1_ak3_aktualisieren_bei_laufendem_server() {
    let mut env = Env::new("laufend");
    let mut c = env.client().await;
    save(&mut c, "mock", &versioned_recipe(&env)).await.unwrap();
    set_latest(&env, "1.0.0");
    let id = install_version(&mut c, "v", None).await;
    set_latest(&env, "1.5.0");

    let mut p = ServerPreset::new(Uuid::new_v4(), "Läuft", id);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !matches!(
        c.status().await.unwrap().state,
        infvr_core::state::ServerState::Ready { .. }
    ) {
        assert!(Instant::now() < deadline, "Server wird nicht bereit");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // ohne Annahme: abgelehnt, Server läuft weiter, kein Auftrag
    let err = c
        .call::<Value>("engines.upgrade", json!({ "id": id }))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ClientError::Remote(e) if e.kind == ErrorKind::NotAllowed && e.message.contains("Server")),
        "{err}"
    );
    let snap = c.status().await.unwrap();
    assert!(matches!(
        snap.state,
        infvr_core::state::ServerState::Ready { .. }
    ));
    assert!(snap.job.is_none_or(|j| !j.running()));

    // mit Annahme: erst beenden, dann aktualisieren
    let _: Value = c
        .call("engines.upgrade", json!({ "id": id, "stop_server": true }))
        .await
        .unwrap();
    assert!(
        matches!(
            c.status().await.unwrap().state,
            infvr_core::state::ServerState::Idle
        ),
        "AK1: der Server ist beendet, bevor der Auftrag läuft"
    );
    let (state, output) = finish(&mut c).await;
    assert!(
        matches!(state, JobState::Succeeded { .. }),
        "{state:?}\n{output}"
    );
    assert_eq!(engine(&mut c, id).await["detected_version"], "1.5.0");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        matches!(
            c.status().await.unwrap().state,
            infvr_core::state::ServerState::Idle
        ),
        "AK3: kein selbsttätiger Neustart"
    );

    // Zurückgehen bei laufendem Server: gesperrt
    let mut p = ServerPreset::new(Uuid::new_v4(), "Läuft wieder", id);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let err = c
        .call::<Value>("engines.rollback", json!({ "id": id }))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, ClientError::Remote(e) if e.kind == ErrorKind::NotAllowed && e.message.contains("Server")),
        "{err}"
    );
    c.stop().await.unwrap();
}
