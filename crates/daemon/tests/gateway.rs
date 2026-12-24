//! Modell-Endpunkt im Dienst (Spec v1.6, GW-001 bis GW-014, CMD-008), gegen die simulierte
//! Engine. Die Regeln der Wechsel selbst prüft `crates/core/tests/gateway.rs` ohne E/A.

#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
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

/// Freier Port unterhalb des Bereichs für ausgehende Verbindungen (unter Linux ab 32768), den
/// kein anderer Aufruf dieses Testprogramms erhalten hat. Einen Port aus dem flüchtigen Bereich
/// (`bind` auf Port 0) kann jede ausgehende Verbindung eines parallel laufenden Dienstes belegen,
/// bevor die Engine an ihn bindet; der Start scheitert dann mit „Port … bereits belegt“.
fn free_port() -> u16 {
    use std::sync::atomic::{AtomicU16, Ordering};
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let start = 20_000 + (std::process::id() % 8_000) as u16;
    let _ = NEXT.compare_exchange(0, start, Ordering::SeqCst, Ordering::SeqCst);
    loop {
        let port = NEXT.fetch_add(1, Ordering::SeqCst);
        assert!(port < 32_768, "keine freien Ports unterhalb von 32768");
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

struct Env {
    root: PathBuf,
    paths: Paths,
    pid: Option<u32>,
    /// Kennzeichen in den Argumenten der Engines dieses Tests
    marker: String,
    /// weitere Argumente des Dienstes
    extra: Vec<String>,
}

impl Env {
    fn new(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("infvr-gw-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Env {
            paths: Paths {
                runtime_dir: root.join("run"),
                state_dir: root.join("state"),
            },
            root,
            pid: None,
            marker: format!("--gw-marke={}-{name}", std::process::id()),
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

    /// Prozesse der simulierten Engine dieses Tests
    fn engines_alive(&self) -> usize {
        engines_alive(&self.marker)
    }
}

/// Lebende Prozesse der simulierten Engine mit diesem Kennzeichen
fn engines_alive(marker: &str) -> usize {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return 0;
    };
    dir.flatten()
        .filter_map(|e| std::fs::read(e.path().join("cmdline")).ok())
        .filter(|c| {
            let text = String::from_utf8_lossy(c);
            text.contains("mock-engine") && text.contains(marker)
        })
        .count()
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

/// Standard-Preset der simulierten Engine für Modell `model`, mit Modellnamen `model`.
fn standard(env: &Env, engine: Uuid, model: &str, extra: &[&str]) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), format!("Preset {model}"), engine);
    p.settings.model_ref = Some(format!("/modelle/{model}"));
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    p.settings
        .set(ParamPath::top("--served-model-name"), json!([model]));
    p.settings.raw_extra = extra.iter().map(|s| s.to_string()).collect();
    p.settings.raw_extra.push(env.marker.clone());
    p.default_for_model = true;
    p
}

async fn save(c: &mut Client, p: &ServerPreset) {
    let _: Value = c
        .call("presets.save", json!({ "preset": p }))
        .await
        .unwrap();
}

async fn set(c: &mut Client, key: &str, value: Value) -> Value {
    c.call("settings.set", json!({ "key": key, "value": value }))
        .await
        .unwrap()
}

async fn status(c: &mut Client) -> Value {
    c.call("gateway.status", Value::Null).await.unwrap()
}

/// Schaltet den Modell-Endpunkt an einem freien Port ein und gibt den Port zurück.
async fn enable(c: &mut Client) -> u16 {
    let port = free_port();
    set(c, "gateway_port", json!(port)).await;
    set(c, "gateway_enabled", json!(true)).await;
    let deadline = Instant::now() + Duration::from_secs(5);
    while tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .is_err()
    {
        assert!(Instant::now() < deadline, "Endpunkt lauscht nicht");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    port
}

async fn wait_kind(c: &mut Client, kind: StateKind) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(15);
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

/// Antwort einer HTTP-Anfrage; der Körper ist bei `chunked` bereits entpackt.
#[derive(Debug)]
struct Answer {
    status: u16,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
    /// Zeitpunkte der empfangenen Stücke ab dem Senden
    chunks: Vec<Duration>,
    /// Körper vollständig: ohne Stückelung oder mit abschließendem leeren Stück
    complete: bool,
}

impl Answer {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|_| panic!("{}", self.text()))
    }
}

async fn http(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Answer {
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
        head.push_str(&format!("Host: 127.0.0.1:{port}\r\n"));
    }
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let sent = Instant::now();
    s.write_all(head.as_bytes()).await.unwrap();
    s.write_all(body).await.unwrap();
    let mut raw = Vec::new();
    let mut chunks = Vec::new();
    let mut buf = vec![0u8; 65_536];
    loop {
        let n = s.read(&mut buf).await.unwrap_or(0);
        if n == 0 {
            break;
        }
        chunks.push(sent.elapsed());
        raw.extend_from_slice(&buf[..n]);
    }
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or_else(|| panic!("keine Antwort: {:?}", String::from_utf8_lossy(&raw)));
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let mut lines = head.lines();
    let status = lines
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let headers: BTreeMap<String, String> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    let mut body = raw[split + 4..].to_vec();
    let mut complete = true;
    if headers.get("transfer-encoding").map(String::as_str) == Some("chunked") {
        complete = false;
        let mut out = Vec::new();
        let mut rest = &body[..];
        while let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") {
            let size = usize::from_str_radix(std::str::from_utf8(&rest[..pos]).unwrap().trim(), 16)
                .unwrap_or(0);
            if size == 0 {
                complete = true;
                break;
            }
            out.extend_from_slice(&rest[pos + 2..pos + 2 + size]);
            rest = &rest[pos + 2 + size + 2..];
        }
        body = out;
    }
    Answer {
        status,
        headers,
        body,
        chunks,
        complete,
    }
}

fn chat(model: &str) -> Vec<u8> {
    json!({"model": model, "stream": true, "messages": [{"role": "user", "content": "Hallo"}]})
        .to_string()
        .into_bytes()
}

async fn ask(port: u16, model: &str) -> Answer {
    http(
        port,
        "POST",
        "/v1/chat/completions",
        &[("Content-Type", "application/json")],
        &chat(model),
    )
    .await
}

/// Inhalt der Stücke einer gestreamten Antwort
fn tokens(a: &Answer) -> (String, Vec<String>) {
    let mut text = String::new();
    let mut models = Vec::new();
    for line in a.text().lines() {
        let Some(data) = line.strip_prefix("data: ") else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        if let Some(m) = v["model"].as_str() {
            models.push(m.to_string());
        }
        if let Some(t) = v["choices"][0]["delta"]["content"].as_str() {
            text.push_str(t);
        }
    }
    models.dedup();
    (text, models)
}

/// GW-001/AK1, AK2, AK5, DIST-005/AK3: In der Vorgabe aus und ohne Port; eingeschaltet nur
/// an 127.0.0.1; ein belegter Port lässt ihn aus und nennt die Ursache.
#[tokio::test]
async fn gw_001_ak1_ak2_ak5_ein_und_aus() {
    let mut env = Env::new("schalter");
    let mut c = env.client().await;
    let s = status(&mut c).await;
    assert_eq!(s["enabled"], false);
    assert_eq!(s["address"], Value::Null);
    assert_eq!(s["state"]["kind"], "off");
    let settings: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(settings["settings"]["gateway_port"], 8788);
    assert!(
        listening_ports(env.pid.unwrap()).is_empty(),
        "kein Port in der Vorgabe"
    );

    let port = enable(&mut c).await;
    let s = status(&mut c).await;
    assert_eq!(s["address"], format!("http://127.0.0.1:{port}/v1"));
    assert_eq!(s["error"], Value::Null);
    let bound = listening_ports(env.pid.unwrap());
    assert_eq!(
        bound,
        vec![(String::from("0100007F"), port)],
        "nur Loopback"
    );

    // AK5: Port belegt
    let busy = TcpListener::bind("127.0.0.1:0").unwrap();
    let busy_port = busy.local_addr().unwrap().port();
    set(&mut c, "gateway_port", json!(busy_port)).await;
    let s = status(&mut c).await;
    assert_eq!(s["address"], Value::Null);
    let error = s["error"].as_str().unwrap();
    assert!(error.contains(&busy_port.to_string()), "{error}");
    assert!(error.contains("belegt"), "{error}");
    assert!(
        tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_err()
    );

    set(&mut c, "gateway_enabled", json!(false)).await;
    assert!(listening_ports(env.pid.unwrap()).is_empty());
    assert_eq!(status(&mut c).await["state"]["kind"], "off");
}

/// Lauschende TCP-Sockets des Prozesses: (Adresse in Hex, Port)
fn listening_ports(pid: u32) -> Vec<(String, u16)> {
    let inodes: Vec<String> = std::fs::read_dir(format!("/proc/{pid}/fd"))
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read_link(e.path()).ok())
        .filter_map(|l| {
            l.to_string_lossy()
                .strip_prefix("socket:[")
                .map(|s| s.trim_end_matches(']').to_string())
        })
        .collect();
    let mut out = vec![];
    for table in ["tcp", "tcp6"] {
        let text = std::fs::read_to_string(format!("/proc/{pid}/net/{table}")).unwrap_or_default();
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() > 9 && f[3] == "0A" && inodes.iter().any(|i| i == f[9]) {
                let (addr, port) = f[1].split_once(':').unwrap();
                out.push((addr.to_string(), u16::from_str_radix(port, 16).unwrap()));
            }
        }
    }
    out
}

/// GW-002/AK1, AK3, CMD-008/AK1: `GET /v1/models` nennt die Namen aller Presets, ohne einen
/// Server zu starten; je Modell höchstens ein Standard.
/// GW-002/AK2: Jeder Name der Liste führt zu seinem Preset.
#[tokio::test]
async fn gw_002_ak1_ak2_ak3_cmd_008_ak1_liste() {
    let mut env = Env::new("liste");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let mut a = standard(&env, engine, "alpha", &[]);
    a.aliases = vec!["a1".into()];
    save(&mut c, &a).await;
    save(&mut c, &standard(&env, engine, "beta", &[])).await;
    // zweites Preset für alpha, als Standard markiert: hebt die Markierung von a auf
    let mut a2 = standard(&env, engine, "alpha", &[]);
    a2.name = "Alpha lang".into();
    a2.settings
        .set(ParamPath::top("--served-model-name"), json!(["alpha-lang"]));
    save(&mut c, &a2).await;
    let list: Value = c.call("presets.list", Value::Null).await.unwrap();
    let all: Vec<Value> = list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["presets"].as_array().unwrap().clone())
        .collect();
    let marked: Vec<&str> = all
        .iter()
        .filter(|p| p["default_for_model"] == true)
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(marked.len(), 2, "{marked:?}");
    assert!(marked.contains(&"Alpha lang") && marked.contains(&"Preset beta"));

    let port = enable(&mut c).await;
    let a = http(port, "GET", "/v1/models", &[], b"").await;
    assert_eq!(a.status, 200);
    let ids: Vec<String> = a.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids, vec!["a1", "alpha", "alpha-lang", "beta"]);
    assert_eq!(a.json()["object"], "list");
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);
    assert_eq!(env.engines_alive(), 0);

    for (name, preset) in [
        ("alpha-lang", "Alpha lang"),
        ("beta", "Preset beta"),
        ("a1", "Preset alpha"),
        ("alpha", "Preset alpha"),
    ] {
        let answer = ask(port, name).await;
        assert_eq!(answer.status, 200, "{name}: {}", answer.text());
        assert_eq!(tokens(&answer).1, vec![name.to_string()]);
        assert_eq!(status(&mut c).await["state"]["preset"], preset);
    }
    c.stop().await.unwrap();
}

