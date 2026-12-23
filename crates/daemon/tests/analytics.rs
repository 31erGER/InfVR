//! Integrationstests für lokale Statistik und Auswertung (`STAT-001` bis `STAT-003`),
//! gegen den echten Dienst und `mock-engine` ohne Netzverbindung.

#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_core::preset::ServerPreset;
use infvr_daemon::client::Client;
use infvr_daemon::paths::Paths;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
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
    use std::sync::atomic::{AtomicU16, Ordering};
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let start = 24_000 + (std::process::id() % 4_000) as u16;
    let _ = NEXT.compare_exchange(0, start, Ordering::SeqCst, Ordering::SeqCst);
    loop {
        let port = NEXT.fetch_add(1, Ordering::SeqCst);
        assert!(port < 32_768, "keine freien Ports");
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

struct Env {
    root: PathBuf,
    paths: Paths,
    pid: Option<u32>,
    extra: Vec<String>,
}

impl Env {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("infvr-stat-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Env {
            paths: Paths {
                runtime_dir: root.join("run"),
                state_dir: root.join("state"),
            },
            root,
            pid: None,
            extra: Vec::new(),
        }
    }

    async fn client(&mut self) -> Client {
        let mut args: Vec<String> = [
            "--idle-timeout-ms",
            "500",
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
        args.extend(self.extra.iter().cloned());
        let c = Client::connect_or_spawn_with(&self.paths, Path::new(DAEMON), &args)
            .await
            .unwrap();
        self.pid = Some(c.welcome.daemon_pid);
        c
    }

    fn stop_daemon(&mut self) {
        if let Some(pid) = self.pid.take() {
            let _ = Command::new("kill").arg(pid.to_string()).status();
            let deadline = Instant::now() + Duration::from_secs(10);
            while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    fn analytics_file(&self) -> PathBuf {
        self.root.join("data").join("analytics.jsonl")
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        self.stop_daemon();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

async fn register_mock(c: &mut Client) -> Uuid {
    let reg: Value = c
        .call(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Mock" }),
        )
        .await
        .unwrap();
    serde_json::from_value(reg["installation"]["id"].clone()).unwrap()
}

fn make_preset(engine: Uuid, name: &str, alias: &str) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), name, engine);
    p.settings.model_ref = Some(format!("/modelle/{alias}"));
    p.aliases = vec![alias.into()];
    p.default_for_model = true;
    p.settings.set(
        infvr_core::settings::ParamPath::top("--port"),
        json!(free_port()),
    );
    p.settings.set(
        infvr_core::settings::ParamPath::top("--served-model-name"),
        json!([alias]),
    );
    p
}

async fn enable_gateway(c: &mut Client) -> u16 {
    let port = free_port();
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "gateway_port", "value": port }),
        )
        .await
        .unwrap();
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "gateway_enabled", "value": true }),
        )
        .await
        .unwrap();
    port
}

