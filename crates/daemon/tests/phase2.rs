//! Offene Akzeptanzkriterien der Phase 2 über den lokalen Kanal: Prüfphase, Übergabe per
//! Konfigurationsdatei, Download-Fortschritt, gebündelte Ausgabe, Drosselung, Speicher,
//! Wiederverbinden.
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
use infvr_core::state::{ServerState, StateKind};
use infvr_daemon::client::{Client, ClientError};
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{ErrorKind, Event, Snapshot};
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
        let root = std::env::temp_dir().join(format!("infvr-p2-{}-{name}", std::process::id()));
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

async fn register(c: &mut Client, kind: &str) -> Uuid {
    let v: Value = c
        .call(
            "engines.register",
            json!({ "program": mock_engine(), "name": kind, "kind": kind }),
        )
        .await
        .unwrap();
    serde_json::from_value(v["installation"]["id"].clone()).unwrap()
}

fn cli_preset(engine: Uuid, port: u16, extra: &[&str]) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), "CLI", engine);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(port));
    p.settings.raw_extra = extra.iter().map(|s| s.to_string()).collect();
    p
}

fn config_preset(engine: Uuid, port: u16) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), "Datei", engine);
    p.settings
        .set(ParamPath::section("server", "port"), json!(port));
    p.settings
        .set(ParamPath::instance("models", "a", "path"), json!("/m/a"));
    p.settings
        .set(ParamPath::instance("models", "b", "path"), json!("/m/b"));
    p.settings.set(
        ParamPath::instance("models", "b", "max-model-len"),
        json!(4096),
    );
    p
}

async fn wait_kind(c: &mut Client, kind: StateKind, limit: Duration) -> Snapshot {
    let deadline = Instant::now() + limit;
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
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn rss_kib(pid: u32) -> u64 {
    std::fs::read_to_string(format!("/proc/{pid}/status"))
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap()
}

/// PROC-007/AK1: Solange geprüft wird, ist der Zustand „prüft".
/// ENG-001/AK2: Der gestartete Kindprozess ist das Programm der registrierten Engine.
#[tokio::test]
async fn proc_007_ak1_eng_001_ak2_pruefphase_und_kindprozess() {
    let mut env = Env::new("inspect");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    c.attach().await.unwrap();
    let _: Value = c
        .call(
            "server.start",
            json!({ "preset": cli_preset(engine, free_port(), &[]) }),
        )
        .await
        .unwrap();
    let mut kinds = Vec::new();
    // Gesamtfrist statt Pause je Ereignis: Parallel laufende Fluttests verzögern einzelne
    // Ereignisse unter Last um mehr als eine halbe Sekunde.
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        let Some(e) = c.next_event(Duration::from_millis(500)).await else {
            continue;
        };
        if let Event::State { state } = e {
            kinds.push(state.kind());
            if state.kind() == StateKind::Ready {
                break;
            }
        }
    }
    assert_eq!(kinds.first(), Some(&StateKind::Inspecting), "{kinds:?}");
    assert!(kinds.contains(&StateKind::Starting) && kinds.contains(&StateKind::Ready));
    let pid = c.status().await.unwrap().state.pid().unwrap();
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).unwrap();
    assert_eq!(exe, mock_engine().canonicalize().unwrap());
    c.stop().await.unwrap();
}

/// ENG-001/AK3, AK4: Ohne registrierte Engine ist das Produkt bedienbar; Engines kommen
/// nur durch ausdrückliches Registrieren hinzu.
#[tokio::test]
async fn eng_001_ak3_ak4_ohne_engine_bedienbar() {
    let mut env = Env::new("noengine");
    let mut c = env.client().await;
    let engines: Value = c.call("engines.list", Value::Null).await.unwrap();
    assert_eq!(engines, json!([]));
    let presets: Value = c.call("presets.list", Value::Null).await.unwrap();
    assert_eq!(presets["groups"], json!([]));
    assert_eq!(c.status().await.unwrap().state, ServerState::Idle);
    let settings: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(settings["settings"]["ring_lines"], 5000);
}

