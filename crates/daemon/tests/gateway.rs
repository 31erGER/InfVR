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
    /// Kennzeichen in den Argumenten der Engines dieses Tests
    marker: String,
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
    if headers.get("transfer-encoding").map(String::as_str) == Some("chunked") {
        let mut out = Vec::new();
        let mut rest = &body[..];
        while let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") {
            let size = usize::from_str_radix(std::str::from_utf8(&rest[..pos]).unwrap().trim(), 16)
                .unwrap_or(0);
            if size == 0 {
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

/// GW-002/AK1, AK3, CMD-008/AK1: `GET /v1/models` nennt Namen und Aliase aller
/// Standard-Presets, ohne einen Server zu starten; je Modell höchstens ein Standard.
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
    assert_eq!(ids, vec!["alpha-lang", "beta"]);
    assert_eq!(a.json()["object"], "list");
    assert_eq!(c.status().await.unwrap().state.kind(), StateKind::Idle);
    assert_eq!(env.engines_alive(), 0);

    for (name, preset) in [("alpha-lang", "Alpha lang"), ("beta", "Preset beta")] {
        let answer = ask(port, name).await;
        assert_eq!(answer.status, 200, "{name}: {}", answer.text());
        assert_eq!(tokens(&answer).1, vec![name.to_string()]);
        assert_eq!(status(&mut c).await["state"]["preset"], preset);
    }
    c.stop().await.unwrap();
}

/// GW-003/AK2: Doppelte Namen erreichbarer Presets verhindern das Speichern; beide werden
/// genannt.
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
    // ohne Markierung als Standard ist es nicht erreichbar und darf gespeichert werden
    b.default_for_model = false;
    save(&mut c, &b).await;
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

/// GW-006/AK2: Läuft eine Anfrage bei Ablauf der Abarbeitungsfrist noch, erhält ihr Client
/// einen Fehler, der den Wechsel nennt, und es wird gewechselt.
#[tokio::test]
async fn gw_006_ak2_frist_ueberschritten() {
    let mut env = Env::new("frist");
    let mut c = env.client().await;
    let engine = register(&mut c, "mock").await;
    save(
        &mut c,
        &standard(&env, engine, "langsam", &["--simulate-response-ms", "8000"]),
    )
    .await;
    save(&mut c, &standard(&env, engine, "flink", &[])).await;
    let port = enable(&mut c).await;
    set(&mut c, "gateway_drain_s", json!(1)).await;
    // langsam laden und eine Anfrage laufen lassen
    let first = ask(port, "flink").await;
    assert_eq!(first.status, 200);
    let slow = tokio::spawn(async move { ask(port, "langsam").await });
    let deadline = Instant::now() + Duration::from_secs(10);
    while status(&mut c).await["running"] != 1 {
        assert!(Instant::now() < deadline, "langsame Anfrage läuft nicht");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let started = Instant::now();
    let fast = ask(port, "flink").await;
    assert_eq!(fast.status, 200, "{}", fast.text());
    assert!(
        started.elapsed() < Duration::from_secs(6),
        "{:?}",
        started.elapsed()
    );
    let slow = slow.await.unwrap();
    assert_eq!(slow.status, 503, "{}", slow.text());
    assert!(slow.text().contains("Wechsel"), "{}", slow.text());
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
