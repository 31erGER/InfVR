//! Logik der Anwendungshülle ohne Fenster: Verbindung zum Dienst, Ereignisse,
//! Schließen bei laufendem Server, Einzelinstanz und Ort des Dienstprogramms
//! (DEV-002/AK1, PROC-011/AK3, AK6, PROC-013/AK1, AK4, DIST-001/AK1).
//! DIST-018/AK2: Die Hülle spricht nur über die Transportschnittstelle mit dem Dienst.
//! DIST-018/AK3: Diese Tests ohne Fenster laufen in der Gesamtprüfung weiter mit.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use infvr_app::bridge::{Bridge, CloseRequest, EventSink, needs_warning};
use infvr_app::daemon_bin;
use infvr_app::single_instance::{self, Instance};
use infvr_core::preset::ServerPreset;
use infvr_core::settings::ParamPath;
use infvr_core::state::{ServerState, StateKind};
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{
    DaemonInfo, ErrorKind, Event, PROTOCOL, RemoteError, Request, ServerMsg, VERSION,
};
use infvr_daemon::server::LocalChannel;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use uuid::Uuid;

/// Das Dienstprogramm liegt im selben Build-Verzeichnis (`cargo build --workspace --bins`).
fn built(name: &str) -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|a| a.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{name} fehlt – zuerst cargo build --workspace --bins"))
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
    bridge: Arc<Bridge>,
}