/// ENG-012/AK1, AK3; ENG-013/AK2; ENG-004/AK1; FLAG-006/AK4: Engine mit
/// Konfigurationsdatei – die Datei enthält genau die gesetzten Parameter samt aller
/// Exemplare, liegt im verwalteten Verzeichnis, bleibt während des Laufs unverändert, und
/// die Vorschau zeigt Startbefehl und Dateiinhalt.
#[tokio::test]
async fn eng_012_ak1_ak3_eng_013_ak2_konfigurationsdatei() {
    let mut env = Env::new("config");
    let mut c = env.client().await;
    let _cli = register(&mut c, "mock").await;
    let engine = register(&mut c, "mock-config").await;
    let port = free_port();
    let p = config_preset(engine, port);
    let preview: Value = c
        .call("command.preview", json!({ "preset": p }))
        .await
        .unwrap();
    let file = env.paths.runtime_dir.join("run").join("server.yaml");
    assert!(
        preview["line"]
            .as_str()
            .unwrap()
            .contains(&format!("--config {}", file.display()))
    );
    let content = preview["config_file"].as_str().unwrap().to_string();
    assert_eq!(
        content,
        format!(
            "models:\n  a:\n    path: \"/m/a\"\n  b:\n    max-model-len: 4096\n    path: \"/m/b\"\nserver:\n  port: {port}\n"
        )
    );
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let snap = wait_kind(&mut c, StateKind::Ready, Duration::from_secs(10)).await;
    assert!(
        snap.lines
            .iter()
            .any(|l| l.contains("Prüfung der Engine bestanden"))
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), content);
    assert_eq!(
        snap.run.unwrap().config_file.as_deref(),
        Some(content.as_str())
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        content,
        "unverändert"
    );
    c.stop().await.unwrap();
}

/// FLAG-010/AK5: Der bearbeitete Text der Konfigurationsdatei geht zurück in die Werte;
/// ein unbekannter Schlüssel wird mit seiner Zeile abgewiesen.
#[tokio::test]
async fn flag_010_ak5_dateitext_zurueck_in_die_werte() {
    let mut env = Env::new("config-parse");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock-config").await;
    let p = config_preset(engine, 8123);
    let preview: Value = c
        .call("command.preview", json!({ "preset": p }))
        .await
        .unwrap();
    let text = preview["config_file"]
        .as_str()
        .unwrap()
        .replace("port: 8123", "port: 8124  # geändert");
    let parsed: Value = c
        .call("config.parse", json!({ "engine_id": engine, "text": text }))
        .await
        .unwrap();
    assert_eq!(parsed["values"]["server.port"], 8124, "{parsed}");
    assert_eq!(
        parsed["values"]["models[b].max-model-len"], 4096,
        "{parsed}"
    );
    let err = c
        .call::<Value>(
            "config.parse",
            json!({ "engine_id": engine, "text": "server:
  prot: 1
" }),
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("Zeile 2"), "{err}");
}

/// PROC-007/AK4: Die eigene Prüfung der Engine läuft vor dem Start; meldet sie einen
/// Fehler, wird nicht gestartet und das Ergebnis angezeigt.
#[tokio::test]
async fn proc_007_ak4_eigene_pruefung_der_engine() {
    let mut env = Env::new("check");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock-config").await;
    let mut p = config_preset(engine, free_port());
    p.settings.reset(&ParamPath::section("server", "port"));
    let err = c
        .call::<Value>("server.start", json!({ "preset": p }))
        .await
        .unwrap_err();
    assert!(
        matches!(err, ClientError::Remote(ref e) if e.kind == ErrorKind::NotAllowed && e.message.contains("Abschnitt server fehlt")),
        "{err}"
    );
    assert_eq!(c.status().await.unwrap().state, ServerState::Idle);
}

/// PROC-010/AK1: Download-Fortschritt der Engine ergibt „lädt herunter" mit Prozent und
/// Datei; danach geht es über „bereit" weiter.
#[tokio::test]
async fn proc_010_ak1_download_fortschritt() {
    let mut env = Env::new("download");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    c.attach().await.unwrap();
    let p = cli_preset(engine, free_port(), &["--simulate-download", "2"]);
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let mut seen = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(Event::State { state }) = c.next_event(Duration::from_millis(500)).await {
            if let ServerState::Downloading {
                progress_pct,
                current_file,
                ..
            } = &state
            {
                seen.push((*progress_pct, current_file.clone()));
            }
            if state.kind() == StateKind::Ready {
                break;
            }
        }
    }
    assert!(
        seen.contains(&(Some(50.0), Some("model-00002-of-00002.safetensors".into()))),
        "{seen:?}"
    );
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Ready);
    c.stop().await.unwrap();
}