async fn post_chat(port: u16, body: &Value, auth: Option<&str>) -> (u16, String) {
    let payload = serde_json::to_string(body).unwrap();
    let mut req = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        payload.len()
    );
    if let Some(tok) = auth {
        req.push_str(&format!("Authorization: Bearer {tok}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(&payload);

    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).await.unwrap();
    let text = String::from_utf8_lossy(&resp).into_owned();
    let status = text
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    (status, text)
}

async fn post_chat_headers(port: u16, body: &Value, headers: &[(&str, &str)]) -> (u16, String) {
    let payload = serde_json::to_string(body).unwrap();
    let mut req = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        payload.len()
    );
    for (name, value) in headers {
        req.push_str(&format!("{name}: {value}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(&payload);
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).await.unwrap();
    let text = String::from_utf8_lossy(&resp).into_owned();
    let status = text
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    (status, text)
}

/// STAT-001/AK1: Absender und Anfrageart werden je Anfrage mitprotokolliert: `pi` aus dem
/// User-Agent, `paperclip` nur über die ausdrückliche Markierung, `chat_tools` bei Werkzeugen.
#[tokio::test]
async fn stat_001_ak1_client_und_anfrageart_wird_mitprotokolliert() {
    let mut env = Env::new("absender");
    env.extra = vec!["--telemetry".into(), "none".into()];
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let alpha = make_preset(engine, "Alpha", "alpha");
    let _: Value = c
        .call("presets.save", json!({ "preset": alpha }))
        .await
        .unwrap();
    let port = enable_gateway(&mut c).await;

    let (s1, _) = post_chat_headers(
        port,
        &json!({
            "model": "alpha",
            "stream": false,
            "tools": [{"type": "function", "function": {"name": "read"}}],
            "messages": [{"role": "user", "content": "Mit Werkzeugen"}]
        }),
        &[("User-Agent", "pi/1.9.0 (linux; node/v22; x64)")],
    )
    .await;
    assert_eq!(s1, 200);
    let (s2, _) = post_chat_headers(
        port,
        &json!({
            "model": "alpha",
            "stream": false,
            "messages": [{"role": "user", "content": "Markiert"}]
        }),
        &[
            ("User-Agent", "pi/1.9.0 (linux; node/v22; x64)"),
            ("X-InfVR-Client", "paperclip"),
        ],
    )
    .await;
    assert_eq!(s2, 200);
    let (s3, _) = post_chat_headers(
        port,
        &json!({
            "model": "alpha",
            "stream": false,
            "response_format": {"type": "json_object"},
            "messages": [{"role": "user", "content": "Strukturiert"}]
        }),
        &[],
    )
    .await;
    assert_eq!(s3, 200);

    let recent: Value = c
        .call("analytics.recent", json!({ "limit": 10 }))
        .await
        .unwrap();
    let list = recent.as_array().unwrap();
    assert_eq!(list.len(), 3, "{recent}");
    assert_eq!(list[0]["client"], Value::Null);
    assert_eq!(list[0]["request_kind"], json!("structured"));
    assert_eq!(list[1]["client"], json!("paperclip"));
    assert_eq!(list[1]["request_kind"], json!("chat"));
    assert_eq!(list[2]["client"], json!("pi"));
    assert_eq!(list[2]["request_kind"], json!("chat_tools"));
    // Der Roh-User-Agent landet nicht in der Statistikdatei
    let raw = std::fs::read_to_string(env.analytics_file()).unwrap();
    assert!(!raw.contains("node/v22"), "{raw}");
}

/// STAT-001/AK1, AK2, AK4 und STAT-002/AK1, AK2, AK3 und STAT-003/AK1:
/// Vollständiger Durchlauf über den Modell-Endpunkt: passive Erfassung, opt-in `include_usage`,
/// Datenschutz (`GW-014`), `0600`-Dateirechte, Modellwechsel, Neustart-Beständigkeit,
/// Aufbewahrung, Export und Zurücksetzen.
#[tokio::test]
async fn stat_001_002_003_endpunkt_datenschutz_neustart_export_reset() {
    let mut env = Env::new("voll");
    env.extra = vec!["--telemetry".into(), "none".into()];
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let alpha = make_preset(engine, "Alpha", "alpha");
    let beta = make_preset(engine, "Beta", "beta");
    let _: Value = c
        .call("presets.save", json!({ "preset": alpha }))
        .await
        .unwrap();
    let _: Value = c
        .call("presets.save", json!({ "preset": beta }))
        .await
        .unwrap();
    let port = enable_gateway(&mut c).await;

    // 1. Vorgabe (`analytics_include_usage = false`): Stream ohne stream_options -> passiv, keine Token-Zahlen
    let (s1, _) = post_chat(
        port,
        &json!({
            "model": "alpha",
            "stream": true,
            "messages": [{"role": "user", "content": "STRENG_GEHEIMER_PROMPT_9911"}]
        }),
        Some("GEHEIMER_TOKEN_8822"),
    )
    .await;
    assert_eq!(s1, 200);

    // 2. Stream mit explizitem stream_options.include_usage = true -> Token-Zahlen passiv gelesen
    let (s2, _) = post_chat(
        port,
        &json!({
            "model": "alpha",
            "stream": true,
            "stream_options": { "include_usage": true },
            "messages": [{"role": "user", "content": "Hallo"}]
        }),
        None,
    )
    .await;
    assert_eq!(s2, 200);

    // 3. `analytics_include_usage = true`: Stream ohne stream_options erhält include_usage automatisch
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "analytics_include_usage", "value": true }),
        )
        .await
        .unwrap();
    let (s3, _) = post_chat(
        port,
        &json!({
            "model": "alpha",
            "stream": true,
            "messages": [{"role": "user", "content": "Automatisch"}]
        }),
        None,
    )
    .await;
    assert_eq!(s3, 200);

    // 4. Explizites include_usage = false vom Client wird trotz Option respektiert (AK4)
    let (s4, _) = post_chat(
        port,
        &json!({
            "model": "alpha",
            "stream": true,
            "stream_options": { "include_usage": false },
            "messages": [{"role": "user", "content": "Kein Usage"}]
        }),
        None,
    )
    .await;
    assert_eq!(s4, 200);

    // 5. Modellwechsel zu Beta (STAT-001/AK2)
    let (s5, _) = post_chat(
        port,
        &json!({
            "model": "beta",
            "stream": false,
            "messages": [{"role": "user", "content": "Wechsel"}]
        }),
        None,
    )
    .await;
    assert_eq!(s5, 200);

    // Server sauber stoppen -> RunRecord entsteht
    let _: Value = c.call("stop", Value::Null).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let summary: Value = c
        .call("analytics.summary", json!({ "range": "24h" }))
        .await
        .unwrap();
    assert_eq!(summary["overview"]["requests"], 5, "{summary}");
    assert_eq!(summary["overview"]["ok_requests"], 5);
    // 2 Anfragen mit usage (s2 und s3): je 3 prompt + 5 completion
    assert_eq!(summary["overview"]["prompt_tokens"], 6, "{summary}");
    assert_eq!(summary["overview"]["completion_tokens"], 10, "{summary}");
    assert!(summary["overview"]["ttft_p50_ms"].as_u64().is_some());
    assert!(summary["overview"]["tps_p50"].as_f64().unwrap_or(0.0) > 0.0);
    assert!(summary["overview"]["switches"].as_u64().unwrap_or(0) >= 1);

    let recent: Value = c
        .call("analytics.recent", json!({ "limit": 10 }))
        .await
        .unwrap();
    assert_eq!(recent.as_array().unwrap().len(), 5);

    // STAT-002/AK1: Datei liegt im Datenverzeichnis mit Rechten 0600 und ohne Inhalte (GW-014)
    let file = env.analytics_file();
    let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "analytics.jsonl muss Rechte 0600 tragen");
    let raw = std::fs::read_to_string(&file).unwrap();
    for forbidden in [
        "STRENG_GEHEIMER_PROMPT_9911",
        "GEHEIMER_TOKEN_8822",
        "Hallo aus der Mock",
    ] {
        assert!(
            !raw.contains(forbidden),
            "Inhalt darf nicht in analytics.jsonl stehen: {forbidden}"
        );
    }

    // STAT-002/AK3: JSON- und CSV-Export ohne Gesprächsinhalte
    let exp_json: Value = c
        .call(
            "analytics.export",
            json!({ "format": "json", "range": "24h" }),
        )
        .await
        .unwrap();
    assert!(exp_json["filename"].as_str().unwrap().ends_with(".json"));
    assert!(
        !exp_json["content"]
            .as_str()
            .unwrap()
            .contains("STRENG_GEHEIMER_PROMPT_9911")
    );

    let exp_csv: Value = c
        .call(
            "analytics.export",
            json!({ "format": "csv", "range": "24h" }),
        )
        .await
        .unwrap();
    assert!(exp_csv["filename"].as_str().unwrap().ends_with(".csv"));
    let csv_text = exp_csv["content"].as_str().unwrap();
    assert_eq!(csv_text.lines().count(), 6); // Kopf + 5 Anfragen
    assert!(!csv_text.contains("STRENG_GEHEIMER_PROMPT_9911"));

    // STAT-002/AK1, AK2: Beschädigte Restzeile + abgelaufener Eintrag -> Neustart überlebt sauber
    drop(c);
    env.stop_daemon();
    let old_line = json!({
        "kind": "request",
        "at_ms": 1_000_000u64,
        "model_alias": "alt",
        "preset_id": null,
        "preset_name": "Alt",
        "engine_kind": "mock",
        "path": "/v1/chat/completions",
        "stream": false,
        "status": 200,
        "outcome": "ok",
        "queue_wait_ms": 0,
        "ttft_ms": 10,
        "duration_ms": 20,
        "prompt_tokens": 1,
        "completion_tokens": 1,
        "cached_tokens": null,
        "reasoning_tokens": null,
        "tokens_per_s": 50.0
    });
    let mut broken = std::fs::read_to_string(&file).unwrap();
    broken.push_str(&format!("{old_line}\n{{\"kind\":\"request\",\"kaputt\":\n"));
    std::fs::write(&file, broken).unwrap();

    let mut c2 = env.client().await;
    let after_restart: Value = c2
        .call("analytics.summary", json!({ "range": "all" }))
        .await
        .unwrap();
    assert_eq!(
        after_restart["overview"]["requests"], 5,
        "5 gültige Einträge überleben Neustart, abgelaufener + kaputter wurden bereinigt"
    );

    // STAT-002/AK3: Zurücksetzen erfordert confirm: true
    assert!(
        c2.call::<Value>("analytics.reset", json!({ "confirm": false }))
            .await
            .is_err()
    );
    assert_eq!(
        c2.call::<Value>("analytics.reset", json!({ "confirm": true }))
            .await
            .unwrap(),
        json!(true)
    );
    let empty: Value = c2
        .call("analytics.summary", json!({ "range": "all" }))
        .await
        .unwrap();
    assert_eq!(empty["overview"]["requests"], 0);
}