impl Env {
    fn new(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("infvr-shell-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths {
            runtime_dir: root.join("run"),
            state_dir: root.join("state"),
        };
        let args = [
            "--idle-timeout-ms",
            "500",
            "--config-dir",
            &root.join("config").display().to_string(),
            "--cache-dir",
            &root.join("cache").display().to_string(),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let bridge = Arc::new(Bridge::new(paths.clone(), built("infvr-daemon"), args));
        Env {
            root,
            paths,
            bridge,
        }
    }

    async fn daemon_pid(&self) -> u32 {
        self.bridge.welcome().await.unwrap().daemon_pid
    }

    async fn start_mock_server(&self) -> ServerPreset {
        self.start_mock_server_with(&[]).await
    }

    async fn start_mock_server_with(&self, extra: &[&str]) -> ServerPreset {
        let reg = self
            .bridge
            .rpc(
                "engines.register",
                json!({ "program": built("mock-engine"), "name": "Mock" }),
            )
            .await
            .unwrap();
        let engine: Uuid = serde_json::from_value(reg["installation"]["id"].clone()).unwrap();
        let mut p = ServerPreset::new(Uuid::new_v4(), "Hüllentest", engine);
        p.settings.model_ref = Some("org/model".into());
        p.settings.set(ParamPath::top("--port"), json!(free_port()));
        p.settings.raw_extra = extra.iter().map(|s| s.to_string()).collect();
        self.bridge
            .rpc("server.start", json!({ "preset": p }))
            .await
            .unwrap();
        self.wait_kind(StateKind::Ready).await;
        p
    }

    async fn wait_kind(&self, kind: StateKind) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let snap = self.bridge.rpc("status", Value::Null).await.unwrap();
            let state: ServerState = serde_json::from_value(snap["state"].clone()).unwrap();
            if state.kind() == kind {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{kind:?} nicht erreicht: {state:?}"
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        // Dienst beenden: SIGTERM an alle Dienste dieses Testverzeichnisses.
        if let Ok(out) = std::process::Command::new("pgrep")
            .args(["-f", &self.root.display().to_string()])
            .output()
        {
            for pid in String::from_utf8_lossy(&out.stdout).split_whitespace() {
                let _ = std::process::Command::new("kill").arg(pid).status();
            }
        }
        std::thread::sleep(Duration::from_millis(200));
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// DEV-002/AK1: Die Hülle reicht Aufrufe unverändert an dieselbe Anwendungslogik weiter
/// wie der Entwicklungsserver; Fehler kommen als `RemoteError` zurück.
#[tokio::test]
async fn dev_002_ak1_aufrufe_wie_beim_entwicklungsserver() {
    let env = Env::new("rpc");
    let adapters = env.bridge.rpc("adapters.list", Value::Null).await.unwrap();
    assert!(
        adapters.as_array().is_some_and(|a| !a.is_empty()),
        "{adapters}"
    );
    let err = env
        .bridge
        .rpc("gibt.es.nicht", Value::Null)
        .await
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::BadRequest, "{err}");
    // Steuerbefehle der Verbindung selbst sind der Hülle vorbehalten.
    for reserved in ["hello", "attach"] {
        let err = env.bridge.rpc(reserved, Value::Null).await.unwrap_err();
        assert_eq!(err.kind, ErrorKind::BadRequest, "{reserved}");
    }
    // Gleichzeitige Aufrufe blockieren einander nicht und landen beim selben Dienst.
    let (a, b) = tokio::join!(env.daemon_pid(), env.daemon_pid());
    assert_eq!(a, b);
}

#[derive(Default)]
struct Collect {
    seen: Mutex<Vec<String>>,
    /// Summe der weitergegebenen Ausgabe in Bytes
    output_bytes: AtomicUsize,
    /// letzte Zeilen des zuletzt gesendeten vollständigen Stands
    last_resync_line: Mutex<String>,
}

impl EventSink for Collect {
    fn event(&self, event: &Event) {
        match event {
            Event::Output { text } => {
                self.output_bytes.fetch_add(text.len(), Ordering::SeqCst);
            }
            Event::Resync { snapshot } => {
                let start = snapshot.lines.len().saturating_sub(20);
                *self.last_resync_line.lock().unwrap() = snapshot.lines[start..].join(
                    "
",
                );
            }
            _ => {}
        }
        let kind = match event {
            Event::Resync { .. } => "resync",
            Event::State { .. } => "state",
            Event::Output { .. } => "output",
            Event::Notice { .. } => "notice",
            Event::Job { .. } => "job",
            Event::JobOutput { .. } => "job_output",
            Event::CatalogChanged => "catalog_changed",
            Event::CatalogProgress { .. } => "catalog_progress",
            Event::ForeignDaemon { .. } => "foreign_daemon",
            Event::Gateway { .. } => "gateway",
            Event::Control { .. } => "control",
            Event::Download { .. } => "download",
        };
        self.seen.lock().unwrap().push(kind.into());
    }
    fn connection(&self, connected: bool) {
        self.seen
            .lock()
            .unwrap()
            .push(if connected { "verbunden" } else { "getrennt" }.into());
    }
}

impl Collect {
    async fn wait_for(&self, pattern: &[&str]) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            {
                let seen = self.seen.lock().unwrap();
                if seen.windows(pattern.len()).any(|w| w == pattern) {
                    return;
                }
                assert!(Instant::now() < deadline, "{pattern:?} fehlt in {seen:?}");
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

/// PROC-011/AK3: Beim Verbinden zuerst der vollständige Stand, danach live; auf Wunsch der
/// Oberfläche erneut der vollständige Stand. Endet der Dienst, verbindet sich die Hülle
/// neu und startet ihn bei Bedarf (PROC-012/AK1).
#[tokio::test]
async fn proc_011_ak3_ereignisse_mit_vollstaendigem_stand() {
    let env = Env::new("events");
    let sink = Arc::new(Collect::default());
    let task = tokio::spawn({
        let bridge = env.bridge.clone();
        let sink = sink.clone();
        async move { bridge.run_events(sink.as_ref()).await }
    });
    sink.wait_for(&["verbunden", "resync"]).await;
    env.start_mock_server().await;
    sink.wait_for(&["state"]).await;
    sink.seen.lock().unwrap().clear();
    env.bridge.request_resync();
    sink.wait_for(&["verbunden", "resync"]).await;

    let first = env.daemon_pid().await;
    let _ = std::process::Command::new("kill")
        .args(["-9", &first.to_string()])
        .status();
    sink.wait_for(&["getrennt"]).await;
    sink.wait_for(&["verbunden", "resync"]).await;
    assert_ne!(env.daemon_pid().await, first, "neuer Dienst");
    task.abort();
}

/// RES-001/AK2, AK3: Die Hülle reicht eine Ausgabeflut nicht vollständig an die
/// Web-Ansicht weiter, sondern gebündelt und auf das Ende gekappt; danach folgt der
/// vollständige Stand, sodass der Verlauf lückenlos ist. Das Volumen in der Oberfläche
/// hängt damit nicht von der Ausgabemenge der Engine ab.
#[tokio::test]
async fn res_001_ak2_ak3_flut_gebuendelt_und_gekappt() {
    let env = Env::new("flood");
    let sink = Arc::new(Collect::default());
    let task = tokio::spawn({
        let bridge = env.bridge.clone();
        let sink = sink.clone();
        async move { bridge.run_events(sink.as_ref()).await }
    });
    sink.wait_for(&["verbunden", "resync"]).await;
    // 200 000 Zeilen ≈ 12 MB Ausgabe
    env.start_mock_server_with(&["--simulate-log-flood", "200000"])
        .await;
    let deadline = Instant::now() + Duration::from_secs(60);
    while !sink.last_resync_line.lock().unwrap().contains("FLOOD_DONE") {
        assert!(
            Instant::now() < deadline,
            "nach der Flut fehlt der vollständige Stand; weitergegeben: {} Bytes",
            sink.output_bytes.load(Ordering::SeqCst)
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let passed = sink.output_bytes.load(Ordering::SeqCst);
    assert!(
        passed < 2 * 1024 * 1024,
        "{passed} Bytes Ausgabe an die Oberfläche weitergereicht"
    );
    env.bridge.rpc("stop", Value::Null).await.unwrap();
    task.abort();
}

/// PROC-013/AK4: Ohne laufenden Server schließt die Oberfläche ohne Warnung.
/// PROC-013/AK1: Mit laufendem Server warnt sie und nennt ihn.
#[tokio::test]
async fn proc_013_ak1_ak4_schliessen() {
    let env = Env::new("close");
    assert_eq!(env.bridge.close_request().await, CloseRequest::Exit);
    let p = env.start_mock_server().await;
    match env.bridge.close_request().await {
        CloseRequest::Ask { label } => assert_eq!(label, p.name),
        other => panic!("Warnung erwartet, war {other:?}"),
    }
    env.bridge.rpc("stop", Value::Null).await.unwrap();
    assert_eq!(env.bridge.close_request().await, CloseRequest::Exit);
}

/// PROC-013/AK1, AK4: Welche Zustände als laufender Server gelten.
#[test]
fn proc_013_ak4_zustaende_mit_warnung() {
    let warn = |s: ServerState| needs_warning(&s);
    assert!(!warn(ServerState::Idle));
    assert!(warn(ServerState::Inspecting));
    assert!(warn(ServerState::Downloading {
        pid: 1,
        started_at_ms: 0,
        progress_pct: None,
        current_file: None
    }));
    assert!(warn(ServerState::Starting {
        pid: 1,
        started_at_ms: 0,
        stage: String::new()
    }));
    assert!(warn(ServerState::Ready {
        pid: 1,
        started_at_ms: 0,
        endpoint_url: String::new()
    }));
    assert!(!warn(ServerState::Stopping {
        pid: 1,
        escalated: false
    }));
    assert!(!warn(ServerState::Crashed {
        exit_code: Some(1),
        signal: None,
        last_error: String::new()
    }));
}

/// PROC-011/AK6: Ein zweiter Start verwaltet nichts selbst, sondern holt das bestehende
/// Fenster nach vorn und endet.
#[test]
fn proc_011_ak6_zweiter_start_holt_fenster() {
    let dir = std::env::temp_dir().join(format!("infvr-single-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shown = Arc::new(AtomicUsize::new(0));
    let first = match single_instance::acquire(&dir).unwrap() {
        Instance::Primary(p) => p,
        Instance::Secondary => panic!("erster Start muss die Instanz werden"),
    };
    let counter = shown.clone();
    first.serve(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    assert!(matches!(
        single_instance::acquire(&dir).unwrap(),
        Instance::Secondary
    ));
    let deadline = Instant::now() + Duration::from_secs(5);
    while shown.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(shown.load(Ordering::SeqCst), 1);
    let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700, "nur für den Benutzer");
    drop(first);
    assert!(
        matches!(
            single_instance::acquire(&dir).unwrap(),
            Instance::Primary(_)
        ),
        "nach dem Ende der ersten Instanz wird ein neuer Start wieder die Instanz"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// DIST-001/AK1: Das Dienstprogramm liegt neben der Anwendung (.deb). Aus einem AppImage
/// heraus wird es an einen festen Ort kopiert, weil der Dienst die Anwendung überlebt und
/// das eingehängte Abbild mit ihr verschwindet.
#[test]
fn dist_001_ak1_ort_des_dienstprogramms() {
    let root = std::env::temp_dir().join(format!("infvr-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bin = root.join("usr/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("infvr");
    std::fs::write(&exe, b"app").unwrap();
    let daemon = bin.join(daemon_bin::DAEMON_NAME);
    std::fs::write(&daemon, b"#!/bin/sh\n").unwrap();
    let data = root.join("data");

    assert_eq!(daemon_bin::locate(&exe, false, &data).unwrap(), daemon);

    let copied = daemon_bin::locate(&exe, true, &data).unwrap();
    assert!(copied.starts_with(&data), "{}", copied.display());
    assert!(
        copied
            .file_name()
            .unwrap()
            .to_string_lossy()
            .contains(infvr_daemon::protocol::VERSION)
    );
    assert_eq!(std::fs::read(&copied).unwrap(), b"#!/bin/sh\n");
    let mode = std::fs::metadata(&copied).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0o111, "ausführbar");
    // Ein zweiter Aufruf nutzt die vorhandene Kopie.
    assert_eq!(daemon_bin::locate(&exe, true, &data).unwrap(), copied);
    // GW-010/AK3: Der feste Verweis zeigt auf die Kopie dieser Version, auch wenn er vorher
    // auf eine ältere zeigte.
    let link = data.join("bin").join(daemon_bin::DAEMON_NAME);
    let same = |a: &std::path::Path, b: &std::path::Path| {
        std::fs::canonicalize(a).unwrap() == std::fs::canonicalize(b).unwrap()
    };
    assert!(same(&link, &copied));
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("infvr-daemon-0.0.1", &link).unwrap();
    daemon_bin::locate(&exe, true, &data).unwrap();
    assert!(same(&link, &copied));
    // Fehlt das Dienstprogramm, ist das ein Fehler mit verständlicher Meldung.
    std::fs::remove_file(&daemon).unwrap();
    let err = daemon_bin::locate(&exe, false, &data).unwrap_err();
    assert!(err.to_string().contains(daemon_bin::DAEMON_NAME), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

/// START-005/AK4: `infvr check` gibt ohne Fenster denselben Bericht aus, den die Oberfläche
/// über die Schnittstelle erhält.
#[tokio::test]
async fn start_005_ak4_befehl_der_anwendung() {
    let root = std::env::temp_dir().join(format!("infvr-shell-{}-check", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = |name: &str| root.join(name).display().to_string();
    let args = [
        "--runtime-dir",
        &dir("run"),
        "--state-dir",
        &dir("state"),
        "--config-dir",
        &dir("config"),
        "--cache-dir",
        &dir("cache"),
        "--data-dir",
        &dir("data"),
    ];
    let run = |extra: &[&str]| {
        std::process::Command::new(built("infvr"))
            .args(args)
            .args(extra)
            .env("INFVR_SECRET_STORE", "memory")
            .env("INFVR_TELEMETRY", "none")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .unwrap()
    };
    let out = run(&["check"]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("Systemprüfung") && text.contains("Desktop-Paket"));
    assert!(text.contains(&dir("config")) && text.contains(&dir("data")));

    // Der dabei gestartete Dienst liefert über die Schnittstelle denselben Text.
    let paths = Paths {
        runtime_dir: root.join("run"),
        state_dir: root.join("state"),
    };
    let mut client = infvr_daemon::client::Client::connect(&paths).await.unwrap();
    let report: infvr_core::syscheck::SystemReport =
        client.call("system.check", Value::Null).await.unwrap();
    assert_eq!(report.text, text);

    assert_eq!(run(&["unbekannt"]).status.code(), Some(2));

    let pid = client.welcome.daemon_pid;
    drop(client);
    let _ = std::process::Command::new("kill")
        .arg(pid.to_string())
        .status();
    let deadline = Instant::now() + Duration::from_secs(15);
    while std::path::Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Nachgebildeter Dienst einer älteren Version (DIST-017): hält Sperre und Kanal wie der
/// echte, weist die Begrüßung wegen der Version ab und kennt sonst nur `info` und `retire`.
struct OldDaemon {
    retired: Arc<AtomicBool>,
    /// Aufrufe außer `hello`, `info` und `retire` – gegen einen fremden Dienst darf die
    /// Oberfläche nicht arbeiten.
    other_calls: Arc<AtomicUsize>,
}

const OLD_VERSION: &str = "0.0.9";
const OLD_PID: u32 = 4242;

impl OldDaemon {
    fn start(paths: &Paths, server: Option<&str>) -> OldDaemon {
        let channel = LocalChannel::open(paths).unwrap().expect("Kanal ist frei");
        let retired = Arc::new(AtomicBool::new(false));
        let other_calls = Arc::new(AtomicUsize::new(0));
        let retire = Arc::new(tokio::sync::Notify::new());
        let info = DaemonInfo {
            protocol: PROTOCOL,
            version: OLD_VERSION.into(),
            daemon_pid: OLD_PID,
            server_running: server.is_some(),
            server_label: server.map(str::to_string),
        };
        let (flag, others, notify) = (retired.clone(), other_calls.clone(), retire.clone());
        tokio::spawn(async move {
            let mut connections = Vec::new();
            loop {
                tokio::select! {
                    accepted = channel.accept() => {
                        let Ok(stream) = accepted else { continue };
                        connections.push(tokio::spawn(old_connection(
                            stream, info.clone(), others.clone(), notify.clone(),
                        )));
                    }
                    () = notify.notified() => break,
                }
            }
            // wie der echte Dienst: Verbindungen enden, Kanal und Sperre werden frei
            for c in connections {
                c.abort();
            }
            drop(channel);
            flag.store(true, Ordering::SeqCst);
        });
        OldDaemon {
            retired,
            other_calls,
        }
    }

    fn retired(&self) -> bool {
        self.retired.load(Ordering::SeqCst)
    }
}

async fn old_connection(
    stream: tokio::net::UnixStream,
    info: DaemonInfo,
    other_calls: Arc<AtomicUsize>,
    retire: Arc<tokio::sync::Notify>,
) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let req: Request = serde_json::from_str(&line).unwrap();
        let result = match req.method.as_str() {
            "info" | "retire" => Ok(serde_json::to_value(&info).unwrap()),
            "hello" => Err(RemoteError::new(
                ErrorKind::VersionMismatch,
                format!("Versionen passen nicht zusammen: Dienst {OLD_VERSION}"),
            )),
            _ => {
                other_calls.fetch_add(1, Ordering::SeqCst);
                Err(RemoteError::new(
                    ErrorKind::NotGreeted,
                    "zuerst hello senden",
                ))
            }
        };
        let mut reply = serde_json::to_string(&ServerMsg::Response { id: req.id, result }).unwrap();
        reply.push('\n');
        if write.write_all(reply.as_bytes()).await.is_err() {
            break;
        }
        if req.method == "retire" {
            retire.notify_one();
        }
    }
}

/// DIST-017/AK1: Läuft der Dienst einer älteren Version ohne Server, meldet die Hülle ihn
/// der Oberfläche; wird das Angebot angenommen, endet der alte Dienst, der neue startet,
/// und die Oberfläche ist mit ihm verbunden.
#[tokio::test]
async fn dist_017_ak1_dienst_aelterer_version_wird_ersetzt() {
    let env = Env::new("ersetzen");
    let old = OldDaemon::start(&env.paths, None);

    // Die Ereignisverbindung meldet den fremden Dienst statt einer bloßen Fehlermeldung.
    let sink = Arc::new(Collect::default());
    let (bridge, events) = (env.bridge.clone(), sink.clone());
    let pump = tokio::spawn(async move { bridge.run_events(&*events).await });
    let deadline = Instant::now() + Duration::from_secs(5);
    while !sink
        .seen
        .lock()
        .unwrap()
        .iter()
        .any(|k| k == "foreign_daemon")
    {
        assert!(
            Instant::now() < deadline,
            "kein Hinweis auf den fremden Dienst"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let foreign = env.bridge.rpc("daemon.foreign", Value::Null).await.unwrap();
    assert_eq!(foreign["version"], OLD_VERSION);
    assert_eq!(foreign["daemon_pid"], OLD_PID);
    assert_eq!(foreign["server_running"], false);

    let welcome = env
        .bridge
        .rpc("daemon.replace", json!({ "stop_server": false }))
        .await
        .unwrap();
    assert!(old.retired(), "der alte Dienst ist beendet");
    assert_eq!(welcome["version"], VERSION);
    assert_ne!(welcome["daemon_pid"], OLD_PID);

    // verbunden: Aufrufe arbeiten, die Ereignisverbindung liefert den Stand des neuen
    env.bridge.rpc("adapters.list", Value::Null).await.unwrap();
    let foreign = env.bridge.rpc("daemon.foreign", Value::Null).await.unwrap();
    assert_eq!(foreign, Value::Null, "kein fremder Dienst mehr");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !sink.seen.lock().unwrap().iter().any(|k| k == "resync") {
        assert!(
            Instant::now() < deadline,
            "Ereignisse des neuen Dienstes fehlen"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    pump.abort();
}

/// DIST-017/AK2: Läuft im alten Dienst ein Server, nennt die Auskunft ihn, und ersetzt wird
/// erst nach Bestätigung, dass der Server dabei endet.
#[tokio::test]
async fn dist_017_ak2_laufender_server_nur_nach_bestaetigung() {
    let env = Env::new("ersetzen-server");
    let old = OldDaemon::start(&env.paths, Some("Qwen lokal"));

    let foreign = env.bridge.rpc("daemon.foreign", Value::Null).await.unwrap();
    assert_eq!(foreign["server_running"], true);
    assert_eq!(foreign["server_label"], "Qwen lokal");

    let err = env
        .bridge
        .rpc("daemon.replace", json!({ "stop_server": false }))
        .await
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::NotAllowed);
    assert!(err.message.contains("Qwen lokal"), "{err}");
    assert!(!old.retired(), "ohne Bestätigung bleibt der alte Dienst");

    env.bridge
        .rpc("daemon.replace", json!({ "stop_server": true }))
        .await
        .unwrap();
    assert!(old.retired());
    assert_eq!(env.daemon_pid().await, env.daemon_pid().await);
}

/// DIST-017/AK3: Ohne Annahme des Angebots bleibt der alte Dienst unberührt. Die Hülle
/// arbeitet nicht gegen ihn (PROC-012/AK6) und startet keinen zweiten daneben.
#[tokio::test]
async fn dist_017_ak3_ohne_annahme_bleibt_der_alte_dienst() {
    let env = Env::new("ersetzen-nicht");
    let old = OldDaemon::start(&env.paths, None);
    for method in ["status", "presets.list", "engines.list", "server.start"] {
        let err = env.bridge.rpc(method, Value::Null).await.unwrap_err();
        assert_eq!(err.kind, ErrorKind::VersionMismatch, "{method}: {err}");
    }
    assert_eq!(env.bridge.close_request().await, CloseRequest::Exit);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!old.retired());
    assert_eq!(
        old.other_calls.load(Ordering::SeqCst),
        0,
        "kein Aufruf der Anwendungslogik hat den alten Dienst erreicht"
    );
    // weiterhin derselbe Dienst am Kanal, kein zweiter
    let foreign = env.bridge.rpc("daemon.foreign", Value::Null).await.unwrap();
    assert_eq!(foreign["daemon_pid"], OLD_PID);
    // Ersetzen ist nur gegen einen fremden Dienst erlaubt – hier wäre es das noch.
    assert!(!LocalChannel::is_free(&env.paths));
}