/// TERM-001/AK1, AK2: Die Ausgabe kommt gebündelt in Abständen von höchstens 50 ms und in
/// der ursprünglichen Reihenfolge.
#[tokio::test]
async fn term_001_ak1_ak2_buendelung_und_reihenfolge() {
    let mut env = Env::new("batch");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    c.attach().await.unwrap();

    // Flut: wenige gebündelte Ereignisse statt einem je Zeile, Reihenfolge erhalten.
    let p = cli_preset(engine, free_port(), &["--simulate-log-flood", "20000"]);
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let mut text = String::new();
    let mut events = 0;
    while !text.contains("FLOOD_DONE") {
        match c.next_event(Duration::from_secs(5)).await {
            Some(Event::Output { text: t }) => {
                events += 1;
                text.push_str(&t);
            }
            Some(_) => {}
            None => panic!("Flut nicht vollständig angekommen"),
        }
    }
    assert!(
        events < 1_000,
        "{events} Ereignisse für 20 000 Zeilen: nicht gebündelt"
    );
    let positions: Vec<usize> = (0..20_000)
        .step_by(997)
        .map(|i| text.find(&format!("Zeile {i} ")).unwrap())
        .collect();
    assert!(positions.windows(2).all(|w| w[0] < w[1]), "Reihenfolge");
    c.stop().await.unwrap();

    // Fortlaufende Ausgabe: Abstand zwischen Bündeln höchstens 50 ms (mit Toleranz für
    // die Planung im Container).
    let p = cli_preset(engine, free_port(), &["--simulate-ticker-ms", "20"]);
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    wait_kind(&mut c, StateKind::Ready, Duration::from_secs(10)).await;
    let mut arrivals = Vec::new();
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1000) {
        if let Some(Event::Output { .. }) = c.next_event(Duration::from_millis(200)).await {
            arrivals.push(Instant::now());
        }
    }
    assert!(arrivals.len() > 10, "{} Bündel", arrivals.len());
    let max_gap = arrivals.windows(2).map(|w| w[1] - w[0]).max().unwrap();
    // DIST-006/AK1: Messwert für den Bericht; gemessen beim Empfänger, daher mit
    // Toleranz für Planung und Übertragung im Container
    println!(
        "MESSUNG TERM-001/AK1 Abstand der Ausgabebündel: {:.0} ms größter Abstand, {events} Bündel für 20 000 Zeilen (Grenze 50 ms Takt, 80 ms beim Empfänger)",
        max_gap.as_secs_f64() * 1000.0
    );
    assert!(
        max_gap <= Duration::from_millis(80),
        "größter Abstand {max_gap:?}"
    );
    c.stop().await.unwrap();
}