/// STAT-001/AK1: Die Reasoning-Stufe wird je Anfrage mitprotokolliert (`reasoning_effort` und
/// `reasoning.effort`), ohne Angabe bleibt sie `null`; sie erscheint in `analytics.recent`
/// und im CSV-Export.
#[tokio::test]
async fn stat_001_ak1_reasoning_effort_wird_mitprotokolliert() {
    let mut env = Env::new("denkstufen");
    env.extra = vec!["--telemetry".into(), "none".into()];
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let alpha = make_preset(engine, "Alpha", "alpha");
    let _: Value = c
        .call("presets.save", json!({ "preset": alpha }))
        .await
        .unwrap();
    let port = enable_gateway(&mut c).await;

    let (s1, _) = post_chat(
        port,
        &json!({
            "model": "alpha",
            "stream": false,
            "reasoning_effort": "high",
            "messages": [{"role": "user", "content": "Stufe"}]
        }),
        None,
    )
    .await;
    assert_eq!(s1, 200);
    let (s2, _) = post_chat(
        port,
        &json!({
            "model": "alpha",
            "stream": false,
            "reasoning": { "effort": "low" },
            "messages": [{"role": "user", "content": "Stufe"}]
        }),
        None,
    )
    .await;
    assert_eq!(s2, 200);
    let (s3, _) = post_chat(
        port,
        &json!({
            "model": "alpha",
            "stream": false,
            "messages": [{"role": "user", "content": "Ohne Stufe"}]
        }),
        None,
    )
    .await;
    assert_eq!(s3, 200);

    let recent: Value = c
        .call("analytics.recent", json!({ "limit": 10 }))
        .await
        .unwrap();
    let list = recent.as_array().unwrap();
    assert_eq!(list.len(), 3, "{recent}");
    assert!(list[0]["reasoning_effort"].is_null(), "{recent}");
    assert_eq!(list[1]["reasoning_effort"], json!("low"));
    assert_eq!(list[2]["reasoning_effort"], json!("high"));

    let raw = std::fs::read_to_string(env.analytics_file()).unwrap();
    assert!(raw.contains("\"reasoning_effort\":\"high\""), "{raw}");

    let exp_csv: Value = c
        .call(
            "analytics.export",
            json!({ "format": "csv", "range": "24h" }),
        )
        .await
        .unwrap();
    let csv_text = exp_csv["content"].as_str().unwrap();
    assert!(
        csv_text
            .lines()
            .next()
            .unwrap()
            .contains("reasoning_effort")
    );
    assert!(csv_text.contains("high"));
}