/// GW-002/AK1: `GET /v1/models` nennt die bekannte Kontextlänge (`max_model_len`,
/// `context_length`, `context_window`) für Presets, den festen Namen und `active`.
#[tokio::test]
async fn gw_002_ak1_kontextlaenge_in_models() {
    let mut env = Env::new("models-ctx");
    let mut c = env.client().await;
    let engine_cfg = register(&mut c, "mock-config").await;
    let engine_cli = register(&mut c, "mock").await;

    let mut p_rad = ServerPreset::new(Uuid::new_v4(), "Qwen3.8", engine_cfg);
    p_rad.aliases = vec!["qwen38".into()];
    p_rad
        .settings
        .set(ParamPath::section("server", "port"), json!(free_port()));
    p_rad.settings.set(
        ParamPath::instance("models", "qwen38", "path"),
        json!("/m/qwen38"),
    );
    p_rad.settings.set(
        ParamPath::instance("models", "qwen38", "max-model-len"),
        json!(160_000),
    );
    save(&mut c, &p_rad).await;

    let mut p_llama = standard(&env, engine_cli, "gguf", &[]);
    p_llama.aliases = vec!["gguf".into()];
    p_llama
        .settings
        .set(ParamPath::top("--ctx-size"), json!(65_536));
    p_llama
        .settings
        .set(ParamPath::top("--n-predict"), json!(16_384));
    save(&mut c, &p_llama).await;

    let mut p_plain = standard(&env, engine_cli, "plain", &[]);
    p_plain.aliases = vec!["plain".into()];
    save(&mut c, &p_plain).await;

    let port = enable(&mut c).await;
    set_target(&mut c, Some(p_rad.id), false).await.unwrap();

    let list = http(port, "GET", "/v1/models", &[], b"").await.json();
    let by_id = |id: &str| {
        list["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("{id} fehlt in {list}"))
    };
    for id in ["qwen38", "local-default"] {
        let m = by_id(id);
        assert_eq!(m["max_model_len"], 160_000, "{id}: {m}");
        assert_eq!(m["context_length"], 160_000, "{id}: {m}");
        assert_eq!(m["context_window"], 160_000, "{id}: {m}");
        assert_eq!(m["contextWindow"], 160_000, "{id}: {m}");
        assert_eq!(m["max_output_tokens"], 32_768, "{id}: {m}");
        assert_eq!(m["max_completion_tokens"], 32_768, "{id}: {m}");
        assert_eq!(m["max_tokens"], 32_768, "{id}: {m}");
        assert_eq!(m["maxTokens"], 32_768, "{id}: {m}");
    }
    let m_llama = by_id("gguf");
    assert_eq!(m_llama["max_model_len"], 65_536);
    assert_eq!(m_llama["context_length"], 65_536);
    assert_eq!(m_llama["context_window"], 65_536);
    assert_eq!(m_llama["contextWindow"], 65_536);
    assert_eq!(m_llama["max_output_tokens"], 16_384);
    assert_eq!(m_llama["max_completion_tokens"], 16_384);
    assert_eq!(m_llama["max_tokens"], 16_384);
    assert_eq!(m_llama["maxTokens"], 16_384);
    let m_plain = by_id("plain");
    assert!(m_plain.get("max_model_len").is_none(), "{m_plain}");
    assert!(m_plain.get("context_length").is_none(), "{m_plain}");
    assert!(m_plain.get("max_output_tokens").is_none(), "{m_plain}");
    assert!(m_plain.get("maxTokens").is_none(), "{m_plain}");

    // Läuft `qwen38`, erbt auch `active` Kontext- und Ausgabelänge.
    let ans = ask(port, "qwen38").await;
    assert_eq!(ans.status, 200, "{}", ans.text());
    let list_running = http(port, "GET", "/v1/models", &[], b"").await.json();
    let active = list_running["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "active")
        .unwrap();
    assert_eq!(active["max_model_len"], 160_000);
    assert_eq!(active["context_length"], 160_000);
    assert_eq!(active["context_window"], 160_000);
    assert_eq!(active["contextWindow"], 160_000);
    assert_eq!(active["max_output_tokens"], 32_768);
    assert_eq!(active["max_completion_tokens"], 32_768);
    assert_eq!(active["max_tokens"], 32_768);
    assert_eq!(active["maxTokens"], 32_768);
    c.stop().await.unwrap();
}

/// GW-003/AK2: Doppelt eingetragene Namen verhindern das Speichern; beide Presets werden
/// genannt, gleich ob eines als Standard markiert ist.
#[tokio::test]
async fn gw_003_ak2_doppelte_namen() {
    let mut env = Env::new("doppelt");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let mut a = standard(&env, engine, "alpha", &[]);
    a.aliases = vec!["coder".into()];
    save(&mut c, &a).await;
    let mut b = standard(&env, engine, "beta", &[]);
    b.aliases = vec!["coder".into()];
    let err = c
        .call::<Value>("presets.save", json!({ "preset": b }))
        .await
        .unwrap_err();
    let ClientError::Remote(e) = err else {
        panic!("{err}")
    };
    assert_eq!(e.kind, ErrorKind::NotAllowed);
    assert!(e.message.contains("coder"), "{}", e.message);
    assert!(
        e.message.contains("Preset alpha") && e.message.contains("Preset beta"),
        "{}",
        e.message
    );
    b.default_for_model = false;
    assert!(
        c.call::<Value>("presets.save", json!({ "preset": b }))
            .await
            .is_err()
    );
    b.aliases = vec!["coder-2".into()];
    save(&mut c, &b).await;
}

/// Presets wie in der Oberfläche
async fn presets(c: &mut Client) -> Vec<ServerPreset> {
    let list: Value = c.call("presets.list", Value::Null).await.unwrap();
    list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["presets"].as_array().unwrap().clone())
        .map(|p| serde_json::from_value(p).unwrap())
        .collect()
}

/// GW-003/AK1, AK6, AK7, GW-004/AK7: Zwei Presets desselben Modells, ohne Markierung und ohne
/// Angabe eines Namens: Beide sind sofort erreichbar, und eine Anfrage wechselt zwischen ihnen.
/// Der vergebene Name steht in der Datei und übersteht ein Umbenennen. Der Pfad, den beide
/// tragen, ist mehrdeutig und nennt ihre Modellnamen; mit Standard-Preset entscheidet dieses.
#[tokio::test]
async fn gw_003_ak1_ak6_ak7_gw_004_ak7_zwei_presets_eines_modells() {
    let mut env = Env::new("zweivorlagen");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let plain = |name: &str| {
        let mut p = ServerPreset::new(Uuid::new_v4(), name, engine);
        p.settings.model_ref = Some("/modelle/Qwen4-35B".into());
        p.settings.set(ParamPath::top("--port"), json!(free_port()));
        p.settings.raw_extra = vec![env.marker.clone()];
        p
    };
    let (short, long) = (plain("Kurzer Kontext"), plain("Langer Kontext"));
    save(&mut c, &short).await;
    save(&mut c, &long).await;
    let names: BTreeMap<String, Vec<String>> = presets(&mut c)
        .await
        .into_iter()
        .map(|p| (p.name, p.aliases))
        .collect();
    assert_eq!(names["Kurzer Kontext"], ["qwen4-35b"]);
    assert_eq!(names["Langer Kontext"], ["langer-kontext"]);

    let port = enable(&mut c).await;
    assert_eq!(models(port).await, ["langer-kontext", "qwen4-35b"]);
    for (name, preset) in [
        ("qwen4-35b", "Kurzer Kontext"),
        ("langer-kontext", "Langer Kontext"),
        ("qwen4-35b", "Kurzer Kontext"),
    ] {
        let a = ask(port, name).await;
        assert_eq!(a.status, 200, "{name}: {}", a.text());
        assert_eq!(status(&mut c).await["state"]["preset"], preset);
        assert_eq!(env.engines_alive(), 1);
    }

    let a = ask(port, "/modelle/Qwen4-35B").await;
    assert_eq!(a.status, 404, "{}", a.text());
    assert!(
        a.text().contains("qwen4-35b") && a.text().contains("langer-kontext"),
        "{}",
        a.text()
    );

    // umbenennen und als Standard markieren: Name bleibt, der Pfad führt zum Standard
    let mut renamed = presets(&mut c)
        .await
        .into_iter()
        .find(|p| p.id == long.id)
        .unwrap();
    renamed.name = "Umbenannt".into();
    renamed.default_for_model = true;
    save(&mut c, &renamed).await;
    assert_eq!(
        models(port).await,
        ["langer-kontext", "qwen4-35b", "active"]
    );
    let a = ask(port, "/modelle/Qwen4-35B").await;
    assert_eq!(a.status, 200, "{}", a.text());
    assert_eq!(status(&mut c).await["state"]["preset"], "Umbenannt");
    c.stop().await.unwrap();
}

/// GW-003/AK6: Eine Preset-Datei ohne Modellnamen (von Hand angelegt oder älter) ist unter dem
/// Namen erreichbar, den sie beim Speichern bekäme; die Datei bleibt unverändert.
#[tokio::test]
async fn gw_003_ak6_datei_ohne_modellnamen() {
    let mut env = Env::new("ohnename");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let mut p = ServerPreset::new(Uuid::new_v4(), "Von Hand", engine);
    p.settings.model_ref = Some("/modelle/glm".into());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    p.settings.raw_extra = vec![env.marker.clone()];
    save(&mut c, &p).await;
    // den vergebenen Namen wieder aus der Datei nehmen
    let file = find_file(&env.root, &format!("{}.toml", p.id)).expect("Preset-Datei");
    let text = std::fs::read_to_string(&file).unwrap();
    let old: String = text
        .lines()
        .filter(|l| !l.starts_with("aliases"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(text, old);
    std::fs::write(&file, &old).unwrap();

    let port = enable(&mut c).await;
    assert_eq!(models(port).await, ["glm"]);
    let a = ask(port, "glm").await;
    assert_eq!(a.status, 200, "{}", a.text());
    assert_eq!(presets(&mut c).await[0].aliases, ["glm"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
    c.stop().await.unwrap();
}

/// START-003/AK8: Die Testanfrage geht unter dem Modellnamen über den Modell-Endpunkt, startet
/// dabei das Preset und liefert die Antwort; ohne Endpunkt sagt der Dienst das.
#[tokio::test]
async fn start_003_ak8_testanfrage() {
    let mut env = Env::new("testanfrage");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    let ask = json!({ "model": "alpha", "prompt": "Hallo" });
    let e = c
        .call::<Value>("gateway.test", ask.clone())
        .await
        .unwrap_err();
    assert!(e.to_string().contains("ausgeschaltet"), "{e}");
    enable(&mut c).await;
    let r: Value = c.call("gateway.test", ask).await.unwrap();
    assert_eq!(r["text"], "Hallo aus der Mock-Engine.", "{r}");
    assert_eq!(status(&mut c).await["state"]["preset"], "Preset alpha");
    let e = c
        .call::<Value>(
            "gateway.test",
            json!({ "model": "gibtsnicht", "prompt": "x" }),
        )
        .await
        .unwrap_err();
    assert!(e.to_string().contains("gibtsnicht"), "{e}");
    c.stop().await.unwrap();
}

/// erste Datei dieses Namens unterhalb von `dir`
fn find_file(dir: &Path, name: &str) -> Option<std::path::PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let path = e.path();
        if path.is_dir() {
            if let Some(hit) = find_file(&path, name) {
                return Some(hit);
            }
        } else if e.file_name() == name {
            return Some(path);
        }
    }
    None
}

/// GW-001/AK3, AK4, GW-004/AK1, AK3, AK4, AK5, GW-003/AK1, AK3, GW-012/AK2, AK4: Ein Client,
/// der nur Adresse und Modellnamen kennt, erhält die Antwort der Engine; ein anderer Name
/// wechselt das Modell; das laufende wird nicht neu gestartet.
#[tokio::test]
async fn gw_004_ak1_ak3_ak4_wechsel_auf_anfrage() {
    let mut env = Env::new("wechsel");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let mut a = standard(&env, engine, "alpha", &[]);
    a.aliases = vec!["schnell".into()];
    let b = standard(&env, engine, "beta", &[]);
    save(&mut c, &a).await;
    save(&mut c, &b).await;
    let port = enable(&mut c).await;

    // AK3: kein Server läuft
    let answer = ask(port, "alpha").await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert_eq!(
        tokens(&answer),
        ("Hallo aus der Mock-Engine.".into(), vec!["alpha".into()])
    );
    let snap = c.status().await.unwrap();
    let run = snap.run.clone().unwrap();
    assert_eq!(run.preset_id, Some(a.id.to_string()));
    let pid = match snap.state {
        infvr_core::state::ServerState::Ready { pid, .. } => pid,
        other => panic!("{other:?}"),
    };
    // GW-001/AK3: dieselbe Antwort wie direkt bei der Engine
    let engine_port: u16 = run
        .endpoint_url
        .rsplit(':')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let direct = ask(engine_port, "alpha").await;
    assert_eq!(direct.body, answer.body);
    // GW-003/AK3: die Engine nimmt den Alias an; AK4 der Engine: ohne Neustart
    let alias = ask(port, "schnell").await;
    assert_eq!(alias.status, 200, "{}", alias.text());
    assert_eq!(tokens(&alias).1, vec!["schnell".to_string()]);
    assert!(run.command_line.contains("schnell"), "{}", run.command_line);
    match c.status().await.unwrap().state {
        infvr_core::state::ServerState::Ready { pid: same, .. } => assert_eq!(same, pid),
        other => panic!("{other:?}"),
    }
    // GW-001/AK4: der Port der Engine bleibt direkt erreichbar
    assert_eq!(
        http(engine_port, "GET", "/health", &[], b"").await.status,
        200
    );

    // AK1: Wechsel zu beta
    let answer = ask(port, "beta").await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert_eq!(tokens(&answer).1, vec!["beta".to_string()]);
    let snap = c.status().await.unwrap();
    assert_eq!(snap.run.as_ref().unwrap().preset_id, Some(b.id.to_string()));
    assert_eq!(env.engines_alive(), 1);
    // GW-012/AK4: abgesetzte Zeile im Terminal des neuen Servers
    let banner = snap
        .lines
        .iter()
        .find(|l| l.contains("Modell-Endpunkt"))
        .unwrap_or_else(|| panic!("{:?}", snap.lines));
    assert!(banner.contains("beta"), "{banner}");
    // GW-012/AK2: die letzten Wechsel mit Zeitpunkt, Auslöser, Dauer und Ergebnis
    let s = status(&mut c).await;
    let history = s["history"].as_array().unwrap();
    let last = history.last().unwrap();
    assert_eq!(last["trigger"], "beta");
    assert_eq!(last["to"], "Preset beta");
    assert_eq!(last["from"], "Preset alpha");
    assert!(last["duration_ms"].as_u64().is_some());
    assert_eq!(last["result"]["kind"], "ok");
    assert!(last["at"].as_str().unwrap().contains('T'));
    assert_eq!(s["state"]["kind"], "ready");
    assert_eq!(s["state"]["preset"], "Preset beta");
}

/// GW-004/AK2, AK6, GW-005/AK3, AK4: Viele Wechsel zwischen drei Modellen mit
/// gleichzeitigen Anfragen; fortlaufend geprüft lebt nie mehr als ein Engine-Prozess.
#[tokio::test]
async fn gw_004_ak2_ak6_nie_zwei_prozesse() {
    let mut env = Env::new("viele");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let models = ["eins", "zwei", "drei"];
    for m in models {
        // die alte Engine braucht etwas zum Beenden, die neue zum Starten
        let p = standard(
            &env,
            engine,
            m,
            &["--sigterm-delay-ms", "150", "--simulate-startup-ms", "200"],
        );
        save(&mut c, &p).await;
    }
    let port = enable(&mut c).await;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watcher = {
        let stop = stop.clone();
        let marker = env.marker.clone();
        std::thread::spawn(move || {
            let mut max = 0;
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                max = max.max(engines_alive(&marker));
                std::thread::sleep(Duration::from_millis(5));
            }
            max
        })
    };
    let mut handles = vec![];
    for round in 0..4 {
        for (i, m) in models.iter().enumerate() {
            for _ in 0..2 {
                let m = m.to_string();
                handles.push(tokio::spawn(
                    async move { (m.clone(), ask(port, &m).await) },
                ));
            }
            tokio::time::sleep(Duration::from_millis(30 * (i as u64 + round))).await;
        }
    }
    for h in handles {
        let (m, a) = h.await.unwrap();
        assert_eq!(a.status, 200, "{m}: {}", a.text());
        assert_eq!(tokens(&a).1, vec![m]);
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(watcher.join().unwrap(), 1, "nie zwei Engine-Prozesse");
    let s = status(&mut c).await;
    assert!(s["history"].as_array().unwrap().len() >= 3);
    assert_eq!(s["running"], 0);
    assert_eq!(s["waiting"], 0);
}

/// GW-006/AK2: Läuft eine Anfrage, wenn eine für ein anderes Modell eintrifft, wartet die
/// zweite, bis die erste zu Ende ist; die erste wird nicht abgebrochen.
#[tokio::test]
async fn gw_006_ak2_warten_bis_zum_ende() {
    let mut env = Env::new("warten");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(
        &mut c,
        &standard(&env, engine, "langsam", &["--simulate-response-ms", "8000"]),
    )
    .await;
    save(&mut c, &standard(&env, engine, "flink", &[])).await;
    let port = enable(&mut c).await;
    // flink laden und eine langsame Anfrage laufen lassen
    let first = ask(port, "flink").await;
    assert_eq!(first.status, 200);
    let slow = tokio::spawn(async move { ask(port, "langsam").await });
    let deadline = Instant::now() + Duration::from_secs(15);
    while status(&mut c).await["running"] != 1 {
        assert!(Instant::now() < deadline, "langsame Anfrage läuft nicht");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // während der langsamen Anfrage eine schnelle: sie muss warten
    let started = Instant::now();
    let fast = tokio::spawn(async move { ask(port, "flink").await });
    let deadline = Instant::now() + Duration::from_secs(5);
    while status(&mut c).await["waiting"] != 1 {
        assert!(Instant::now() < deadline, "schnelle Anfrage wartet nicht");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // die langsame Anfrage läuft ungestört zu Ende
    let slow = slow.await.unwrap();
    assert_eq!(slow.status, 200, "{}", slow.text());
    assert!(!slow.text().contains("Wechsel"), "{}", slow.text());
    assert_eq!(tokens(&slow).1, vec!["langsam".to_string()]);
    // die schnelle kommt erst nach dem Wechsel, nie vor dem Ende der langsamen
    let fast = fast.await.unwrap();
    assert_eq!(fast.status, 200, "{}", fast.text());
    assert_eq!(tokens(&fast).1, vec!["flink".to_string()]);
    assert!(
        started.elapsed() >= Duration::from_millis(6_000),
        "{:?}",
        started.elapsed()
    );
}

/// GW-007/AK1, AK3: Körper Byte für Byte, Methode, Pfad samt Abfrage, Status und
/// Kopfzeilen bleiben erhalten; jeder Pfad wird weitergereicht. Damit die Ausnahmen von
/// PROC-009/AK2 (der Endpunkt leitet nur unverändert durch) und ENG-016/AK3 (nur wer den
/// Endpunkt anspricht, geht über das Produkt).
#[tokio::test]
async fn gw_007_ak1_ak3_durchleitung() {
    let mut env = Env::new("durch");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    let port = enable(&mut c).await;
    let body = r#"{ "model" : "alpha", "x": [1, 2.50, "ä"],"y":"model"}"#.as_bytes();
    let a = http(
        port,
        "PUT",
        "/echo/irgendwas?a=1&b=%20",
        &[("X-Eigen", "Wert 1"), ("Authorization", "Bearer geheim")],
        body,
    )
    .await;
    assert_eq!(a.status, 200, "{}", a.text());
    assert_eq!(a.body, body.to_vec(), "Körper unverändert");
    assert_eq!(a.headers["x-echo-method"], "PUT");
    assert_eq!(a.headers["x-echo-path"], "/echo/irgendwas?a=1&b=%20");
    assert_eq!(a.headers["x-mock-custom"], "ja");
    let seen: Value = serde_json::from_str(&a.headers["x-echo-headers"]).unwrap();
    assert_eq!(seen["x-eigen"], "Wert 1");
    assert_eq!(seen["authorization"], "Bearer geheim");
    // Status der Engine
    let a = http(
        port,
        "POST",
        "/echo/status/418",
        &[],
        br#"{"model":"alpha"}"#,
    )
    .await;
    assert_eq!(a.status, 418);
    let a = http(port, "POST", "/gibt/es/nicht", &[], br#"{"model":"alpha"}"#).await;
    assert_eq!(a.status, 404);
}

/// GW-003/AK4, GW-013/AK1: Wo die Engine keine weiteren Namen annimmt, wird nur `model`
/// ersetzt; alle Modelle eines Presets führen zu demselben Server ohne Neustart.
#[tokio::test]
async fn gw_003_ak4_gw_013_ak1_mehrere_modelle_eines_servers() {
    let mut env = Env::new("mehrere");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock-config").await;
    let mut p = ServerPreset::new(Uuid::new_v4(), "Zwei Modelle", engine);
    p.settings
        .set(ParamPath::section("server", "port"), json!(free_port()));
    p.settings.set(
        ParamPath::instance("models", "erstes", "path"),
        json!("/m/a"),
    );
    p.settings.set(
        ParamPath::instance("models", "zweites", "path"),
        json!("/m/b"),
    );
    p.aliases = vec!["beide".into()];
    p.default_for_model = true;
    save(&mut c, &p).await;
    let port = enable(&mut c).await;
    let models = http(port, "GET", "/v1/models", &[], b"").await.json();
    let ids: Vec<&str> = models["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["beide", "erstes", "zweites"]);
    let a = ask(port, "erstes").await;
    assert_eq!(a.status, 200, "{}", a.text());
    let pid = c.status().await.unwrap().state;
    let b = ask(port, "zweites").await;
    assert_eq!(tokens(&b).1, vec!["zweites".to_string()]);
    // der Alias kennt die Engine nicht: ersetzt durch den ersten Namen des Presets
    let alias = ask(port, "beide").await;
    assert_eq!(alias.status, 200, "{}", alias.text());
    assert_eq!(tokens(&alias).1, vec!["erstes".to_string()]);
    assert_eq!(c.status().await.unwrap().state, pid, "kein Neustart");
    assert!(status(&mut c).await["history"].as_array().unwrap().len() <= 1);

    // GW-013/AK4: ein Modell in einem anderen Preset – Wechsel nach GW-004
    let mut other = ServerPreset::new(Uuid::new_v4(), "Drittes", engine);
    other
        .settings
        .set(ParamPath::section("server", "port"), json!(free_port()));
    other.settings.set(
        ParamPath::instance("models", "drittes", "path"),
        json!("/m/c"),
    );
    other.default_for_model = true;
    save(&mut c, &other).await;
    let third = ask(port, "drittes").await;
    assert_eq!(third.status, 200, "{}", third.text());
    assert_eq!(tokens(&third).1, vec!["drittes".to_string()]);
    let s = status(&mut c).await;
    assert_eq!(s["state"]["preset"], "Drittes");
    let last = s["history"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["from"], "Zwei Modelle", "{last}");
    assert_eq!(last["to"], "Drittes");
    c.stop().await.unwrap();
}

/// GW-007/AK2: Eine gestreamte Antwort kommt Stück für Stück an, nicht am Ende gesammelt.
/// GW-014/AK2: Zwischen dem ersten Byte der Engine und dem beim Client liegen höchstens
/// 5 ms (Mittel über mehrere Anfragen gegen die simulierte Engine).
#[tokio::test]
async fn gw_007_ak2_gw_014_ak2_stueckweise_und_schnell() {
    let mut env = Env::new("strom");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    let port = enable(&mut c).await;
    let warm = ask(port, "alpha").await;
    assert_eq!(warm.status, 200);
    let engine_port: u16 = c
        .status()
        .await
        .unwrap()
        .run
        .unwrap()
        .endpoint_url
        .rsplit(':')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let a = ask(port, "alpha").await;
    // fünf Tokens im Abstand von 30 ms: mehrere Stücke, über die Zeit verteilt
    assert!(a.chunks.len() >= 4, "{:?}", a.chunks);
    assert!(
        *a.chunks.last().unwrap() - a.chunks[0] >= Duration::from_millis(100),
        "{:?}",
        a.chunks
    );
    let mut via = vec![];
    let mut direct = vec![];
    for _ in 0..10 {
        via.push(ask(port, "alpha").await.chunks[0]);
        direct.push(ask(engine_port, "alpha").await.chunks[0]);
    }
    via.sort();
    direct.sort();
    let extra = via[5].saturating_sub(direct[5]);
    eprintln!(
        "MESSUNG GW-014/AK2 zusätzlicher Zeitbedarf bis zum ersten Byte: {:.2} ms",
        extra.as_secs_f64() * 1e3
    );
    assert!(extra <= Duration::from_millis(5), "{extra:?}");
}

/// GW-007/AK5, AK7: Ohne Modellangabe an den laufenden Server, ohne Server 503; zu große
/// Körper 413.
#[tokio::test]
async fn gw_007_ak5_ak7_ohne_modell_und_zu_gross() {
    let mut env = Env::new("ohne");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    let port = enable(&mut c).await;
    let a = http(port, "GET", "/health", &[], b"").await;
    assert_eq!(a.status, 503);
    assert!(a.json()["error"]["message"].as_str().is_some());
    assert_eq!(ask(port, "alpha").await.status, 200);
    assert_eq!(http(port, "GET", "/health", &[], b"").await.status, 200);
    set(&mut c, "gateway_max_body_mib", json!(1)).await;
    let big = vec![b' '; 1_100_000];
    let a = http(port, "POST", "/v1/chat/completions", &[], &big).await;
    assert_eq!(a.status, 413);
}

/// GW-007/AK6: Schließt der Client, endet die Anfrage an die Engine.
#[tokio::test]
async fn gw_007_ak6_abbruch_durch_den_client() {
    let mut env = Env::new("abbruch");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(
        &mut c,
        &standard(&env, engine, "alpha", &["--simulate-response-ms", "20000"]),
    )
    .await;
    let port = enable(&mut c).await;
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let body = chat("alpha");
    let head = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).await.unwrap();
    s.write_all(&body).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while status(&mut c).await["running"] != 1 {
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    drop(s);
    let deadline = Instant::now() + Duration::from_secs(3);
    while status(&mut c).await["running"] != 0 {
        assert!(Instant::now() < deadline, "Anfrage läuft weiter");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// GW-008/AK1, AK5: Unbekannter Name: 404 in der Form der OpenAI-Schnittstelle mit den
/// erreichbaren Namen; nichts wird gestartet.
#[tokio::test]
async fn gw_008_ak1_ak5_unbekannter_name() {
    let mut env = Env::new("unbekannt");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    save(&mut c, &standard(&env, engine, "beta", &[])).await;
    let port = enable(&mut c).await;
    let a = ask(port, "Alpha").await;
    assert_eq!(a.status, 404);
    assert!(a.headers["content-type"].starts_with("application/json"));
    let e = &a.json()["error"];
    let msg = e["message"].as_str().unwrap();
    assert!(
        msg.contains("Alpha") && msg.contains("alpha") && msg.contains("beta"),
        "{msg}"
    );
    assert!(e["type"].is_string(), "{e}");
    assert!(!e["code"].is_null(), "{e}");
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);
}

/// GW-008/AK3: Scheitert der Start, erhalten die Wartenden 503 mit der letzten Meldung der
/// Engine; das vorherige Modell startet nicht von selbst.
#[tokio::test]
async fn gw_008_ak3_start_scheitert() {
    let mut env = Env::new("scheitert");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "gut", &[])).await;
    save(
        &mut c,
        &standard(
            &env,
            engine,
            "kaputt",
            &["--simulate-crash", "3", "--simulate-startup-ms", "5000"],
        ),
    )
    .await;
    let port = enable(&mut c).await;
    assert_eq!(ask(port, "gut").await.status, 200);
    let a = ask(port, "kaputt").await;
    assert_eq!(a.status, 503, "{}", a.text());
    let msg = a.json()["error"]["message"].as_str().unwrap().to_string();
    assert!(msg.contains("simulierter Absturz"), "{msg}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let kind = c.status().await.unwrap().state.kind();
    assert!(
        matches!(kind, StateKind::Crashed | StateKind::Idle),
        "{kind:?}"
    );
    assert_eq!(env.engines_alive(), 0);
    let s = status(&mut c).await;
    assert_eq!(
        s["history"].as_array().unwrap().last().unwrap()["result"]["kind"],
        "failed"
    );
}

/// GW-008/AK4: Mit „sofort antworten" erhalten Anfragen während eines Wechsels 503 mit
/// `Retry-After`.
#[tokio::test]
async fn gw_008_ak4_retry_after() {
    let mut env = Env::new("sofort");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(
        &mut c,
        &standard(&env, engine, "alpha", &["--simulate-startup-ms", "1500"]),
    )
    .await;
    let port = enable(&mut c).await;
    set(&mut c, "gateway_retry_after", json!(true)).await;
    let a = ask(port, "alpha").await;
    assert_eq!(a.status, 503);
    assert!(a.headers.contains_key("retry-after"), "{:?}", a.headers);
    wait_kind(&mut c, StateKind::Ready).await;
    assert_eq!(ask(port, "alpha").await.status, 200);
}

/// GW-008/AK2: Ist das Modell nicht innerhalb der Ladefrist bereit, erhalten die Wartenden
/// 503.
#[tokio::test]
async fn gw_008_ak2_ladefrist() {
    let mut env = Env::new("ladefrist");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(
        &mut c,
        &standard(&env, engine, "zaeh", &["--simulate-startup-ms", "30000"]),
    )
    .await;
    let port = enable(&mut c).await;
    set(&mut c, "gateway_load_s", json!(10)).await;
    let started = Instant::now();
    let a = ask(port, "zaeh").await;
    assert_eq!(a.status, 503, "{}", a.text());
    assert!(a.text().contains("Ladefrist"), "{}", a.text());
    assert!(started.elapsed() >= Duration::from_secs(10));
    assert!(started.elapsed() < Duration::from_secs(14));
}

/// GW-009/AK2: Nach der Leerlaufzeit endet ein vom Endpunkt gestarteter Server; die nächste
/// Anfrage startet ihn wieder.
#[tokio::test]
async fn gw_009_ak2_leerlauf() {
    let mut env = Env::new("leerlauf");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    let port = enable(&mut c).await;
    set(&mut c, "gateway_idle_s", json!(10)).await;
    assert_eq!(ask(port, "alpha").await.status, 200);
    tokio::time::sleep(Duration::from_secs(9)).await;
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Ready);
    tokio::time::sleep(Duration::from_millis(2_500)).await;
    wait_kind(&mut c, StateKind::Idle).await;
    assert_eq!(env.engines_alive(), 0);
    assert_eq!(ask(port, "alpha").await.status, 200);
}

/// GW-010/AK1, AK2: Mit eingeschaltetem Endpunkt bleibt der Dienst ohne Oberfläche und
/// ohne Server bestehen und bedient Anfragen; ausgeschaltet beendet er sich wie bisher
/// (Ausnahme in PROC-012/AK3).
#[tokio::test]
async fn gw_010_ak1_ak2_dienst_bleibt() {
    let mut env = Env::new("bleibt");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    let port = enable(&mut c).await;
    drop(c);
    // Leerlaufzeit des Dienstes im Test: 500 ms
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let pid = env.pid.unwrap();
    assert!(
        Path::new(&format!("/proc/{pid}")).exists(),
        "Dienst beendet"
    );
    assert_eq!(ask(port, "alpha").await.status, 200);
    let mut c = env.client().await;
    assert_eq!(env.pid, Some(pid));
    c.stop().await.unwrap();
    set(&mut c, "gateway_enabled", json!(false)).await;
    drop(c);
    let deadline = Instant::now() + Duration::from_secs(5);
    while Path::new(&format!("/proc/{pid}")).exists() {
        assert!(Instant::now() < deadline, "Dienst bleibt ohne Endpunkt");
        tokio::time::sleep(Duration::from_millis(50)).await;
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

/// GW-010/AK4: Im Leerlauf ohne Server und ohne Oberfläche wächst der Speicherbedarf des
/// Dienstes nicht mit der Zahl bedienter Anfragen und Wechsel (Grenzen von RES-001/AK4).
#[tokio::test]
async fn gw_010_ak4_speicher_im_leerlauf() {
    let mut env = Env::new("speicher");
    let mut c = env.client().await;
    let daemon = env.pid.unwrap();
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    save(&mut c, &standard(&env, engine, "beta", &[])).await;
    let port = enable(&mut c).await;
    let mut rss = Vec::new();
    for round in 0..3 {
        for name in ["alpha", "beta"] {
            for _ in 0..20 {
                assert_eq!(ask(port, name).await.status, 200);
            }
            assert_eq!(http(port, "GET", "/v1/models", &[], b"").await.status, 200);
        }
        c.stop().await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        rss.push(rss_kib(daemon));
        eprintln!("Runde {round}: RSS {} KiB", rss[round]);
    }
    assert!(rss[2] < 80 * 1024, "RSS {} KiB", rss[2]);
    assert!(
        rss[2].abs_diff(rss[1]) < 4 * 1024,
        "Speicher wächst: {rss:?}"
    );
    assert_eq!(status(&mut c).await["history"].as_array().unwrap().len(), 6);
}

/// GW-011/AK1, AK2, AK3: Die Sperre hält das laufende Modell; Starten von Hand bleibt
/// möglich und der Endpunkt richtet sich danach.
#[tokio::test]
async fn gw_011_ak1_ak2_ak3_sperre_und_von_hand() {
    let mut env = Env::new("sperre");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", &[]);
    let b = standard(&env, engine, "beta", &[]);
    save(&mut c, &a).await;
    save(&mut c, &b).await;
    let port = enable(&mut c).await;
    assert_eq!(ask(port, "alpha").await.status, 200);
    let s: Value = c
        .call("gateway.lock", json!({ "locked": true }))
        .await
        .unwrap();
    assert_eq!(s["locked"], true);
    let r = ask(port, "beta").await;
    assert_eq!(r.status, 503);
    assert!(r.text().contains("gesperrt"), "{}", r.text());
    let snap = c.status().await.unwrap();
    assert_eq!(snap.run.unwrap().preset_id, Some(a.id.to_string()));
    // von Hand: beta starten
    c.stop().await.unwrap();
    wait_kind(&mut c, StateKind::Idle).await;
    let _: Value = c
        .call("server.start", json!({ "preset": b }))
        .await
        .unwrap();
    wait_kind(&mut c, StateKind::Ready).await;
    let r = ask(port, "beta").await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(
        status(&mut c).await["locked"],
        true,
        "endet nicht von selbst"
    );
    let s: Value = c
        .call("gateway.lock", json!({ "locked": false }))
        .await
        .unwrap();
    assert_eq!(s["locked"], false);
}

/// GW-012/AK1, AK5: Zustand mit Adresse, Zahlen und Stufe; der Smoke-Test läuft wahlweise
/// über den Modell-Endpunkt.
#[tokio::test]
async fn gw_012_ak1_ak5_zustand_und_smoke() {
    let mut env = Env::new("zustand");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(
        &mut c,
        &standard(&env, engine, "alpha", &["--simulate-startup-ms", "800"]),
    )
    .await;
    let port = enable(&mut c).await;
    let s = status(&mut c).await;
    assert_eq!(s["state"]["kind"], "idle");
    assert_eq!(s["running"], 0);
    assert_eq!(s["waiting"], 0);
    let pending = tokio::spawn(async move { ask(port, "alpha").await });
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let s = status(&mut c).await;
        if s["state"]["kind"] == "switching" {
            assert_eq!(s["state"]["to"], "Preset alpha");
            assert!(s["state"]["stage"].is_string());
            assert_eq!(s["waiting"], 1);
            break;
        }
        assert!(Instant::now() < deadline, "{s}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(pending.await.unwrap().status, 200);
    let smoke: Value = c
        .call(
            "smoke.run",
            json!({ "prompt": "Hallo", "via_gateway": true }),
        )
        .await
        .unwrap();
    assert_eq!(smoke["text"], "Hallo aus der Mock-Engine.", "{smoke}");
}

/// GW-014/AK1: Verlauf und Zustand enthalten keine Inhalte und keine Anmeldedaten.
#[tokio::test]
async fn gw_014_ak1_keine_inhalte() {
    let mut env = Env::new("inhalte");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    save(&mut c, &standard(&env, engine, "beta", &[])).await;
    let port = enable(&mut c).await;
    for m in ["alpha", "beta"] {
        let body = json!({"model": m, "stream": true, "messages": [{"role": "user", "content": "GEHEIMER-INHALT"}]});
        let a = http(
            port,
            "POST",
            "/v1/chat/completions",
            &[("Authorization", "Bearer GEHEIMER-SCHLUESSEL")],
            body.to_string().as_bytes(),
        )
        .await;
        assert_eq!(a.status, 200);
    }
    let s = status(&mut c).await.to_string();
    let snap = serde_json::to_string(&c.status().await.unwrap()).unwrap();
    for text in [&s, &snap] {
        assert!(!text.contains("GEHEIM"), "{text}");
        assert!(!text.contains("Mock-Engine."), "keine Antwort im Verlauf");
    }
}

/// GW-015/AK1, AK2, AK5: Eine fremde Webseite löst über den Browser nichts aus: weder mit
/// fremdem Host (DNS-Rebinding) noch mit fremdem Origin noch als seitenfremde Anfrage, auch
/// nicht mit `text/plain` ohne Vorabanfrage. Es wird nichts gestartet.
/// GW-015/AK3, AK6: Eine erlaubte Herkunft erhält die Vorabanfrage beantwortet und
/// `Access-Control-Allow-Origin`.
#[tokio::test]
async fn gw_015_ak1_ak2_ak3_ak5_ak6_fremde_seiten() {
    let mut env = Env::new("schutz");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    let port = enable(&mut c).await;
    let body = chat("alpha");
    let plain = ("Content-Type", "text/plain");
    let host = format!("angreifer.example:{port}");
    for (headers, code) in [
        (vec![plain, ("Host", host.as_str())], "host_not_allowed"),
        (
            vec![plain, ("Origin", "https://angreifer.example")],
            "origin_not_allowed",
        ),
        (
            vec![plain, ("Origin", "http://localhost:3000")],
            "origin_not_allowed",
        ),
        (
            vec![plain, ("Sec-Fetch-Site", "cross-site")],
            "cross_site_request",
        ),
    ] {
        let a = http(port, "POST", "/v1/chat/completions", &headers, &body).await;
        assert_eq!(a.status, 403, "{headers:?}: {}", a.text());
        let e = a.json();
        assert_eq!(e["error"]["code"], code, "{}", a.text());
        assert!(
            e["error"]["message"]
                .as_str()
                .unwrap()
                .contains("abgewiesen")
        );
        assert!(!a.headers.contains_key("access-control-allow-origin"));
    }
    // Die Liste der Modelle ist über fremden Host ebenso nicht lesbar.
    let a = http(port, "GET", "/v1/models", &[("Host", host.as_str())], b"").await;
    assert_eq!(a.status, 403);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        env.engines_alive(),
        0,
        "fremde Anfrage hat einen Server gestartet"
    );
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);

    // AK6, AK3: erlaubte Herkunft
    set(
        &mut c,
        "gateway_allowed_origins",
        json!(["http://localhost:3000"]),
    )
    .await;
    let origin = ("Origin", "http://localhost:3000");
    let pre = http(
        port,
        "OPTIONS",
        "/v1/chat/completions",
        &[
            origin,
            ("Access-Control-Request-Method", "POST"),
            (
                "Access-Control-Request-Headers",
                "content-type,authorization",
            ),
        ],
        b"",
    )
    .await;
    assert_eq!(pre.status, 204, "{}", pre.text());
    assert_eq!(
        pre.headers["access-control-allow-origin"],
        "http://localhost:3000"
    );
    assert!(pre.headers["access-control-allow-methods"].contains("POST"));
    assert_eq!(
        pre.headers["access-control-allow-headers"],
        "content-type,authorization"
    );
    assert_eq!(env.engines_alive(), 0, "die Vorabanfrage startet nichts");
    let a = http(
        port,
        "POST",
        "/v1/chat/completions",
        &[("Content-Type", "application/json"), origin],
        &body,
    )
    .await;
    assert_eq!(a.status, 200, "{}", a.text());
    assert_eq!(
        a.headers["access-control-allow-origin"],
        "http://localhost:3000"
    );
    assert_eq!(tokens(&a).1, vec!["alpha".to_string()]);
    // Ohne Origin, wie ein Programm außerhalb des Browsers: wie bisher
    let a = ask(port, "alpha").await;
    assert_eq!(a.status, 200, "{}", a.text());
}

// --- Phase 9: fester Modellname (Spec v1.9 §2) ----------------------------------------------

const CTL: &str = env!("CARGO_BIN_EXE_infvr-ctl");

async fn target(c: &mut Client) -> Value {
    c.call("gateway.target", Value::Null).await.unwrap()
}

async fn set_target(
    c: &mut Client,
    preset: Option<Uuid>,
    start: bool,
) -> Result<Value, ClientError> {
    c.call(
        "gateway.set_target",
        json!({ "preset_id": preset, "start": start }),
    )
    .await
}

async fn models(port: u16) -> Vec<String> {
    http(port, "GET", "/v1/models", &[], b"").await.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_string())
        .collect()
}

fn ready_pid(snap: &Snapshot) -> u32 {
    match snap.state {
        infvr_core::state::ServerState::Ready { pid, .. } => pid,
        ref other => panic!("{other:?}"),
    }
}

/// GW-016/AK1, AK5, AK6, GW-017/AK1, AK3, AK4: Vorgaben der Namen, Ziel über die Befehle des
/// Dienstes ohne Oberfläche; ohne Ziel 404 mit Hinweis auf die Einstellung und nichts startet;
/// `active` ohne Server 503; `/v1/models` nennt die festen Namen nur mit Ziel bzw. Server.
#[tokio::test]
async fn gw_016_ak1_ak5_ak6_gw_017_ak1_ak3_ak4_namen_und_ziel() {
    let mut env = Env::new("festname");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", &[]);
    save(&mut c, &a).await;
    let settings: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(settings["settings"]["gateway_fixed_name"], "local-default");
    assert_eq!(settings["settings"]["gateway_active_name"], "active");
    let t = target(&mut c).await;
    assert_eq!(t["fixed_name"], "local-default");
    assert_eq!(t["active_name"], "active");
    assert!(t["target"].is_null(), "{t}");
    assert!(t["running"].is_null(), "{t}");

    let port = enable(&mut c).await;
    assert_eq!(models(port).await, vec!["alpha".to_string()]);
    // AK6: kein Ziel
    let r = ask(port, "local-default").await;
    assert_eq!(r.status, 404, "{}", r.text());
    let msg = r.json()["error"]["message"].as_str().unwrap().to_string();
    assert!(msg.contains("gateway_fixed_target"), "{msg}");
    assert_eq!(r.json()["error"]["code"], "model_not_found");
    // GW-017/AK3: kein Server
    let r = ask(port, "active").await;
    assert_eq!(r.status, 503, "{}", r.text());
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);
    assert_eq!(env.engines_alive(), 0);

    // AK1: Ziel setzen über den Befehl des Dienstes
    let t = set_target(&mut c, Some(a.id), false).await.unwrap();
    assert_eq!(t["target"]["id"], a.id.to_string());
    assert_eq!(t["target"]["name"], "Preset alpha");
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);
    // AK5: der feste Name erscheint, `active` erst mit laufendem Server (GW-017/AK4)
    let listed = models(port).await;
    assert!(listed.contains(&"local-default".to_string()), "{listed:?}");
    assert!(!listed.contains(&"active".to_string()), "{listed:?}");
    assert_eq!(ask(port, "local-default").await.status, 200);
    let listed = models(port).await;
    assert!(listed.contains(&"active".to_string()), "{listed:?}");
    assert_eq!(target(&mut c).await["running"]["id"], a.id.to_string());

    // AK1: auch über `infvr-ctl ziel`, mit Namen des Presets
    let out = std::process::Command::new(CTL)
        .env("INFVR_DAEMON", DAEMON)
        .arg("--runtime-dir")
        .arg(&env.paths.runtime_dir)
        .arg("--state-dir")
        .arg(&env.paths.state_dir)
        .args(["ziel", "keins"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(target(&mut c).await["target"].is_null());
    let out = std::process::Command::new(CTL)
        .env("INFVR_DAEMON", DAEMON)
        .arg("--runtime-dir")
        .arg(&env.paths.runtime_dir)
        .arg("--state-dir")
        .arg(&env.paths.state_dir)
        .args(["ziel", "Preset alpha"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let shown: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(shown["target"]["id"], a.id.to_string());

    // GW-017/AK1: ein leerer Name schaltet `active` ab
    set(&mut c, "gateway_active_name", json!("")).await;
    let listed = models(port).await;
    assert!(!listed.contains(&"active".to_string()), "{listed:?}");
    assert_eq!(ask(port, "active").await.status, 404);
}

/// GW-016/AK2, AK3, AK4, AK8, GW-017/AK2: Der feste Name führt zum Ziel, auch zu einem
/// Preset ohne Standard-Markierung; die Engine sieht ihren eigenen Namen. `active` geht an den
/// laufenden Server ohne Wechsel. Ein neues Ziel gilt für danach eintreffende Anfragen; mit
/// „starten" wird sofort gewechselt. Die Sperre gilt auch für den festen Namen (GW-011).
/// Ein gelöschtes Ziel: 404, nichts wird beendet (AK6).
#[tokio::test]
async fn gw_016_ak2_ak3_ak4_ak8_gw_017_ak2_ueber_den_festen_namen() {
    let mut env = Env::new("festziel");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", &[]);
    let mut b = standard(&env, engine, "beta", &[]);
    b.default_for_model = false;
    save(&mut c, &a).await;
    save(&mut c, &b).await;
    let port = enable(&mut c).await;
    // AK8: Ziel ohne Standard-Markierung, über die Einstellung selbst (AK1)
    set(&mut c, "gateway_fixed_target", json!(b.id.to_string())).await;

    // AK2, AK3: wie eine Anfrage nach dem Ziel; die Engine sieht „beta"
    let r = ask(port, "local-default").await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(tokens(&r).1, vec!["beta".to_string()]);
    let snap = c.status().await.unwrap();
    assert_eq!(snap.run.as_ref().unwrap().preset_id, Some(b.id.to_string()));
    let pid = ready_pid(&snap);

    // GW-017/AK2: an den laufenden Server, Feld `model` ersetzt, kein Wechsel
    let r = ask(port, "active").await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(tokens(&r).1, vec!["beta".to_string()]);
    assert_eq!(ready_pid(&c.status().await.unwrap()), pid);

    // AK4: neues Ziel für danach eintreffende Anfragen
    set_target(&mut c, Some(a.id), false).await.unwrap();
    assert_eq!(
        ready_pid(&c.status().await.unwrap()),
        pid,
        "Setzen allein wechselt nicht"
    );
    let r = ask(port, "local-default").await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(tokens(&r).1, vec!["alpha".to_string()]);
    assert_eq!(env.engines_alive(), 1);

    // GW-011: gesperrt bleibt das laufende Modell, auch für den festen Namen
    let _: Value = c
        .call("gateway.lock", json!({ "locked": true }))
        .await
        .unwrap();
    set_target(&mut c, Some(b.id), false).await.unwrap();
    let r = ask(port, "local-default").await;
    assert_eq!(r.status, 503, "{}", r.text());
    assert!(r.text().contains("gesperrt"), "{}", r.text());
    let e = set_target(&mut c, Some(b.id), true).await.unwrap_err();
    assert!(e.to_string().contains("gesperrt"), "{e}");
    let _: Value = c
        .call("gateway.lock", json!({ "locked": false }))
        .await
        .unwrap();

    // Spec v1.9 §2.5: setzen und sofort wechseln
    let t = set_target(&mut c, Some(b.id), true).await.unwrap();
    assert_eq!(t["running"]["id"], b.id.to_string(), "{t}");
    let snap = c.status().await.unwrap();
    assert_eq!(snap.run.as_ref().unwrap().preset_id, Some(b.id.to_string()));
    let pid = ready_pid(&snap);
    assert_eq!(env.engines_alive(), 1);
    let history = status(&mut c).await["history"].clone();
    let last = history.as_array().unwrap().last().unwrap().clone();
    assert!(
        last["trigger"].as_str().unwrap().contains("local-default"),
        "{last}"
    );

    // AK6: Ziel gelöscht – 404 mit der Einstellung, der laufende Server bleibt
    let _: Value = c
        .call("presets.delete", json!({ "id": b.id }))
        .await
        .unwrap();
    let t = target(&mut c).await;
    assert!(t["target"].is_null(), "{t}");
    assert_eq!(t["target_missing"], b.id.to_string());
    assert!(!models(port).await.contains(&"local-default".to_string()));
    let r = ask(port, "local-default").await;
    assert_eq!(r.status, 404, "{}", r.text());
    assert!(r.text().contains("gateway_fixed_target"), "{}", r.text());
    assert_eq!(ready_pid(&c.status().await.unwrap()), pid);
}

/// GW-016/AK7, GW-017/AK4: Fiele ein fester Name mit einem Modellnamen eines Presets
/// zusammen, wird weder die Einstellung noch das Preset gespeichert; die Meldung nennt beide
/// Seiten.
#[tokio::test]
async fn gw_016_ak7_gw_017_ak4_namenskonflikte() {
    let mut env = Env::new("festkonflikt");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let mut a = standard(&env, engine, "alpha", &[]);
    a.default_for_model = false;
    save(&mut c, &a).await;
    for key in ["gateway_fixed_name", "gateway_active_name"] {
        let e = c
            .call::<Value>("settings.set", json!({ "key": key, "value": "alpha" }))
            .await
            .unwrap_err();
        let text = e.to_string();
        assert!(
            text.contains(key) && text.contains("Preset alpha") && text.contains("alpha"),
            "{text}"
        );
    }
    let settings: Value = c.call("settings.get", Value::Null).await.unwrap();
    assert_eq!(settings["settings"]["gateway_fixed_name"], "local-default");
    for name in ["local-default", "active"] {
        let p = standard(&env, engine, name, &[]);
        let e = c
            .call::<Value>("presets.save", json!({ "preset": p }))
            .await
            .unwrap_err();
        let text = e.to_string();
        assert!(text.contains(name) && text.contains(&p.name), "{text}");
        assert!(text.contains("gateway_"), "{text}");
    }
    // beide festen Namen untereinander verschieden
    let e = c
        .call::<Value>(
            "settings.set",
            json!({ "key": "gateway_active_name", "value": "local-default" }),
        )
        .await
        .unwrap_err();
    assert!(e.to_string().contains("local-default"), "{e}");
}

/// GW-016/AK1: Ziel setzen und starten geht auch bei ausgeschaltetem Endpunkt.
#[tokio::test]
async fn gw_016_ak1_ziel_starten_ohne_endpunkt() {
    let mut env = Env::new("festohne");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", &[]);
    save(&mut c, &a).await;
    let t = set_target(&mut c, Some(a.id), true).await.unwrap();
    assert_eq!(t["target"]["id"], a.id.to_string());
    let snap = wait_kind(&mut c, StateKind::Ready).await;
    assert_eq!(snap.run.unwrap().preset_id, Some(a.id.to_string()));
    let e = set_target(&mut c, Some(Uuid::new_v4()), false)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("gibt es nicht"), "{e}");
}

/// GW-016/AK9: Über den festen Namen kommen Körper mit Streaming, mit Bildanteil und mit
/// Werkzeugschemata außer im Feld `model` Byte für Byte bei der Engine an; die gestreamte
/// Antwort kommt unverändert zurück.
#[tokio::test]
async fn gw_016_ak9_koerper_byte_fuer_byte() {
    let mut env = Env::new("festbytes");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let record = env.root.join("koerper");
    let record_arg = record.display().to_string();
    let g = standard(&env, engine, "gamma", &["--record-bodies", &record_arg]);
    save(&mut c, &g).await;
    set_target(&mut c, Some(g.id), false).await.unwrap();
    let port = enable(&mut c).await;

    let bodies = [
        // Streaming, Feld `model` nicht vorn, Leerraum und Escapes wie von Hand geschrieben
        "{\"stream\":true, \"stream_options\" : {\"include_usage\":true},\n  \"model\" :  \"local-default\",\n  \"messages\":[{\"role\":\"user\",\"content\":\"Gr\\u00fc\\u00dfe \\\"zitiert\\\" \\ud83d\\ude00 \u{00e4}\"}],\"temperature\":0.70}",
        // Bildanteil
        "{\"model\":\"local-default\",\"stream\":true,\"messages\":[{\"role\":\"user\",\"content\":[{\"type\":\"text\",\"text\":\"Was ist das?\"},{\"type\":\"image_url\",\"image_url\":{\"url\":\"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==\",\"detail\":\"low\"}}]}]}",
        // Werkzeugschemata
        "{\"messages\":[{\"role\":\"user\",\"content\":\"Wetter?\"}],\"tools\":[{\"type\":\"function\",\"function\":{\"name\":\"wetter\",\"description\":\"Wetter für \\\"Ort\\\"\",\"parameters\":{\"type\":\"object\",\"properties\":{\"ort\":{\"type\":\"string\",\"enum\":[\"Köln\",\"Bonn\"]},\"tage\":{\"type\":\"integer\",\"minimum\":1}},\"required\":[\"ort\"]}}}],\"tool_choice\":\"auto\",\"stream\":true,\"model\":\"local-default\"}",
    ];
    let engine_port: u16 = {
        let r = ask(port, "local-default").await;
        assert_eq!(r.status, 200, "{}", r.text());
        let run = c.status().await.unwrap().run.unwrap();
        run.endpoint_url
            .rsplit(':')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    for (i, body) in bodies.iter().enumerate() {
        let r = http(
            port,
            "POST",
            "/v1/chat/completions",
            &[("Content-Type", "application/json")],
            body.as_bytes(),
        )
        .await;
        assert_eq!(r.status, 200, "{}", r.text());
        // Nummer 0 war die erste Anfrage oben; jede direkte Anfrage zählt mit
        let got = std::fs::read(record.join(format!("{:04}.json", 2 * i + 1))).unwrap();
        let expected = body.replacen("\"local-default\"", "\"gamma\"", 1);
        assert_eq!(
            String::from_utf8_lossy(&got),
            expected,
            "Körper {i} verändert"
        );
        // Antwort unverändert: dieselbe wie direkt von der Engine
        let direct = http(
            engine_port,
            "POST",
            "/v1/chat/completions",
            &[("Content-Type", "application/json")],
            expected.as_bytes(),
        )
        .await;
        assert_eq!(r.body, direct.body, "Antwort {i} verändert");
        assert!(r.text().contains("data: [DONE]"), "{}", r.text());
    }
}

// --- Phase 9: Freigabe des GPU-Speichers vor dem Start (PROC-014, Spec v1.9 §6) ------------

/// Umgebung mit simulierter Telemetrie aus einer Datei, die der Test fortschreibt.
fn with_vram(name: &str) -> (Env, PathBuf) {
    let mut env = Env::new(name);
    std::fs::create_dir_all(&env.root).unwrap();
    let file = env.root.join("gpu.json");
    env.extra = vec!["--telemetry".into(), format!("file:{}", file.display())];
    (env, file)
}

/// Setzt die simulierte Belegung von GPU 0.
fn vram(file: &Path, used_mib: u64) {
    let tmp = file.with_extension("tmp");
    std::fs::write(
        &tmp,
        format!("[{{\"index\": 0, \"used_mib\": {used_mib}, \"total_mib\": 32768}}]"),
    )
    .unwrap();
    std::fs::rename(&tmp, file).unwrap();
}

/// Wartet, bis eine Zeile mit `text` im Terminal steht.
async fn wait_line(c: &mut Client, text: &str) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let snap = c.status().await.unwrap();
        if snap.lines.iter().any(|l| l.contains(text)) {
            return snap;
        }
        assert!(
            Instant::now() < deadline,
            "„{text}“ fehlt: {:?} {:?}",
            snap.state,
            snap.lines
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn line_with<'a>(snap: &'a Snapshot, text: &str) -> &'a str {
    snap.lines
        .iter()
        .find(|l| l.contains(text))
        .unwrap_or_else(|| panic!("„{text}“ fehlt: {:?}", snap.lines))
}

/// PROC-014/AK1, AK2, AK4, AK6: Beim Wechsel startet B erst, wenn die Belegung unter die
/// Grundlast vor dem Start von A zuzüglich Toleranz fällt; währenddessen „prüft“ ohne
/// Prozess mit dem Vermerk, danach Dauer und Werte. Beim ersten Start wird nicht geprüft.
#[tokio::test]
async fn proc_014_ak1_ak2_ak4_ak6_wechsel_wartet_auf_freigabe() {
    let (mut env, gpu) = with_vram("vramfrei");
    vram(&gpu, 1000);
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", &[]);
    let b = standard(&env, engine, "beta", &[]);
    save(&mut c, &a).await;
    save(&mut c, &b).await;
    let port = enable(&mut c).await;

    // AK4: erster Start ohne Prüfung
    assert_eq!(ask(port, "alpha").await.status, 200);
    let snap = c.status().await.unwrap();
    assert!(
        !snap.lines.iter().any(|l| l.contains("GPU-Speicher")),
        "{:?}",
        snap.lines
    );
    vram(&gpu, 9000);
    let pending = tokio::spawn(ask(port, "beta"));
    // AK1, AK6: A ist beendet, B startet nicht
    let snap = wait_line(&mut c, "wartet auf GPU-Speicher").await;
    assert!(
        line_with(&snap, "wartet auf GPU-Speicher").contains("Schwelle 1 512 MiB"),
        "{:?}",
        snap.lines
    );
    assert_eq!(snap.state.kind(), StateKind::Inspecting);
    // AK2: 1 600 MiB liegen noch über 1 000 + 512
    vram(&gpu, 1600);
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(
        c.status().await.unwrap().state.kind(),
        StateKind::Inspecting
    );
    assert_eq!(env.engines_alive(), 0);
    assert!(!pending.is_finished());
    vram(&gpu, 1400);
    let r = pending.await.unwrap();
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(tokens(&r).1, vec!["beta".to_string()]);
    let snap = c.status().await.unwrap();
    let freed = line_with(&snap, "GPU-Speicher frei nach");
    assert!(
        freed.contains("belegt 1 400 MiB") && freed.contains("Schwelle 1 512 MiB"),
        "{freed}"
    );
}

/// PROC-014/AK3: Ohne Freigabe innerhalb der Frist schlägt der Start fehl und nennt
/// Belegung, Schwelle und Einstellung; mit „trotzdem starten" wird mit Warnung gestartet.
#[tokio::test]
async fn proc_014_ak3_frist_abgelaufen() {
    let (mut env, gpu) = with_vram("vramfrist");
    vram(&gpu, 1000);
    let mut c = env.client().await;
    set(&mut c, "gpu_release_wait_s", json!(1)).await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", &[]);
    let b = standard(&env, engine, "beta", &[]);
    save(&mut c, &a).await;
    save(&mut c, &b).await;
    let port = enable(&mut c).await;
    assert_eq!(ask(port, "alpha").await.status, 200);
    vram(&gpu, 9000);
    let r = ask(port, "beta").await;
    assert_eq!(r.status, 503, "{}", r.text());
    let msg = r.json()["error"]["message"].as_str().unwrap().to_string();
    for part in [
        "9 000 MiB",
        "1 512 MiB",
        "gpu_release_wait_s",
        "gpu_release_on_timeout",
    ] {
        assert!(msg.contains(part), "{part}: {msg}");
    }
    assert_eq!(env.engines_alive(), 0);
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);

    set(&mut c, "gpu_release_on_timeout", json!("start")).await;
    let r = ask(port, "beta").await;
    assert_eq!(r.status, 200, "{}", r.text());
    let snap = c.status().await.unwrap();
    assert!(
        line_with(&snap, "Warnung: GPU-Speicher").contains("trotzdem"),
        "{:?}",
        snap.lines
    );
}

/// PROC-014/AK5: Ist die Belegung nicht ermittelbar, entfällt die Prüfung mit einem Vermerk.
#[tokio::test]
async fn proc_014_ak5_nicht_ermittelbar() {
    let (mut env, gpu) = with_vram("vramunbekannt");
    std::fs::write(&gpu, "kaputt").unwrap();
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(&mut c, &standard(&env, engine, "alpha", &[])).await;
    save(&mut c, &standard(&env, engine, "beta", &[])).await;
    let port = enable(&mut c).await;
    assert_eq!(ask(port, "alpha").await.status, 200);
    let began = Instant::now();
    assert_eq!(ask(port, "beta").await.status, 200);
    assert!(began.elapsed() < Duration::from_secs(10));
    let snap = c.status().await.unwrap();
    assert!(
        line_with(&snap, "GPU-Speicher nicht ermittelbar").contains("gpu.json"),
        "{:?}",
        snap.lines
    );
}

/// PROC-014/AK4: Die Prüfung gilt auch für den Neustart (PROC-006) und den Start von Hand.
#[tokio::test]
async fn proc_014_ak4_neustart_und_von_hand() {
    let (mut env, gpu) = with_vram("vramhand");
    vram(&gpu, 1000);
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", &[]);
    save(&mut c, &a).await;
    let _: Value = c
        .call("server.start", json!({ "preset": a }))
        .await
        .unwrap();
    wait_kind(&mut c, StateKind::Ready).await;

    for step in ["Neustart", "von Hand"] {
        vram(&gpu, 9000);
        let file = gpu.clone();
        let lower = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(800)).await;
            vram(&file, 1200);
        });
        let began = Instant::now();
        if step == "Neustart" {
            let _: Value = c
                .call("server.restart", json!({ "preset": a }))
                .await
                .unwrap();
        } else {
            c.stop().await.unwrap();
            wait_kind(&mut c, StateKind::Idle).await;
            let _: Value = c
                .call("server.start", json!({ "preset": a }))
                .await
                .unwrap();
        }
        lower.await.unwrap();
        assert!(
            began.elapsed() >= Duration::from_millis(700),
            "{step}: ohne Warten gestartet"
        );
        let snap = wait_kind(&mut c, StateKind::Ready).await;
        assert!(
            snap.lines
                .iter()
                .any(|l| l.contains("wartet auf GPU-Speicher")),
            "{step}: {:?}",
            snap.lines
        );
        line_with(&snap, "GPU-Speicher frei nach");
    }
}

/// PROC-014/AK7: Viele Wechsel mit simulierter Belegung, die nach dem Ende eines Prozesses
/// noch eine Weile anhält: Nie startet ein Engine-Prozess, solange die Belegung über der
/// Schwelle liegt.
#[tokio::test]
async fn proc_014_ak7_viele_wechsel_nie_ueber_der_schwelle() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    let (mut env, gpu) = with_vram("vramviele");
    vram(&gpu, 1000);
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let models = ["eins", "zwei", "drei"];
    for m in models {
        save(&mut c, &standard(&env, engine, m, &[])).await;
    }
    let port = enable(&mut c).await;

    let stop = Arc::new(AtomicBool::new(false));
    let violations = Arc::new(Mutex::new(Vec::<String>::new()));
    let sim = {
        let (stop, violations, marker, file) = (
            stop.clone(),
            violations.clone(),
            env.marker.clone(),
            gpu.clone(),
        );
        std::thread::spawn(move || {
            // mit Prozess 9 000 MiB; nach dessen Ende noch 400 ms belegt
            let (mut used, mut before, mut gone_since) = (1000u64, 0usize, None::<Instant>);
            let mut starts = 0;
            while !stop.load(Ordering::SeqCst) {
                let alive = engines_alive(&marker);
                if alive > before {
                    starts += 1;
                    if used > 1000 + 512 {
                        violations
                            .lock()
                            .unwrap()
                            .push(format!("Start bei belegten {used} MiB"));
                    }
                }
                if alive > 0 {
                    if used != 9000 {
                        used = 9000;
                        vram(&file, used);
                    }
                    gone_since = None;
                } else if used != 1000 {
                    let since = *gone_since.get_or_insert_with(Instant::now);
                    if since.elapsed() >= Duration::from_millis(400) {
                        used = 1000;
                        vram(&file, used);
                    }
                }
                if alive > 1 {
                    violations.lock().unwrap().push(format!("{alive} Prozesse"));
                }
                before = alive;
                std::thread::sleep(Duration::from_millis(5));
            }
            starts
        })
    };
    let order = [
        "eins", "zwei", "drei", "eins", "drei", "zwei", "eins", "zwei",
    ];
    for m in order {
        let r = ask(port, m).await;
        assert_eq!(r.status, 200, "{m}: {}", r.text());
        assert_eq!(tokens(&r).1, vec![m.to_string()]);
        let snap = c.status().await.unwrap();
        if m != order[0] {
            line_with(&snap, "GPU-Speicher frei nach");
        }
    }
    stop.store(true, Ordering::SeqCst);
    let starts = sim.join().unwrap();
    assert_eq!(starts, order.len(), "jeder Wechsel ein Start");
    let violations = violations.lock().unwrap();
    assert!(violations.is_empty(), "{violations:?}");
}

// --- Phase 9: Leitplanken der Anfrage (Spec v1.9 §3) -----------------------------------------

const RULES: &str = r#"id = "test"
title = "Test"
source = "Test"

[[rules]]
id = "temperatur"
kind = "default"
field = "temperature"
value = 1.0

[[rules]]
id = "strafe"
kind = "limit"
field = "repetition_penalty"
max = 1.3
action = "clamp"

[[rules]]
id = "denkstufe"
kind = "map"
field = "reasoning_effort"
map = { medium = "high" }
"#;

/// Aufgezeichnete Körper, in der Reihenfolge der Anfragen
fn recorded(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
        .iter()
        .map(|n| std::fs::read_to_string(dir.join(n)).unwrap())
        .collect()
}

async fn post(port: u16, path: &str, body: &str) -> Answer {
    http(
        port,
        "POST",
        path,
        &[("Content-Type", "application/json")],
        body.as_bytes(),
    )
    .await
}

async fn save_guard(c: &mut Client, text: &str) -> Value {
    c.call("guards.save", json!({ "id": "test", "text": text }))
        .await
        .unwrap()
}

/// GW-018/AK1, AK3, AK4, AK5, AK7, GW-019/AK1, AK2, GW-020/AK1, AK3: Ohne Regelsatz bleibt
/// der Körper unverändert; mit Regelsatz ändern sich nur die genannten Felder, die Antwort trägt
/// die Kopfzeile, Ereignisse nennen die Wirkung ohne Inhalte. Andere Pfade und Körper ohne
/// JSON-Objekt bleiben unberührt; abgeschaltet gilt wieder die Durchleitung.
#[tokio::test]
async fn gw_018_ak1_ak3_ak4_ak5_ak7_leitplanken_im_endpunkt() {
    let mut env = Env::new("leitplanken");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let record = env.root.join("koerper");
    let record_arg = record.display().to_string();
    let mut a = standard(&env, engine, "alpha", &["--record-bodies", &record_arg]);
    save(&mut c, &a).await;
    let port = enable(&mut c).await;
    let body = "{\"model\":\"alpha\", \"stream\":true,\n \"messages\":[{\"role\":\"user\",\"content\":\"Geheimnis\"}],\"repetition_penalty\":1.5,\"reasoning_effort\":\"medium\"\n}";

    // AK1: in der Vorgabe kein Regelsatz
    let r = post(port, "/v1/chat/completions", body).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(!r.headers.contains_key("x-infvr-leitplanken"));
    assert_eq!(recorded(&record).last().unwrap(), body);

    // Regelsatz anwenden; das Preset läuft, er gilt sofort
    let doc = save_guard(&mut c, RULES).await;
    assert_eq!(doc["info"]["origin"], "own");
    a.guard = Some(infvr_core::guardrail::GuardRef {
        id: "test".into(),
        enabled: true,
    });
    save(&mut c, &a).await;
    let r = post(port, "/v1/chat/completions", body).await;
    assert_eq!(r.status, 200, "{}", r.text());
    // AK5: Kopfzeile mit den wirksamen Regeln
    assert_eq!(
        r.headers["x-infvr-leitplanken"],
        "temperatur,strafe,denkstufe"
    );
    // AK3: nur die genannten Felder
    let expected = body
        .replace("1.5", "1.3")
        .replace("\"medium\"", "\"high\"")
        .replace("\"high\"\n}", "\"high\",\"temperature\":1.0\n}");
    assert_eq!(recorded(&record).last().unwrap(), &expected);
    // STAT-001/AK1: protokolliert wird die wirksame Stufe (high), nicht die angefragte (medium)
    let recent: Value = c
        .call("analytics.recent", json!({ "limit": 10 }))
        .await
        .unwrap();
    let list = recent.as_array().unwrap();
    assert_eq!(list[0]["reasoning_effort"], json!("high"), "{recent}");
    assert_eq!(list[1]["reasoning_effort"], json!("medium"), "{recent}");
    // AK5: Ereignisse ohne Inhalte
    let events: Value = c.call("guards.events", Value::Null).await.unwrap();
    let list = events.as_array().unwrap();
    let kinds: Vec<&str> = list
        .iter()
        .map(|e| e["effect"]["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["ergänzt", "begrenzt", "abgebildet"]);
    assert_eq!(list[1]["effect"]["old"], json!(1.5));
    assert_eq!(list[1]["effect"]["new"], json!(1.3));
    assert_eq!(list[0]["preset"], "Preset alpha");
    assert_eq!(list[0]["rule_set"], "test");
    assert_eq!(list[0]["kind"], "guard");
    assert!(!events.to_string().contains("Geheimnis"));

    // AK4: andere Pfade und Körper ohne JSON-Objekt
    let echo = post(port, "/echo", body).await;
    assert_eq!(echo.text(), body);
    assert!(!echo.headers.contains_key("x-infvr-leitplanken"));
    let r = post(port, "/v1/chat/completions", "[1,2]").await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(recorded(&record).last().unwrap(), "[1,2]");

    // GW-019/AK2: abweisen mit 400, die Engine erhält nichts
    save_guard(&mut c, &RULES.replace("\"clamp\"", "\"reject\"")).await;
    let before = recorded(&record).len();
    let r = post(port, "/v1/chat/completions", body).await;
    assert_eq!(r.status, 400, "{}", r.text());
    let e = &r.json()["error"];
    assert_eq!(e["code"], "guard_rejected");
    assert_eq!(e["param"], "repetition_penalty");
    let msg = e["message"].as_str().unwrap();
    assert!(msg.contains("1.5") && msg.contains("1.3"), "{msg}");
    assert_eq!(recorded(&record).len(), before);

    // AK7: abschalten, ohne ihn zu entfernen
    a.guard = Some(infvr_core::guardrail::GuardRef {
        id: "test".into(),
        enabled: false,
    });
    save(&mut c, &a).await;
    let r = post(port, "/v1/chat/completions", body).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(!r.headers.contains_key("x-infvr-leitplanken"));
    assert_eq!(recorded(&record).last().unwrap(), body);
}

/// GW-018/AK2, AK6: Regelsätze sind Dateien im Datenverzeichnis neben den mitgelieferten;
/// ein fehlerhafter angewandter Regelsatz verhindert den Start und die Meldung nennt Datei,
/// Regel und Grund.
#[tokio::test]
async fn gw_018_ak2_ak6_fehlerhafter_regelsatz() {
    let mut env = Env::new("leitkaputt");
    let mut c = env.client().await;
    let dir = env.root.join("data").join("leitplanken");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("kaputt.toml"),
        "id = \"kaputt\"\n[[rules]]\nid = \"stufe\"\nkind = \"abbilden\"\nfield = \"x\"\n",
    )
    .unwrap();
    let list: Value = c.call("guards.list", Value::Null).await.unwrap();
    let entries = list.as_array().unwrap();
    let qwen = entries.iter().find(|g| g["id"] == "qwen4-denken").unwrap();
    assert_eq!(qwen["origin"], "bundled");
    assert_eq!(qwen["checked"], false);
    assert!(qwen["error"].is_null(), "{qwen}");
    let broken = entries.iter().find(|g| g["id"] == "kaputt").unwrap();
    assert!(
        broken["error"].as_str().unwrap().contains("abbilden"),
        "{broken}"
    );
    let doc: Value = c
        .call("guards.get", json!({ "id": "qwen4-denken" }))
        .await
        .unwrap();
    assert!(doc["text"].as_str().unwrap().contains("ungeprüft"));

    let engine = register(&mut c, "mock").await;
    let mut b = standard(&env, engine, "beta", &[]);
    b.guard = Some(infvr_core::guardrail::GuardRef {
        id: "kaputt".into(),
        enabled: true,
    });
    save(&mut c, &b).await;
    let e = c
        .call::<Value>("server.start", json!({ "preset": b }))
        .await
        .unwrap_err();
    let text = e.to_string();
    for part in ["kaputt.toml", "„stufe“", "abbilden", "startet nicht"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);
    // über den Endpunkt: 503 mit derselben Meldung
    let port = enable(&mut c).await;
    let r = ask(port, "beta").await;
    assert_eq!(r.status, 503, "{}", r.text());
    assert!(r.text().contains("kaputt.toml"), "{}", r.text());
    assert_eq!(env.engines_alive(), 0);
    // abgeschaltet startet es
    b.guard = Some(infvr_core::guardrail::GuardRef {
        id: "kaputt".into(),
        enabled: false,
    });
    save(&mut c, &b).await;
    assert_eq!(ask(port, "beta").await.status, 200);
}

// --- Phase 9: Schleifenwächter (Spec v1.9 §4) ------------------------------------------------

/// Ein hinterlegter Strom aus Stücken zu fünf Zeichen.
fn sse_stream(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for piece in chars.chunks(5) {
        let piece: String = piece.iter().collect();
        let event = json!({"id": "chatcmpl-9", "object": "chat.completion.chunk", "created": 5,
            "model": "alpha", "choices": [{"index": 0, "delta": {"content": piece}, "finish_reason": null}]});
        out.push_str(&format!("data: {event}\n\n"));
    }
    out.push_str("data: [DONE]\n\n");
    out
}

/// Gegenprobe Tabelle mit Trennzeilen (Spec v1.9 §4)
fn table_text() -> String {
    let mut table = String::from("| Nr | Name | Wert |\n|----|------|------|\n");
    for i in 0..200 {
        table.push_str(&format!(
            "| {i} | Eintrag {i} | {} |\n|----|------|------|\n",
            i * 7
        ));
    }
    table
}

const LOOP_UNIT: &str = "Moment, ich prüfe das. ";

async fn loop_setup(
    name: &str,
    stream_section: &str,
    text: &str,
) -> (Env, Client, ServerPreset, u16) {
    let mut env = Env::new(name);
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let file = env.root.join("strom.txt");
    std::fs::write(&file, sse_stream(text)).unwrap();
    let file = file.display().to_string();
    let mut a = standard(
        &env,
        engine,
        "alpha",
        &["--simulate-stream", &file, "--stream-delay-ms", "1"],
    );
    let rules = format!("id = \"test\"\n{stream_section}");
    save_guard(&mut c, &rules).await;
    a.guard = Some(infvr_core::guardrail::GuardRef {
        id: "test".into(),
        enabled: true,
    });
    save(&mut c, &a).await;
    let port = enable(&mut c).await;
    (env, c, a, port)
}

fn stream_events(events: &Value) -> Vec<Value> {
    events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["effect"]["kind"] == "strom beendet")
        .cloned()
        .collect()
}

/// GW-021/AK1, AK3, AK6: Eine Schleife im Strom beendet die Antwort wohlgeformt; bis dahin
/// kommen die Bytes der Engine unverändert an; das Ereignis nennt Grund und Zählwerte ohne Text.
#[tokio::test]
async fn gw_021_ak1_ak3_ak6_schleife_im_endpunkt() {
    let text = format!("Ich rechne nach. {}", LOOP_UNIT.repeat(300));
    let (env, mut c, _a, port) = loop_setup("schleife", "[stream]\n", &text).await;
    let original = sse_stream(&text);
    let r = ask(port, "alpha").await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(r.complete);
    let body = r.text();
    let events: Vec<&str> = body.split("\n\n").filter(|e| !e.is_empty()).collect();
    assert_eq!(*events.last().unwrap(), "data: [DONE]");
    let last: Value =
        serde_json::from_str(events[events.len() - 2].strip_prefix("data: ").unwrap()).unwrap();
    assert_eq!(last["id"], "chatcmpl-9");
    assert_eq!(last["object"], "chat.completion.chunk");
    assert_eq!(last["model"], "alpha");
    assert_eq!(last["choices"][0]["finish_reason"], "length");
    // AK3: alles davor unverändert, deutlich vor dem Ende des Stroms abgeschnitten
    let forwarded = events[..events.len() - 2].join("\n\n") + "\n\n";
    assert!(original.starts_with(&forwarded));
    assert!(forwarded.len() * 3 < original.len());
    // AK6
    let list: Value = c.call("guards.events", Value::Null).await.unwrap();
    let ended = stream_events(&list);
    assert_eq!(ended.len(), 1, "{list}");
    let counts = &ended[0]["counts"];
    assert_eq!(counts["reason"], "wiederholung");
    assert_eq!(counts["unit_len"], LOOP_UNIT.chars().count());
    assert!(counts["repeats"].as_u64().unwrap() >= 6);
    assert_eq!(ended[0]["effect"]["field"], "choices[0]");
    assert!(!list.to_string().contains("prüfe"), "{list}");
    // die Anfrage gilt als beendet
    let deadline = Instant::now() + Duration::from_secs(5);
    while status(&mut c).await["running"].as_u64().unwrap_or(0) > 0 {
        assert!(Instant::now() < deadline, "Anfrage bleibt offen");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    drop(env);
}

/// GW-021/AK1: `on_trigger = "abort"` schließt die Verbindung zum Client ohne Abschluss.
#[tokio::test]
async fn gw_021_ak1_abbruch_ohne_abschluss() {
    let text = LOOP_UNIT.repeat(300);
    let (_env, mut c, _a, port) =
        loop_setup("schleifeab", "[stream]\non_trigger = \"abort\"\n", &text).await;
    let r = ask(port, "alpha").await;
    assert_eq!(r.status, 200);
    assert!(!r.complete, "{}", r.text());
    assert!(!r.text().contains("[DONE]"));
    assert!(r.text().len() * 3 < sse_stream(&text).len());
    let list: Value = c.call("guards.events", Value::Null).await.unwrap();
    assert_eq!(stream_events(&list).len(), 1);
}

/// GW-021/AK2: Die Höchstmenge des Denkanteils beendet den Strom.
#[tokio::test]
async fn gw_021_ak2_hoechstmenge() {
    let text = table_text();
    let (_env, mut c, _a, port) = loop_setup(
        "denkanteil",
        "[stream]\ncontent_fields = []\nreasoning_fields = [\"content\"]\nreasoning_max_chars = 500\n",
        &text,
    )
    .await;
    let r = ask(port, "alpha").await;
    assert!(r.text().ends_with("data: [DONE]\n\n"));
    let list: Value = c.call("guards.events", Value::Null).await.unwrap();
    let ended = stream_events(&list);
    assert_eq!(ended[0]["counts"]["reason"], "denkanteil");
    let chars = ended[0]["counts"]["chars"].as_u64().unwrap();
    assert!((501..=505).contains(&chars), "{chars}");
}

/// GW-021/AK5: Eine Gegenprobe kommt bytegleich und vollständig an.
#[tokio::test]
async fn gw_021_ak5_gegenprobe_im_endpunkt() {
    let text = table_text();
    let (_env, mut c, _a, port) = loop_setup(
        "gegenprobe",
        "[stream]
",
        &text,
    )
    .await;
    let r = ask(port, "alpha").await;
    assert!(r.complete);
    assert!(r.text() == sse_stream(&text), "Strom verändert");
    let list: Value = c.call("guards.events", Value::Null).await.unwrap();
    assert!(stream_events(&list).is_empty(), "{list}");
}

/// GW-021/AK7: Nicht gestreamte Antworten und Presets ohne Schleifenwächter bleiben unberührt,
/// auch bei einer Schleife.
#[tokio::test]
async fn gw_021_ak7_unberuehrt() {
    let text = LOOP_UNIT.repeat(300);
    let (_env, mut c, mut a, port) = loop_setup(
        "unberuehrt",
        "[stream]
",
        &text,
    )
    .await;
    let r = post(
        port,
        "/v1/chat/completions",
        &json!({"model": "alpha", "stream": false, "messages": []}).to_string(),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(r.json()["choices"][0]["message"]["content"] == text.as_str());
    // ohne Abschnitt [stream]: der ganze Strom
    save_guard(
        &mut c,
        "id = \"test\"
",
    )
    .await;
    a.guard = Some(infvr_core::guardrail::GuardRef {
        id: "test".into(),
        enabled: true,
    });
    save(&mut c, &a).await;
    let r = ask(port, "alpha").await;
    assert!(r.complete);
    assert!(r.text() == sse_stream(&text), "Strom verändert");
    let list: Value = c.call("guards.events", Value::Null).await.unwrap();
    assert!(stream_events(&list).is_empty(), "{list}");
}

// --- Phase 9: Stillstandswächter (Spec v1.9 §5) ----------------------------------------------

/// Setzt die simulierte Auslastung von GPU 0; `None` ohne Angabe der Auslastung.
fn busy(file: &Path, pct: Option<f32>) {
    let tmp = file.with_extension("tmp");
    let entry = match pct {
        Some(p) => format!("[{{\"index\": 0, \"used_mib\": 1000, \"busy_pct\": {p}}}]"),
        None => "[{\"index\": 0, \"used_mib\": 1000}]".to_string(),
    };
    std::fs::write(&tmp, entry).unwrap();
    std::fs::rename(&tmp, file).unwrap();
}

/// Endpunkt mit simulierter Telemetrie, Frist 2 s; das Preset erhält `extra`.
async fn stall_setup(
    name: &str,
    pct: Option<f32>,
    restart: bool,
    extra: &[&str],
) -> (Env, Client, ServerPreset, PathBuf, u16) {
    let (mut env, gpu) = with_vram(name);
    busy(&gpu, pct);
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", extra);
    save(&mut c, &a).await;
    set(&mut c, "stall_after_s", json!(2)).await;
    set(&mut c, "stall_restart", json!(restart)).await;
    let port = enable(&mut c).await;
    (env, c, a, gpu, port)
}

fn stall_events(events: &Value) -> Vec<Value> {
    events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "stall")
        .cloned()
        .collect()
}

/// Wartet auf ein Ereignis „Stillstand“.
async fn wait_stall(c: &mut Client, within: Duration) -> Value {
    let deadline = Instant::now() + within;
    loop {
        let list: Value = c.call("guards.events", Value::Null).await.unwrap();
        if let Some(e) = stall_events(&list).first() {
            return e.clone();
        }
        assert!(Instant::now() < deadline, "kein Stillstand gemeldet");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// GW-022/AK1, AK4, AK8: Schweigt die simulierte Engine bei unbeschäftigter GPU, meldet der
/// Dienst einen Stillstand (Frist und 15 s Messwerte); mit Neustart endet die offene Anfrage
/// mit `engine_stalled`, und dasselbe Preset startet neu.
#[tokio::test]
async fn gw_022_ak1_ak4_ak8_stillstand_mit_neustart() {
    let (_env, mut c, a, _gpu, port) = stall_setup(
        "stillstand",
        Some(1.0),
        true,
        &["--simulate-silence-after-bytes", "0"],
    )
    .await;
    let started = Instant::now();
    let pending = tokio::spawn(async move { ask(port, "alpha").await });
    let first = ready_pid(&wait_kind(&mut c, StateKind::Ready).await);
    let e = wait_stall(&mut c, Duration::from_secs(30)).await;
    let waited = started.elapsed();
    assert!(waited >= Duration::from_secs(15), "{waited:?}");
    assert_eq!(e["preset"], "Preset alpha");
    assert_eq!(e["open"], 1);
    assert!(e["silent_ms"].as_u64().unwrap() >= 2_000);
    assert_eq!(e["gpu_busy_pct"], json!(1.0));
    assert_eq!(e["restart"], true);
    // AK4: die offene Anfrage endet mit einem Fehler nach GW-008
    let r = tokio::time::timeout(Duration::from_secs(10), pending)
        .await
        .unwrap()
        .unwrap();
    assert!(r.text().contains("engine_stalled"), "{}", r.text());
    // dasselbe Preset läuft wieder, mit neuem Prozess
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let snap = c.status().await.unwrap();
        if let infvr_core::state::ServerState::Ready { pid, .. } = snap.state
            && pid != first
        {
            let id = snap.run.unwrap().preset_id;
            assert_eq!(id.as_deref(), Some(a.id.to_string().as_str()));
            break;
        }
        assert!(Instant::now() < deadline, "kein Neustart: {:?}", snap.state);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // die Meldung im Terminal stand vor dem Neustart; der Neustart leert den Ringspeicher
}

/// GW-022/AK2: Solange die GPU arbeitet, entsteht kein Ereignis.
#[tokio::test]
async fn gw_022_ak2_gpu_arbeitet_im_dienst() {
    let (_env, mut c, _a, _gpu, port) = stall_setup(
        "gpuarbeitet",
        Some(60.0),
        true,
        &["--simulate-silence-after-bytes", "0"],
    )
    .await;
    let pending = tokio::spawn(async move { ask(port, "alpha").await });
    tokio::time::sleep(Duration::from_secs(19)).await;
    let list: Value = c.call("guards.events", Value::Null).await.unwrap();
    assert!(stall_events(&list).is_empty(), "{list}");
    assert!(!pending.is_finished());
    pending.abort();
}

/// GW-022/AK3: Erhält eine von zwei offenen Anfragen Daten, entsteht kein Ereignis.
#[tokio::test]
async fn gw_022_ak3_eine_von_zweien_im_dienst() {
    let (mut env, gpu) = with_vram("einevonzwei");
    busy(&gpu, Some(0.0));
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    // erste Anfrage: schweigt; zweite: 30 Ereignisse im Abstand von 0,8 s
    let file = env.root.join("verlauf.txt");
    let slow = sse_stream(&"Daten fließen. ".repeat(10));
    std::fs::write(&file, format!(": schweigen\n\n\n=====\n{slow}")).unwrap();
    let file = file.display().to_string();
    let a = standard(
        &env,
        engine,
        "alpha",
        &["--simulate-conversation", &file, "--stream-delay-ms", "800"],
    );
    save(&mut c, &a).await;
    set(&mut c, "stall_after_s", json!(2)).await;
    let port = enable(&mut c).await;
    let silent = tokio::spawn(async move { ask(port, "alpha").await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let flowing = tokio::spawn(async move { ask(port, "alpha").await });
    tokio::time::sleep(Duration::from_secs(20)).await;
    assert!(!flowing.is_finished(), "der Strom sollte noch fließen");
    let list: Value = c.call("guards.events", Value::Null).await.unwrap();
    assert!(stall_events(&list).is_empty(), "{list}");
    silent.abort();
    flowing.abort();
}

/// GW-022/AK6: Ohne ermittelbare Auslastung entsteht das Ereignis nach der Frist mit Vermerk,
/// und es wird nie neu gestartet.
#[tokio::test]
async fn gw_022_ak6_auslastung_nicht_verfuegbar() {
    let (_env, mut c, _a, _gpu, port) = stall_setup(
        "ohnemesswert",
        None,
        true,
        &["--simulate-silence-after-bytes", "0"],
    )
    .await;
    let pending = tokio::spawn(async move { ask(port, "alpha").await });
    let first = ready_pid(&wait_kind(&mut c, StateKind::Ready).await);
    let e = wait_stall(&mut c, Duration::from_secs(10)).await;
    assert!(e["gpu_busy_pct"].is_null());
    assert_eq!(e["restart"], false);
    assert!(
        e["note"]
            .as_str()
            .unwrap()
            .starts_with("Auslastung nicht verfügbar"),
        "{e}"
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(ready_pid(&c.status().await.unwrap()), first);
    assert!(!pending.is_finished());
    pending.abort();
}

// --- DEV-006: Dienst zuerst ----------------------------------------------------------------

/// `infvr-ctl` mit den Verzeichnissen dieses Tests; gibt die JSON-Ausgabe zurück.
fn ctl(env: &Env, args: &[&str]) -> Value {
    let out = std::process::Command::new(CTL)
        .env("INFVR_DAEMON", DAEMON)
        .arg("--runtime-dir")
        .arg(&env.paths.runtime_dir)
        .arg("--state-dir")
        .arg(&env.paths.state_dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "infvr-ctl {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "infvr-ctl {args:?}: keine JSON-Ausgabe ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

/// DEV-006/AK1: Jede Funktion der Phase 9 ist über `infvr-ctl` auslösbar und abfragbar:
/// fester Modellname (GW-016, GW-017), Freigabe des GPU-Speichers (PROC-014), Leitplanken
/// (GW-018), Schleifen- und Stillstandswächter (GW-021, GW-022) samt ihrer Ereignisse.
#[tokio::test]
async fn dev_006_ak1_phase9_ueber_ctl() {
    let mut env = Env::new("ctl-phase9");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    let a = standard(&env, engine, "alpha", &[]);
    save(&mut c, &a).await;

    // fester Modellname: Ziel setzen und abfragen, Namen einstellen
    ctl(&env, &["ziel", "Preset alpha"]);
    assert_eq!(ctl(&env, &["ziel"])["target"]["id"], a.id.to_string());
    let t = ctl(&env, &["call", "gateway.target"]);
    assert_eq!(t["fixed_name"], "local-default");
    ctl(
        &env,
        &[
            "call",
            "settings.set",
            r#"{"key":"gateway_active_name","value":"aktiv"}"#,
        ],
    );

    // Freigabe des GPU-Speichers und Stillstandswächter: Einstellungen setzen und lesen
    for (key, value) in [
        ("gpu_release_wait_s", "45"),
        ("gpu_release_tolerance_mib", "512"),
        ("gpu_release_on_timeout", r#""start""#),
        ("stall_after_s", "90"),
        ("stall_gpu_idle_percent", "3"),
        ("stall_restart", "true"),
        ("stall_restart_window_s", "600"),
    ] {
        let params = format!(r#"{{"key":"{key}","value":{value}}}"#);
        ctl(&env, &["call", "settings.set", &params]);
    }
    let s = ctl(&env, &["call", "settings.get"]);
    assert_eq!(s["settings"]["gateway_active_name"], "aktiv");
    assert_eq!(s["settings"]["gpu_release_wait_s"], 45);
    assert_eq!(s["settings"]["stall_after_s"], 90);
    assert_eq!(s["settings"]["stall_restart_window_s"], 600);
    assert_eq!(ctl(&env, &["call", "gateway.status"])["enabled"], false);

    // Leitplanken: auflisten, eigene Fassung speichern, lesen, zurücksetzen; am Preset anwenden
    let list = ctl(&env, &["call", "guards.list"]);
    assert!(list.to_string().contains("qwen4-denken"), "{list}");
    let text = "id = \"eigen\"\ntitle = \"Eigen\"\n[stream]\n";
    let params = json!({ "id": "eigen", "text": text }).to_string();
    ctl(&env, &["call", "guards.save", &params]);
    let doc = ctl(&env, &["call", "guards.get", r#"{"id":"eigen"}"#]);
    assert_eq!(doc["text"], text, "{doc}");
    let mut b = a.clone();
    b.guard = Some(infvr_core::guardrail::GuardRef {
        id: "eigen".into(),
        enabled: true,
    });
    let params = json!({ "preset": b }).to_string();
    ctl(&env, &["call", "presets.save", &params]);
    ctl(&env, &["call", "guards.reset", r#"{"id":"eigen"}"#]);

    // Ereignisse der Leitplanken und der Wächter
    assert!(ctl(&env, &["call", "guards.events"]).is_array());
    drop(c);
}