/// PROC-011/AK3: Nach dem Wiederverbinden zeigt die Ausgabe den aufgelaufenen Verlauf und
/// läuft danach live weiter. PROC-011/AK4: Stoppen wirkt auf den laufenden Server.
#[tokio::test]
async fn proc_011_ak3_ak4_verlauf_dann_live() {
    let mut env = Env::new("reattach");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let p = cli_preset(engine, free_port(), &["--simulate-ticker-ms", "20"]);
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    wait_kind(&mut c, StateKind::Ready, Duration::from_secs(10)).await;
    drop(c);
    tokio::time::sleep(Duration::from_millis(400)).await;

    let mut again = env.client().await;
    let snap = again.attach().await.unwrap();
    let last = snap
        .lines
        .iter()
        .rev()
        .find_map(|l| l.strip_prefix("tick "))
        .unwrap();
    let last: u64 = last.trim().parse().unwrap();
    assert!(last >= 10, "Verlauf aus der Abwesenheit: bis tick {last}");
    let mut live = String::new();
    while !live.contains(&format!("tick {}", last + 3)) {
        match again.next_event(Duration::from_secs(2)).await {
            Some(Event::Output { text }) => live.push_str(&text),
            Some(_) => {}
            None => panic!("keine Live-Ausgabe nach dem Wiederverbinden: {live:?}"),
        }
    }
    assert!(
        !live.contains(&format!("tick {last}\n"))
            || live.find(&format!("tick {}", last + 1)).is_some()
    );
    again.stop().await.unwrap();
    assert_eq!(again.status().await.unwrap().state, ServerState::Idle);
}