/// STAT-001/AK3 und RES-003/AK7: GPU- und Energie-Sammler läuft nur bei bereitem Server,
/// niemals im Leerlauf; bei aktivem Server werden Auslastung, VRAM und Energie (Wh) erfasst.
#[tokio::test]
async fn stat_001_ak3_hardware_energie_nur_bei_bereitem_server() {
    use infvr_adapters::files::DataDirs;
    use infvr_adapters::secrets::MemoryStore;
    use infvr_adapters::telemetry::source_by_name;
    use infvr_daemon::app::App;
    use infvr_daemon::supervisor::{Supervisor, SupervisorConfig};

    let root = std::env::temp_dir().join(format!("infvr-stat-hw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dirs = DataDirs {
        config: root.join("config"),
        cache: root.join("cache"),
        data: root.join("data"),
    };
    let paths = Paths {
        runtime_dir: root.join("run"),
        state_dir: root.join("state"),
    };
    let app = App::with_secrets(
        dirs,
        paths,
        Supervisor::new(SupervisorConfig::default()),
        Box::new(MemoryStore::default()),
    );
    app.set_telemetry_source(source_by_name("simulated").unwrap());
    app.set_analytics_hw_interval(80);

    // 1. RES-003/AK7: Im Leerlauf wird trotz 80 ms Messintervall nichts abgefragt
    tokio::time::sleep(Duration::from_millis(250)).await;
    let tele = app.dispatch("telemetry.read", Value::Null).await.unwrap();
    assert_eq!(
        tele["samples"], 1,
        "im Leerlauf kein Hintergrund-Poll: {tele}"
    );

    // 2. Server starten -> aktiver GPU-/Energie-Sammler misst
    let reg = app
        .dispatch(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Mock" }),
        )
        .await
        .unwrap();
    let engine: Uuid = serde_json::from_value(reg["installation"]["id"].clone()).unwrap();
    let preset = make_preset(engine, "HwTest", "hwtest");
    app.dispatch("server.start", json!({ "preset": preset }))
        .await
        .unwrap();

    // Warten bis Ready + mindestens 2 GPU-Messungen
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let st = app.dispatch("status", Value::Null).await.unwrap();
        if st["state"]["state"] == "ready" {
            break;
        }
        assert!(Instant::now() < deadline, "Server wurde nicht bereit: {st}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;

    // 3. Server beenden -> Rollup und RunRecord werden weggeschrieben
    app.dispatch("stop", Value::Null).await.unwrap();
    tokio::time::sleep(Duration::from_millis(120)).await;

    let summary = app
        .dispatch("analytics.summary", json!({ "range": "24h" }))
        .await
        .unwrap();
    assert!(
        summary["hardware"]["sample_seconds"]
            .as_f64()
            .unwrap_or(0.0)
            > 0.0,
        "aktive GPU-Messzeit erwartet: {summary}"
    );
    assert!(
        summary["hardware"]["energy_wh"].as_f64().unwrap_or(0.0) > 0.0,
        "geschätzte Energie (Wh) erwartet: {summary}"
    );
    assert!(
        summary["hardware"]["vram_max_bytes"].as_u64().unwrap_or(0) > 0,
        "Peak-VRAM erwartet: {summary}"
    );
    assert!(
        summary["overview"]["active_runtime_s"]
            .as_f64()
            .unwrap_or(0.0)
            > 0.0,
        "aktive Laufzeit erwartet: {summary}"
    );

    // 4. Nach dem Stopp bleibt der Sammler aus (kein weiterer Poll nach 1.1 s Pause)
    let before = app.dispatch("telemetry.read", Value::Null).await.unwrap()["samples"]
        .as_u64()
        .unwrap();
    tokio::time::sleep(Duration::from_millis(250)).await;
    let after = app.dispatch("telemetry.read", Value::Null).await.unwrap()["samples"]
        .as_u64()
        .unwrap();
    assert_eq!(
        after, before,
        "nach dem Stopp kein weiterer Hintergrund-Poll"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// PROC-015/AK2: `server.inspect` liefert den Speicherverbrauch des InfVR-Dienstes und
/// (bei laufendem Server) der Engine-Prozessgruppe sowie verwaltete Dateien.
#[tokio::test]
async fn proc_015_ak2_server_inspect_speicher_und_dateien() {
    use infvr_adapters::files::DataDirs;
    use infvr_adapters::secrets::MemoryStore;
    use infvr_adapters::telemetry::source_by_name;
    use infvr_daemon::app::App;
    use infvr_daemon::supervisor::{Supervisor, SupervisorConfig};

    let root = std::env::temp_dir().join(format!("infvr-inspect-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dirs = DataDirs {
        config: root.join("config"),
        cache: root.join("cache"),
        data: root.join("data"),
    };
    let paths = Paths {
        runtime_dir: root.join("run"),
        state_dir: root.join("state"),
    };
    let app = App::with_secrets(
        dirs,
        paths,
        Supervisor::new(SupervisorConfig::default()),
        Box::new(MemoryStore::default()),
    );
    app.set_telemetry_source(source_by_name("none").unwrap());

    // Im Leerlauf: InfVR-Prozess hat RSS > 0, engine_process ist null
    let idle = app.dispatch("server.inspect", Value::Null).await.unwrap();
    assert!(idle["infvr_process"]["rss_bytes"].as_u64().unwrap() > 0);
    assert!(idle["engine_process"].is_null());

    // Mit laufendem Server: engine_process hat PID, Namen und RSS > 0
    let reg = app
        .dispatch(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Mock" }),
        )
        .await
        .unwrap();
    let engine: Uuid = serde_json::from_value(reg["installation"]["id"].clone()).unwrap();
    let preset = make_preset(engine, "InspectTest", "inspecttest");
    app.dispatch("server.start", json!({ "preset": preset }))
        .await
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let st = app.dispatch("status", Value::Null).await.unwrap();
        if st["state"]["state"] == "ready" {
            break;
        }
        assert!(Instant::now() < deadline, "Server nicht bereit: {st}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    let running = app.dispatch("server.inspect", Value::Null).await.unwrap();
    assert!(running["engine_process"]["pid"].as_u64().unwrap() > 0);
    assert!(running["engine_process"]["rss_bytes"].as_u64().unwrap() > 0);
    assert!(running["engine_process"]["threads"].as_u64().unwrap() >= 1);

    app.dispatch("stop", Value::Null).await.unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// STAT-004/AK3: `settings.get`/`settings.set` melden die aktuelle Größe von
/// `analytics.jsonl` an der Aufbewahrungsfrist; ohne Datei ist sie 0.
#[tokio::test]
async fn stat_004_ak3_speicherbelegung_an_der_aufbewahrungsfrist() {
    // Ohne jede Statistik: 0, keine Datei
    let mut leer = Env::new("belegung-leer");
    leer.extra = vec!["--telemetry".into(), "none".into()];
    let mut c = leer.client().await;
    let resp: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(resp["analytics_storage_bytes"], json!(0));
    assert!(!leer.analytics_file().exists());
    drop(c);
    leer.stop_daemon();

    // Nach einer Anfrage: die gemeldete Größe ist die tatsächliche Dateigröße
    let mut env = Env::new("belegung");
    env.extra = vec!["--telemetry".into(), "none".into()];
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let alpha = make_preset(engine, "Alpha", "alpha");
    let _: Value = c
        .call("presets.save", json!({ "preset": alpha }))
        .await
        .unwrap();
    let port = enable_gateway(&mut c).await;
    let (status, _) = post_chat(
        port,
        &json!({
            "model": "alpha",
            "stream": false,
            "messages": [{ "role": "user", "content": "Hallo" }]
        }),
        None,
    )
    .await;
    assert_eq!(status, 200);

    let file = env.analytics_file();
    let deadline = Instant::now() + Duration::from_secs(5);
    while std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0) == 0 {
        assert!(Instant::now() < deadline, "Statistikdatei bleibt leer");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let resp: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(
        resp["analytics_storage_bytes"],
        json!(std::fs::metadata(&file).unwrap().len()),
        "gemeldete Größe muss der Dateigröße entsprechen"
    );
    assert!(resp["analytics_storage_bytes"].as_u64().unwrap() > 0);

    // Auch nach Änderung der Frist trägt die Antwort die aktuelle Größe
    let resp: Value = c
        .call(
            "settings.set",
            json!({ "key": "analytics_retention_days", "value": 30 }),
        )
        .await
        .unwrap();
    assert_eq!(resp["settings"]["analytics_retention_days"], json!(30));
    assert_eq!(
        resp["analytics_storage_bytes"],
        json!(std::fs::metadata(&file).unwrap().len())
    );
}
