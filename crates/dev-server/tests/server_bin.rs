//! Das Programm `infvr-server` als Ganzes (DIST-012, DIST-015, DIST-016) gegen die
//! simulierte Engine. Nur unter Linux; ausgeführt in der Container-Umgebung Stufe 1.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use infvr_core::cmdline::{CommandSpec, Segment, SegmentKind};
use infvr_core::state::StateKind;
use infvr_daemon::client::Client;
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::LaunchRequest;
use serde_json::Value;

const SERVER: &str = env!("CARGO_BIN_EXE_infvr-server");
const DEV: &str = env!("CARGO_BIN_EXE_infvr-dev");
const KEY: &str = "geheimer-zugang-0815";

fn mock_engine() -> PathBuf {
    Path::new(SERVER)
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden – vorher `cargo build --workspace --bins`")
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn wait_until(limit: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    cond()
}

/// Ein laufendes `infvr-server` mit eigenen Verzeichnissen; endet mit dem Test.
struct Running {
    child: Child,
    port: u16,
    root: PathBuf,
    paths: Paths,
    stderr: Arc<Mutex<String>>,
}

impl Running {
    fn start(name: &str, listen_ip: &str, env: &[(&str, &str)]) -> Running {
        let root = std::env::temp_dir().join(format!("infvr-srv-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let port = free_port();
        let paths = Paths {
            runtime_dir: root.join("run"),
            state_dir: root.join("state"),
        };
        let mut cmd = Command::new(SERVER);
        cmd.args(["--listen", &format!("{listen_ip}:{port}")])
            .args(["--secret-store", "memory", "--telemetry", "none"])
            .arg("--config-dir")
            .arg(root.join("config"))
            .arg("--data-dir")
            .arg(root.join("data"))
            .arg("--cache-dir")
            .arg(root.join("cache"))
            .arg("--state-dir")
            .arg(&paths.state_dir)
            .arg("--runtime-dir")
            .arg(&paths.runtime_dir)
            .env_remove("INFVR_ZUGANG")
            .env_remove("INFVR_VEROEFFENTLICHT_AN")
            .env_remove("INFVR_ERLAUBTE_NAMEN")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().unwrap();
        let stderr = Arc::new(Mutex::new(String::new()));
        let sink = stderr.clone();
        let pipe = child.stderr.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                let mut s = sink.lock().unwrap();
                s.push_str(&line);
                s.push('\n');
            }
        });
        let running = Running {
            child,
            port,
            root,
            paths,
            stderr,
        };
        assert!(
            wait_until(Duration::from_secs(10), || running
                .log()
                .contains("lauscht auf")
                && TcpStream::connect(("127.0.0.1", port)).is_ok()),
            "Server startet nicht: {}",
            running.log()
        );
        running
    }

    fn log(&self) -> String {
        self.stderr.lock().unwrap().clone()
    }

    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Eine HTTP-Anfrage; liefert Statuscode und Rumpf.
    fn http(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: {}\r\n",
            self.host(),
            body.len()
        );
        for (k, v) in headers {
            request.push_str(&format!("{k}: {v}\r\n"));
        }
        request.push_str("\r\n");
        request.push_str(body);
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = Vec::new();
        let _ = stream.read_to_end(&mut raw);
        let text = String::from_utf8_lossy(&raw).into_owned();
        let status = text
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let body = text
            .split_once("\r\n\r\n")
            .map(|(_, b)| b.to_string())
            .unwrap_or_default();
        (status, body)
    }

    fn rpc(&self, method: &str) -> Value {
        let (status, body) = self.http(
            "POST",
            "/api/rpc",
            &[("Content-Type", "application/json")],
            &format!("{{\"method\":\"{method}\"}}"),
        );
        assert_eq!(status, 200, "{body}");
        // Der Rumpf kann in Stücken übertragen sein; das JSON beginnt bei der ersten Klammer.
        let start = body.find('{').unwrap();
        let end = body.rfind('}').unwrap();
        serde_json::from_str(&body[start..=end]).unwrap()
    }

    /// Öffnet den Kanal der Terminalausgabe wie ein Browser-Tab und liest den ersten
    /// Stand; die Verbindung endet mit dem Rückgabewert (Tab geschlossen).
    fn open_tab(&self) -> Value {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let request = format!(
            "GET /api/events HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\n\
             Connection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
            host = self.host()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut reader = BufReader::new(stream);
        let mut status = String::new();
        reader.read_line(&mut status).unwrap();
        assert!(status.contains("101"), "kein WebSocket: {status}");
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line.is_empty() {
                break;
            }
        }
        // erster Rahmen: Text, unmaskiert, Länge in 7, 16 oder 64 Bit
        let mut head = [0u8; 2];
        reader.read_exact(&mut head).unwrap();
        assert_eq!(head[0] & 0x0f, 1, "Textrahmen erwartet");
        let len = match head[1] & 0x7f {
            126 => {
                let mut b = [0u8; 2];
                reader.read_exact(&mut b).unwrap();
                usize::from(u16::from_be_bytes(b))
            }
            127 => {
                let mut b = [0u8; 8];
                reader.read_exact(&mut b).unwrap();
                usize::try_from(u64::from_be_bytes(b)).unwrap()
            }
            n => usize::from(n),
        };
        let mut payload = vec![0u8; len];
        reader.read_exact(&mut payload).unwrap();
        serde_json::from_slice(&payload).unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let pid = self.child.id().to_string();
        let _ = Command::new("kill").arg(&pid).status();
        if !wait_until(Duration::from_secs(15), || {
            matches!(self.child.try_wait(), Ok(Some(_)))
        }) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn launch(port: u16, extra: &[&str]) -> LaunchRequest {
    let program = mock_engine().display().to_string();
    let mut argv: Vec<String> = vec![
        "serve".into(),
        "mock-model".into(),
        "--port".into(),
        port.to_string(),
    ];
    argv.extend(extra.iter().map(|a| (*a).to_string()));
    let mut segments = vec![Segment {
        kind: SegmentKind::Program,
        text: program.clone(),
    }];
    segments.extend(argv.iter().map(|a| Segment {
        kind: SegmentKind::Raw,
        text: a.clone(),
    }));
    LaunchRequest {
        command: CommandSpec {
            env: BTreeMap::new(),
            program,
            args: argv,
            segments,
        },
        health_url: format!("http://127.0.0.1:{port}/health"),
        endpoint_url: format!("http://127.0.0.1:{port}"),
        stop_grace_ms: 2000,
        label: "Tab-Test".into(),
        config_file: None,
        settings: None,
        preset_id: None,
        session_log: None,
        precheck: None,
        display: None,
        mask: vec![],
        banner: None,
        container: None,
    }
}

/// DIST-012/AK1: Ein Programm, ein Port: Oberfläche, Schnittstelle und Kanal der
/// Terminalausgabe; ein zweiter Prozess für die Oberfläche ist nicht nötig.
/// DIST-012/AK4: Wird der Browser-Tab geschlossen, läuft ein gestarteter Server der Engine
/// weiter; das Wiederöffnen zeigt dieselbe Instanz mit ihrem Ausgabeverlauf (PROC-012).
/// DIST-021/AK1, AK2 und AK3: Das Programm protokolliert Start, Zustände der Engine und das
/// Ende im Terminal, je Zeile mit Uhrzeit und Bereich.
#[tokio::test(flavor = "multi_thread")]
async fn dist_021_ak1_ak2_ak3_protokoll_im_terminal() {
    let mut server = Running::start("protokoll", "127.0.0.1", &[]);
    let log = server.log();
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        log.contains(&format!(
            "[server] infvr-server {version} lauscht auf http://127.0.0.1:{}",
            server.port
        )),
        "{log}"
    );
    assert!(log.contains("[server] Daten in "), "{log}");

    let mut client = Client::connect(&server.paths).await.unwrap();
    let engine_port = free_port();
    client.start(&launch(engine_port, &[])).await.unwrap();
    let ready = format!("[engine] bereit: http://127.0.0.1:{engine_port}");
    assert!(
        wait_until(Duration::from_secs(15), || server.log().contains(&ready)),
        "{}",
        server.log()
    );
    let log = server.log();
    assert!(log.contains("[engine] startet"), "{log}");
    assert!(log.contains("[engine] Befehl: "), "{log}");
    for line in log.lines() {
        let (clock, rest) = line.split_once(' ').unwrap_or_default();
        assert!(
            clock.len() == 8 && clock.as_bytes()[2] == b':' && rest.starts_with('['),
            "Zeile ohne Uhrzeit und Bereich: {line}"
        );
    }

    drop(client);
    let pid = server.child.id().to_string();
    let _ = Command::new("kill").arg(&pid).status();
    assert!(
        wait_until(Duration::from_secs(15), || matches!(
            server.child.try_wait(),
            Ok(Some(_))
        )),
        "Programm endet nicht"
    );
    assert!(
        wait_until(Duration::from_secs(2), || server
            .log()
            .contains("[server] beendet (SIGTERM); Engine-Server beendet")),
        "{}",
        server.log()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn dist_012_ak1_ak4_ein_programm_und_tab_schliessen() {
    let server = Running::start("tab", "127.0.0.1", &[]);

    let (status, page) = server.http("GET", "/", &[], "");
    assert_eq!(status, 200);
    // eingebaute Oberfläche oder der Hinweis, dass keine eingebaut wurde – beides eine Seite
    assert!(page.to_lowercase().contains("<!doctype html"), "{page}");
    let (status, hello) = server.http("GET", "/api/hello", &[], "");
    assert_eq!(status, 200);
    assert!(hello.contains("\"protocol\""));
    assert_eq!(server.rpc("status")["Ok"]["state"]["state"], "idle");

    // Der lokale Kanal des Dienstes besteht auch im Server-Modus (infvr-ctl, Systemprüfung).
    let mut client = Client::connect(&server.paths).await.unwrap();
    let engine_port = free_port();
    client
        .start(&launch(engine_port, &["--simulate-ticker-ms", "50"]))
        .await
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let pid = loop {
        let state = client.status().await.unwrap().state;
        if state.kind() == StateKind::Ready {
            break state.pid().unwrap();
        }
        assert!(Instant::now() < deadline, "nicht bereit: {state:?}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    };

    // Tab öffnen: vollständiger Stand; Tab schließen.
    let first = server.open_tab();
    assert_eq!(first["kind"], "resync");
    assert_eq!(first["snapshot"]["state"]["state"], "ready");
    assert_eq!(first["snapshot"]["state"]["pid"], pid);
    let lines_before = first["snapshot"]["lines"].as_array().unwrap().len();

    // Der Server läuft ohne Tab weiter und schreibt Ausgabe.
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(server.rpc("status")["Ok"]["state"]["pid"], pid);

    // Wiederöffnen: dieselbe Instanz, der Verlauf enthält die Ausgabe der Abwesenheit.
    let second = server.open_tab();
    assert_eq!(second["snapshot"]["state"]["state"], "ready");
    assert_eq!(second["snapshot"]["state"]["pid"], pid);
    assert_eq!(
        second["snapshot"]["state"]["started_at_ms"],
        first["snapshot"]["state"]["started_at_ms"]
    );
    let lines = second["snapshot"]["lines"].as_array().unwrap();
    assert!(lines.len() > lines_before, "kein Verlauf der Abwesenheit");
    assert!(lines.iter().any(|l| l.as_str().unwrap().contains("tick")));

    client.stop().await.unwrap();
}

/// DIST-015/AK3, AK4: An einer offenen Adresse ohne Zugangsschlüssel warnt das Programm
/// beim Start deutlich; mit Schlüssel warnt es nicht, verlangt ihn und nennt ihn nirgends.
#[test]
fn dist_015_ak3_ak4_startmeldung_und_schluessel() {
    let open = Running::start("offen", "0.0.0.0", &[]);
    assert!(open.log().contains("WARNUNG"), "{}", open.log());
    drop(open);

    // Die Compose-Datei teilt mit, dass sie nur an 127.0.0.1 veröffentlicht.
    let published = Running::start(
        "compose",
        "0.0.0.0",
        &[("INFVR_VEROEFFENTLICHT_AN", "127.0.0.1")],
    );
    assert!(!published.log().contains("WARNUNG"), "{}", published.log());
    drop(published);

    let keyed = Running::start("schluessel", "0.0.0.0", &[("INFVR_ZUGANG", KEY)]);
    assert!(!keyed.log().contains("WARNUNG"), "{}", keyed.log());
    let (status, body) = keyed.http(
        "POST",
        "/api/rpc",
        &[("Content-Type", "application/json")],
        "{\"method\":\"status\"}",
    );
    assert_eq!(status, 401);
    assert!(!body.contains("idle"));
    let (status, _) = keyed.http(
        "POST",
        "/api/rpc",
        &[
            ("Content-Type", "application/json"),
            ("Authorization", &format!("Bearer {KEY}")),
        ],
        "{\"method\":\"status\"}",
    );
    assert_eq!(status, 200);
    let (status, _) = keyed.http("GET", "/api/bereit", &[], "");
    assert_eq!(status, 204);
    // Ein fremder Host bleibt auch mit Schlüssel abgewiesen (DIST-015/AK1).
    let mut stream = TcpStream::connect(("127.0.0.1", keyed.port)).unwrap();
    stream
        .write_all(b"GET /api/hello HTTP/1.1\r\nHost: boese.example\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
    assert!(!keyed.log().contains(KEY), "Schlüssel in der Ausgabe");
}

/// Rohe HTTP-Anfrage mit eigenem `Host`; liefert Statuscode und Rumpf.
fn raw_get(port: u16, host: &str, extra: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(
            format!("GET /v1/models HTTP/1.1\r\nHost: {host}\r\n{extra}Connection: close\r\n\r\n")
                .as_bytes(),
        )
        .unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    let status = answer
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, answer)
}

/// GW-015/AK1, AK4: Im Server-Modus gelten die erlaubten Namen auch für den
/// Modell-Endpunkt; über sie braucht er den Zugangsschlüssel, über die Loopback-Namen nicht.
#[test]
fn gw_015_ak1_ak4_endpunkt_im_server_modus() {
    let keyed = Running::start(
        "endpunkt",
        "127.0.0.1",
        &[
            ("INFVR_ZUGANG", KEY),
            ("INFVR_ERLAUBTE_NAMEN", "server.lan:1"),
        ],
    );
    let gw_port = free_port();
    let auth = format!("Bearer {KEY}");
    for (key, value) in [
        ("gateway_port", gw_port.to_string()),
        ("gateway_enabled", "true".into()),
    ] {
        let (status, body) = keyed.http(
            "POST",
            "/api/rpc",
            &[
                ("Content-Type", "application/json"),
                ("Authorization", &auth),
            ],
            &format!(
                "{{\"method\":\"settings.set\",\"params\":{{\"key\":\"{key}\",\"value\":{value}}}}}"
            ),
        );
        assert_eq!(status, 200, "{body}");
    }
    assert!(
        wait_until(Duration::from_secs(5), || TcpStream::connect((
            "127.0.0.1",
            gw_port
        ))
        .is_ok()),
        "Endpunkt lauscht nicht"
    );
    let (status, answer) = raw_get(gw_port, &format!("127.0.0.1:{gw_port}"), "");
    assert_eq!(status, 200, "{answer}");
    let (status, answer) = raw_get(gw_port, &format!("server.lan:{gw_port}"), "");
    assert_eq!(status, 401, "{answer}");
    assert!(
        answer.contains("INFVR_ZUGANG") && !answer.contains(KEY),
        "{answer}"
    );
    let (status, answer) = raw_get(
        gw_port,
        &format!("server.lan:{gw_port}"),
        &format!("Authorization: Bearer {KEY}\r\n"),
    );
    assert_eq!(status, 200, "{answer}");
    let (status, answer) = raw_get(
        gw_port,
        &format!("anderer.lan:{gw_port}"),
        &format!("Authorization: Bearer {KEY}\r\n"),
    );
    assert_eq!(status, 403, "{answer}");
    assert!(!keyed.log().contains(KEY), "Schlüssel in der Ausgabe");
}

fn output(program: &str, args: &[&str], env: &[(&str, &str)]) -> String {
    let mut cmd = Command::new(program);
    cmd.args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{program} {args:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// DIST-016/AK1, AK2: Server-Modus und Entwicklungsserver nennen ihre Schalter samt
/// Variable und ihre Version; die Verzeichnis-Variablen wirken in beiden gleich.
#[test]
fn dist_016_ak1_ak2_schalter_version_und_verzeichnisse() {
    let dirs = [
        ("INFVR_CONFIG_DIR", "/x/config"),
        ("INFVR_DATA_DIR", "/x/data"),
        ("INFVR_CACHE_DIR", "/x/cache"),
        ("INFVR_STATE_DIR", "/x/state"),
        ("INFVR_RUNTIME_DIR", "/x/run"),
    ];
    for (program, name) in [(SERVER, "infvr-server"), (DEV, "infvr-dev")] {
        let help = output(program, &["--help"], &[]);
        for expected in [
            "--listen",
            "INFVR_LISTEN",
            "INFVR_ERLAUBTE_NAMEN",
            "INFVR_ZUGANG",
            "--config-dir",
            "INFVR_CONFIG_DIR",
            "INFVR_DATA_DIR",
            "INFVR_CACHE_DIR",
            "INFVR_STATE_DIR",
            "--version",
        ] {
            assert!(help.contains(expected), "{name} --help ohne {expected}");
        }
        assert_eq!(
            output(program, &["--version"], &[]),
            format!("{name} {}\n", env!("CARGO_PKG_VERSION"))
        );
        let listed = output(program, &["--dirs"], &dirs);
        for (var, dir) in dirs {
            assert!(
                listed.contains(&format!("{var}={dir}\n")),
                "{name}: {listed}"
            );
        }
        // Ein Schalter geht der Variable vor.
        let listed = output(program, &["--dirs", "--data-dir", "/y/data"], &dirs);
        assert!(listed.contains("INFVR_DATA_DIR=/y/data\n"), "{listed}");
    }
}