/// RES-002/AK1, AK2, AK4; RES-001/AK3, AK4: Eine Ausgabeflut mit Farbcodes und
/// Wagenrückläufen blockiert weder Dienst noch Engine; ein Client, der nicht abnimmt,
/// bekommt statt verlorener Ereignisse den vollständigen Stand; der Speicher des Dienstes
/// wächst nicht mit der Ausgabemenge.
#[tokio::test]
async fn res_002_ak1_ak2_ak4_res_001_ak3_ak4_ausgabeflut() {
    let mut env = Env::new("flood");
    let mut c = env.client().await;
    let daemon = env.pid.unwrap();
    let engine = register(&mut c, "mock").await;
    let mut slow = env.client().await;
    slow.attach().await.unwrap();

    let mut rss = Vec::new();
    for round in 0..2 {
        let p = cli_preset(engine, free_port(), &["--simulate-log-flood", "200000"]);
        let start = Instant::now();
        let _: Value = c
            .call("server.start", json!({ "preset": p }))
            .await
            .unwrap();
        let mut worst = Duration::ZERO;
        loop {
            let t = Instant::now();
            let snap = c.status().await.unwrap();
            worst = worst.max(t.elapsed());
            if snap.lines.iter().any(|l| l.contains("FLOOD_DONE")) {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "Engine blockiert"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(
            worst < Duration::from_millis(500),
            "Dienst antwortete erst nach {worst:?}"
        );
        rss.push(rss_kib(daemon));
        c.stop().await.unwrap();
        eprintln!(
            "Runde {round}: {:?}, RSS {} KiB",
            start.elapsed(),
            rss[round]
        );
    }
    assert!(rss[1] < 80 * 1024, "RSS {} KiB", rss[1]);
    assert!(
        rss[1].abs_diff(rss[0]) < 16 * 1024,
        "Speicher wächst: {rss:?}"
    );

    let mut resync = false;
    while let Some(e) = slow.next_event(Duration::from_millis(300)).await {
        if matches!(e, Event::Resync { .. }) {
            resync = true;
            break;
        }
    }
    assert!(resync, "langsamer Client erhält den vollständigen Stand");
}

/// RES-002/AK3: Während ein Schema ermittelt wird, bleibt der Dienst bedienbar.
#[tokio::test]
async fn res_002_ak3_bedienbar_waehrend_schema_ermittlung() {
    let mut env = Env::new("slowschema");
    let mut a = env.client().await;
    let engine = register(&mut a, "mock").await;
    let mut inst: Value = a.call("engines.list", Value::Null).await.unwrap();
    inst[0]["default_env"]["MOCK_INTROSPECT_DELAY_MS"] = json!("1500");
    let _: Value = a
        .call("engines.update", json!({ "installation": inst[0] }))
        .await
        .unwrap();
    let mut b = env.client().await;
    let schema = tokio::spawn(async move {
        let start = Instant::now();
        let _: Value = a
            .call("engines.schema", json!({ "id": engine, "refresh": true }))
            .await
            .unwrap();
        start.elapsed()
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let t = Instant::now();
    b.status().await.unwrap();
    assert!(
        t.elapsed() < Duration::from_millis(200),
        "{:?}",
        t.elapsed()
    );
    assert!(schema.await.unwrap() >= Duration::from_millis(1500));
}

/// SMK-001/AK1, AK2, AK3, AK4, AK5: Gestreamte Anfrage an `/v1/chat/completions`, Rohdaten und
/// Leistungswerte; ohne bereiten Server gesperrt; kein Verlauf über mehrere Nachrichten.
#[tokio::test]
async fn smk_001_smoke_test() {
    let mut env = Env::new("smoke");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let log = env.root.join("calls.log");
    let mut inst: Value = c.call("engines.list", Value::Null).await.unwrap();
    inst[0]["default_env"]["MOCK_CALL_LOG"] = json!(log.display().to_string());
    let _: Value = c
        .call("engines.update", json!({ "installation": inst[0] }))
        .await
        .unwrap();

    let refused = c
        .call::<Value>("smoke.run", json!({ "prompt": "Hallo?" }))
        .await
        .unwrap_err();
    assert!(
        matches!(refused, ClientError::Remote(ref e) if e.kind == ErrorKind::NotAllowed),
        "AK5: {refused}"
    );

    let _: Value = c
        .call(
            "server.start",
            json!({ "preset": cli_preset(engine, free_port(), &[]) }),
        )
        .await
        .unwrap();
    wait_kind(&mut c, StateKind::Ready, Duration::from_secs(10)).await;
    let r: Value = c
        .call("smoke.run", json!({ "prompt": "Wer bist du?" }))
        .await
        .unwrap();
    // Ohne `--served-model-name` heißt das Modell wie die Modellangabe (wie bei vLLM).
    assert_eq!(r["model"], "org/model");
    assert_eq!(
        r["text"], "Hallo aus der Mock-Engine.",
        "Antwort unaufbereitet (AK4)"
    );
    assert_eq!(r["completion_tokens"], 5);
    assert!(
        r["raw"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l.as_str().unwrap().contains("\"delta\"")),
        "Rohdaten (AK2)"
    );
    assert_eq!(r["raw"].as_array().unwrap().last().unwrap(), "[DONE]");
    let ttft = r["ttft_ms"].as_f64().unwrap();
    let tpot = r["tpot_ms"].as_f64().unwrap();
    let tps = r["tokens_per_s"].as_f64().unwrap();
    assert!(ttft >= 30.0, "TTFT {ttft}");
    assert!((20.0..80.0).contains(&tpot), "TPOT {tpot}");
    assert!((10.0..60.0).contains(&tps), "Tokens/s {tps}");

    let calls = std::fs::read_to_string(&log).unwrap();
    let post = calls
        .lines()
        .find(|l| l.contains("POST /v1/chat/completions"))
        .expect("AK1: Anfrage an /v1/chat/completions");
    assert!(
        post.contains("\"stream\":true") && post.contains("Wer bist du?"),
        "{post}"
    );
    assert_eq!(calls.matches("POST /v1/chat/completions").count(), 1);
    let second: Value = c
        .call("smoke.run", json!({ "prompt": "Zweite Frage" }))
        .await
        .unwrap();
    let calls = std::fs::read_to_string(&log).unwrap();
    let last = calls
        .lines()
        .rfind(|l| l.contains("POST /v1/chat/completions"))
        .unwrap();
    assert!(
        !last.contains("Wer bist du?"),
        "AK4: kein Verlauf aus der ersten Frage"
    );
    assert_eq!(second["text"], "Hallo aus der Mock-Engine.");
    c.stop().await.unwrap();
}
