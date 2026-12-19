//! Hintergrunddienst gegen die simulierte Engine (PROC-012, PROC-008, PROC-001 bis PROC-005).
//! Nur unter Linux; ausgeführt in der Container-Umgebung Stufe 1 (DEV-005/AK1).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, HashSet};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_adapters::process::group_members;
use infvr_core::cmdline::{CommandSpec, Segment, SegmentKind};
use infvr_core::state::{ServerState, StateKind};
use infvr_daemon::client::{Client, ClientError, daemon_info, retire_daemon};
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{ErrorKind, Event, LaunchRequest, PROTOCOL, VERSION};

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");
const CTL: &str = env!("CARGO_BIN_EXE_infvr-ctl");

fn mock_engine() -> PathBuf {
    Path::new(DAEMON)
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

/// Eigenes Laufzeit- und Zustandsverzeichnis je Test; beendet den Dienst am Ende.
struct TestEnv {
    paths: Paths,
    root: PathBuf,
    daemon_pid: Option<u32>,
}

impl TestEnv {
    fn new(name: &str) -> TestEnv {
        let root = std::env::temp_dir().join(format!("infvr-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        TestEnv {
            paths: Paths {
                runtime_dir: root.join("run"),
                state_dir: root.join("state"),
            },
            root,
            daemon_pid: None,
        }
    }

    async fn client_with_idle(&mut self, idle_ms: u64) -> Client {
        let args = vec!["--idle-timeout-ms".to_string(), idle_ms.to_string()];
        let c = Client::connect_or_spawn_with(&self.paths, Path::new(DAEMON), &args)
            .await
            .unwrap();
        self.daemon_pid = Some(c.welcome.daemon_pid);
        c
    }

    async fn client(&mut self) -> Client {
        self.client_with_idle(500).await
    }

    fn ctl(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(CTL);
        cmd.env("INFVR_DAEMON", DAEMON)
            .arg("--runtime-dir")
            .arg(&self.paths.runtime_dir)
            .arg("--state-dir")
            .arg(&self.paths.state_dir)
            .args(args);
        cmd
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        if let Some(pid) = self.daemon_pid {
            if alive(pid) {
                // SIGTERM: Der Dienst beendet einen laufenden Server und sich selbst.
                let _ = Command::new("kill").arg(pid.to_string()).status();
                wait_until(Duration::from_secs(15), || !alive(pid));
            }
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|s| {
            s.rsplit_once(')')
                .and_then(|(_, r)| r.trim_start().chars().next())
        })
        .is_some_and(|state| state != 'Z' && state != 'X')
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

fn launch(args: &[&str], port: u16, grace_ms: u64) -> LaunchRequest {
    let program = mock_engine().display().to_string();
    let port_s = port.to_string();
    let mut argv: Vec<String> = vec!["serve".into(), "mock-model".into(), "--port".into(), port_s];
    argv.extend(args.iter().map(|a| (*a).to_string()));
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
        stop_grace_ms: grace_ms,
        label: "Test".into(),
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

async fn wait_state(client: &mut Client, kind: StateKind, limit: Duration) -> ServerState {
    let deadline = Instant::now() + limit;
    loop {
        let state = client.status().await.unwrap().state;
        if state.kind() == kind {
            return state;
        }
        assert!(
            Instant::now() < deadline,
            "Zustand {kind:?} nicht erreicht, zuletzt {state:?}"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// PROC-012/AK1: Der Dienst startet selbsttätig, wenn die Oberfläche ihn braucht.
#[tokio::test]
async fn proc_012_ak1_dienst_startet_selbsttaetig() {
    let mut env = TestEnv::new("ak1");
    assert!(!env.paths.socket().exists());
    let client = env.client().await;
    assert_ne!(client.welcome.daemon_pid, std::process::id());
    assert!(alive(client.welcome.daemon_pid));
    assert_eq!(client.welcome.version, VERSION);
}

fn listening_tcp_inodes() -> HashSet<u64> {
    let mut out = HashSet::new();
    for file in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.get(3) == Some(&"0A") {
                if let Some(inode) = f.get(9).and_then(|i| i.parse().ok()) {
                    out.insert(inode);
                }
            }
        }
    }
    out
}

fn socket_inodes(pid: u32) -> Vec<u64> {
    std::fs::read_dir(format!("/proc/{pid}/fd"))
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read_link(e.path()).ok())
        .filter_map(|l| {
            let s = l.to_string_lossy().into_owned();
            s.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()
        })
        .collect()
}

/// PROC-012/AK4: lokaler Kanal nur für den Benutzer, kein Netzwerkport.
#[tokio::test]
async fn proc_012_ak4_kanal_nur_fuer_benutzer() {
    let mut env = TestEnv::new("ak4");
    let client = env.client().await;
    let sock_mode = std::fs::metadata(env.paths.socket())
        .unwrap()
        .permissions()
        .mode();
    let dir_mode = std::fs::metadata(&env.paths.runtime_dir)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(sock_mode & 0o777, 0o600, "Socket {sock_mode:o}");
    assert_eq!(dir_mode & 0o777, 0o700, "Verzeichnis {dir_mode:o}");

    let sockets = socket_inodes(client.welcome.daemon_pid);
    assert!(!sockets.is_empty());
    let listening = listening_tcp_inodes();
    assert!(
        sockets.iter().all(|s| !listening.contains(s)),
        "Dienst lauscht auf einem TCP-Port"
    );
}

/// PROC-012/AK5: höchstens ein Dienst je Benutzer; ein zweiter Startversuch verbindet sich
/// mit dem bestehenden.
#[tokio::test]
async fn proc_012_ak5_hoechstens_ein_dienst() {
    let mut env = TestEnv::new("ak5");
    let args = vec!["--idle-timeout-ms".to_string(), "500".to_string()];
    let (a, b) = tokio::join!(
        Client::connect_or_spawn_with(&env.paths, Path::new(DAEMON), &args),
        Client::connect_or_spawn_with(&env.paths, Path::new(DAEMON), &args),
    );
    let (a, b) = (a.unwrap(), b.unwrap());
    env.daemon_pid = Some(a.welcome.daemon_pid);
    assert_eq!(a.welcome.daemon_pid, b.welcome.daemon_pid);

    let out = Command::new(DAEMON)
        .args(["serve", "--runtime-dir"])
        .arg(&env.paths.runtime_dir)
        .arg("--state-dir")
        .arg(&env.paths.state_dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("läuft bereits"));
    assert!(
        alive(a.welcome.daemon_pid),
        "der bestehende Dienst läuft weiter"
    );
}

/// PROC-012/AK6: unterschiedliche Versionen werden erkannt und gemeldet.
#[tokio::test]
async fn proc_012_ak6_versionen_werden_geprueft() {
    let mut env = TestEnv::new("ak6");
    let _client = env.client().await;
    match Client::connect_with_version(&env.paths, PROTOCOL, "9.9.9").await {
        Err(ClientError::Remote(e)) => {
            assert_eq!(e.kind, ErrorKind::VersionMismatch);
            assert!(
                e.message.contains("9.9.9") && e.message.contains(VERSION),
                "{e}"
            );
        }
        Err(e) => panic!("falscher Fehler: {e}"),
        Ok(_) => panic!("abweichende Version muss abgewiesen werden"),
    }
    let err = Client::connect_with_version(&env.paths, PROTOCOL + 1, VERSION)
        .await
        .err()
        .expect("abweichendes Protokoll muss abgewiesen werden");
    assert!(matches!(err, ClientError::Remote(ref e) if e.kind == ErrorKind::VersionMismatch));
}

/// PROC-012/AK3: Ohne Server und ohne Oberfläche beendet sich der Dienst; mit laufendem
/// Server bleibt er.
#[tokio::test]
async fn proc_012_ak3_beendet_sich_ohne_server_und_oberflaeche() {
    let mut env = TestEnv::new("ak3");
    let mut client = env.client_with_idle(300).await;
    let pid = client.welcome.daemon_pid;
    let port = free_port();
    client.start(&launch(&[], port, 5_000)).await.unwrap();
    wait_state(&mut client, StateKind::Ready, Duration::from_secs(10)).await;
    drop(client);

    std::thread::sleep(Duration::from_millis(1_000));
    assert!(alive(pid), "mit laufendem Server bleibt der Dienst");

    let mut client = env.client_with_idle(300).await;
    assert_eq!(client.welcome.daemon_pid, pid);
    client.stop().await.unwrap();
    drop(client);
    assert!(
        wait_until(Duration::from_secs(5), || !alive(pid)),
        "Dienst endet von selbst"
    );
    assert!(!env.paths.socket().exists(), "Socket ist aufgeräumt");
}

/// PROC-012/AK2, PROC-008/AK2, AK4; PROC-011/AK1 (gleiche PID und Startzeit); TERM-001/AK4
/// (Ausgabe wird ohne Oberfläche weiter gepuffert): Endet die Oberfläche (zwangsweise), läuft der Server
/// unter dem Dienst weiter; Zustand und Ausgabe bleiben erhalten.
#[tokio::test]
async fn proc_012_ak2_proc_008_ak2_oberflaeche_endet_server_laeuft() {
    let mut env = TestEnv::new("ui-kill");
    let port = free_port();
    let mut setup = env.client().await;
    setup
        .start(&launch(&["--simulate-children", "2"], port, 5_000))
        .await
        .unwrap();
    let ready = wait_state(&mut setup, StateKind::Ready, Duration::from_secs(10)).await;
    drop(setup);

    // Oberfläche als eigener Prozess, der zwangsweise beendet wird.
    let mut ui = env.ctl(&["hold"]).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    ui.kill().unwrap();
    ui.wait().unwrap();

    let pid = ready.pid().unwrap();
    assert_eq!(
        group_members(pid).len(),
        3,
        "Engine und Kindprozesse laufen weiter"
    );
    let mut again = env.client().await;
    let snap = again.status().await.unwrap();
    assert_eq!(
        snap.state, ready,
        "dieselbe Instanz: PID und Startzeit unverändert"
    );
    assert!(
        snap.lines.iter().any(|l| l.contains("Listening")),
        "Verlauf bleibt erhalten"
    );
    assert!(
        snap.run
            .unwrap()
            .command_line
            .contains("--simulate-children")
    );
}

/// PROC-008/AK1, AK4: Stürzt der Dienst ab (SIGKILL), sind kurz darauf alle Prozesse der
/// Engine beendet.
#[tokio::test]
async fn proc_008_ak1_dienst_absturz_beendet_engine() {
    let mut env = TestEnv::new("daemon-kill");
    let port = free_port();
    let mut client = env.client().await;
    client
        .start(&launch(&["--simulate-children", "3"], port, 2_000))
        .await
        .unwrap();
    let ready = wait_state(&mut client, StateKind::Ready, Duration::from_secs(10)).await;
    let pid = ready.pid().unwrap();
    assert_eq!(group_members(pid).len(), 4);

    let daemon = client.welcome.daemon_pid;
    drop(client);
    Command::new("kill")
        .args(["-9", &daemon.to_string()])
        .status()
        .unwrap();
    assert!(
        wait_until(Duration::from_secs(5), || group_members(pid).is_empty()),
        "verwaiste Engine-Prozesse: {:?}",
        group_members(pid)
    );
    assert!(
        TcpListener::bind(("127.0.0.1", port)).is_ok(),
        "Port ist frei"
    );
}

/// PROC-008/AK3: Solange der Dienst läuft, beendet der Schutz keine Engine, auch wenn
/// Threads und Aufgaben des Dienstes enden (hier: viele Verbindungen kommen und gehen).
#[tokio::test]
async fn proc_008_ak3_enden_von_threads_beendet_keine_engine() {
    let mut env = TestEnv::new("threads");
    let port = free_port();
    let mut client = env.client().await;
    client
        .start(&launch(&["--simulate-children", "1"], port, 2_000))
        .await
        .unwrap();
    let pid = wait_state(&mut client, StateKind::Ready, Duration::from_secs(10))
        .await
        .pid()
        .unwrap();
    for _ in 0..20 {
        let mut c = env.client().await;
        let _ = c.attach().await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(group_members(pid).len(), 2);
    assert_eq!(
        client.status().await.unwrap().state.kind(),
        StateKind::Ready
    );
    client.stop().await.unwrap();
}

/// TERM-001/AK3: Nach dem Ende bleibt die Ausgabe einsehbar.
/// PROC-005/AK1, AK2: Unerwartetes Ende ergibt „abgestürzt" mit Exit-Code und letzter
/// Fehlermeldung; Ausgabe bleibt einsehbar, der Dienst bedienbar.
#[tokio::test]
async fn proc_005_ak1_ak2_absturz_mit_ursache() {
    let mut env = TestEnv::new("crash");
    let port = free_port();
    let mut client = env.client().await;
    client
        .start(&launch(
            &["--simulate-crash", "7", "--crash-after-ms", "300"],
            port,
            2_000,
        ))
        .await
        .unwrap();
    let state = wait_state(&mut client, StateKind::Crashed, Duration::from_secs(10)).await;
    match state {
        ServerState::Crashed {
            exit_code,
            signal,
            last_error,
        } => {
            assert_eq!(exit_code, Some(7));
            assert_eq!(signal, None);
            assert!(last_error.contains("simulierter Absturz"), "{last_error}");
        }
        other => panic!("{other:?}"),
    }
    let snap = client.status().await.unwrap();
    assert!(snap.lines.iter().any(|l| l.contains("Traceback")));
    client.acknowledge().await.unwrap();
    assert_eq!(client.status().await.unwrap().state, ServerState::Idle);
}

/// PROC-003/AK2: „bereit" erst nach HTTP 200 des Bereitschafts-Endpunkts.
#[tokio::test]
async fn proc_003_ak2_bereit_erst_nach_http_200() {
    let mut env = TestEnv::new("ready");
    let port = free_port();
    let mut client = env.client().await;
    let start = Instant::now();
    client
        .start(&launch(&["--simulate-startup-ms", "1200"], port, 2_000))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        client.status().await.unwrap().state.kind(),
        StateKind::Starting
    );
    let ready = wait_state(&mut client, StateKind::Ready, Duration::from_secs(10)).await;
    assert!(start.elapsed() >= Duration::from_millis(1_200));
    assert!(
        matches!(ready, ServerState::Ready { ref endpoint_url, .. } if endpoint_url.ends_with(&port.to_string()))
    );
    client.stop().await.unwrap();
}

/// PROC-001/AK3, PROC-003/AK5: Ein zweiter Start wird abgewiesen; es entsteht kein
/// zweiter Prozess.
#[tokio::test]
async fn proc_001_ak3_proc_003_ak5_kein_zweiter_server() {
    let mut env = TestEnv::new("second");
    let port = free_port();
    let mut client = env.client().await;
    client
        .start(&launch(&["--simulate-startup-ms", "3000"], port, 2_000))
        .await
        .unwrap();
    let first = client.status().await.unwrap().state;
    assert_eq!(first.kind(), StateKind::Starting);
    let err = client
        .start(&launch(&[], free_port(), 2_000))
        .await
        .unwrap_err();
    assert!(
        matches!(err, ClientError::Remote(ref e) if e.kind == ErrorKind::NotAllowed),
        "{err}"
    );
    assert_eq!(client.status().await.unwrap().state.pid(), first.pid());
    let mocks = std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("cmdline")).ok())
        .filter(|c| c.contains("mock-engine") && c.contains(&port.to_string()))
        .count();
    assert_eq!(mocks, 1);
    client.stop().await.unwrap();
}

/// PROC-002/AK2: Eskalation ist im Zustand sichtbar.
#[tokio::test]
async fn proc_002_ak2_eskalation_im_zustand() {
    let mut env = TestEnv::new("escalate");
    let port = free_port();
    let mut client = env.client().await;
    client.attach().await.unwrap();
    client
        .start(&launch(
            &["--ignore-sigterm", "--simulate-children", "1"],
            port,
            300,
        ))
        .await
        .unwrap();
    wait_state(&mut client, StateKind::Ready, Duration::from_secs(10)).await;
    let result = client.stop().await.unwrap();
    assert!(result.escalated);

    let mut saw_escalated = false;
    while let Some(event) = client.next_event(Duration::from_millis(300)).await {
        if let Event::State {
            state: ServerState::Stopping {
                escalated: true, ..
            },
        } = event
        {
            saw_escalated = true;
        }
    }
    assert!(saw_escalated, "Zustand zeigt die Eskalation");
    assert_eq!(client.status().await.unwrap().state, ServerState::Idle);
}

/// PROC-001/AK4: Startfehler nennt die Ursache des Betriebssystems.
#[tokio::test]
async fn proc_001_ak4_startfehler_mit_ursache() {
    let mut env = TestEnv::new("spawn-fail");
    let mut client = env.client().await;
    let mut req = launch(&[], free_port(), 1_000);
    req.command.program = "/gibt/es/nicht".into();
    let err = client.start(&req).await.unwrap_err();
    assert!(
        err.to_string().contains("No such file or directory"),
        "{err}"
    );
    let state = client.status().await.unwrap().state;
    assert!(
        matches!(state, ServerState::Crashed { ref last_error, .. } if last_error.contains("No such file")),
        "{state:?}"
    );
}

/// PROC-012/AK7: Beendet sich der Dienst nach einem Absturz ohne Oberfläche, sieht die
/// nächste Oberfläche den Absturz mit Ursache und letzter Ausgabe (PROC-011/AK5).
#[tokio::test]
async fn proc_012_ak7_absturz_ueberdauert_den_dienst() {
    let mut env = TestEnv::new("crash-report");
    let mut client = env.client_with_idle(300).await;
    let first = client.welcome.daemon_pid;
    client
        .start(&launch(
            &["--simulate-crash", "4", "--crash-after-ms", "200"],
            free_port(),
            1_000,
        ))
        .await
        .unwrap();
    wait_state(&mut client, StateKind::Crashed, Duration::from_secs(10)).await;
    drop(client);
    assert!(
        wait_until(Duration::from_secs(5), || !alive(first)),
        "Dienst endet"
    );

    let mut client = env.client_with_idle(300).await;
    assert_ne!(client.welcome.daemon_pid, first, "neuer Dienst");
    let snap = client.status().await.unwrap();
    assert!(
        matches!(snap.state, ServerState::Crashed { exit_code: Some(4), ref last_error, .. } if last_error.contains("simulierter Absturz")),
        "{:?}",
        snap.state
    );
    assert!(snap.lines.iter().any(|l| l.contains("Traceback")));
    client.acknowledge().await.unwrap();
    assert!(!env.paths.crash_report().exists());
}

/// DIST-017/AK1: Ein Dienst gibt ohne Begrüßung Auskunft und lässt sich ablösen – so kann
/// ihn auch die Oberfläche einer anderen Version ersetzen. Danach ist er beendet, und der
/// nächste Aufruf startet einen neuen Dienst.
#[tokio::test]
async fn dist_017_ak1_auskunft_und_abloesung_ohne_begruessung() {
    let mut env = TestEnv::new("abloesung");
    let c = env.client().await;
    let old = c.welcome.daemon_pid;

    let info = daemon_info(&env.paths).await.unwrap();
    assert_eq!(info.daemon_pid, old);
    assert_eq!(info.version, VERSION);
    assert_eq!(info.protocol, PROTOCOL);
    assert!(!info.server_running);
    assert_eq!(info.server_label, None);

    let retired = retire_daemon(&env.paths, Duration::from_secs(15))
        .await
        .unwrap();
    assert_eq!(retired.daemon_pid, old);
    // Kanal und Sperre sind schon frei; der Prozess endet unmittelbar danach.
    assert!(
        wait_until(Duration::from_secs(5), || !alive(old)),
        "der alte Dienst ist beendet"
    );
    drop(c);

    let fresh = env.client().await;
    assert_ne!(fresh.welcome.daemon_pid, old, "ein neuer Dienst läuft");
}

/// DIST-017/AK2: Die Auskunft nennt einen laufenden Server, damit die Oberfläche vor dem
/// Ersetzen darauf hinweisen kann; mit der Ablösung endet auch der Server.
#[tokio::test]
async fn dist_017_ak2_auskunft_nennt_laufenden_server() {
    let mut env = TestEnv::new("abloesung-server");
    let mut c = env.client().await;
    let old = c.welcome.daemon_pid;
    c.start(&launch(&[], free_port(), 2000)).await.unwrap();
    let ServerState::Ready { pid: engine, .. } =
        wait_state(&mut c, StateKind::Ready, Duration::from_secs(10)).await
    else {
        panic!("Server nicht bereit");
    };

    let info = daemon_info(&env.paths).await.unwrap();
    assert!(info.server_running);
    assert_eq!(info.server_label.as_deref(), Some("Test"));

    retire_daemon(&env.paths, Duration::from_secs(20))
        .await
        .unwrap();
    assert!(
        !alive(engine),
        "der Server ist beendet, bevor der Kanal frei wird"
    );
    assert!(
        wait_until(Duration::from_secs(5), || !alive(old)),
        "der alte Dienst ist beendet"
    );
}

/// DIST-017/AK3: Ohne Ablösung bleibt ein Dienst anderer Version unberührt – die bloße
/// Auskunft ändert nichts, und der Dienst weist die Oberfläche weiter ab (PROC-012/AK6).
#[tokio::test]
async fn dist_017_ak3_auskunft_laesst_den_dienst_unberuehrt() {
    let mut env = TestEnv::new("abloesung-nicht");
    let c = env.client().await;
    let old = c.welcome.daemon_pid;
    for _ in 0..3 {
        assert_eq!(daemon_info(&env.paths).await.unwrap().daemon_pid, old);
    }
    assert!(matches!(
        Client::connect_with_version(&env.paths, PROTOCOL, "9.9.9").await,
        Err(ClientError::Remote(ref e)) if e.kind == ErrorKind::VersionMismatch
    ));
    assert!(alive(old));
}

/// Werkzeug der Paketprüfung (DIST-009/AK2, DIST-010/AK3): `infvr-ctl call` ruft eine
/// beliebige Methode der Anwendungslogik auf, Parameter als Argument oder von der Eingabe;
/// ein Fehler des Dienstes ergibt einen Exit-Code ungleich 0.
#[tokio::test]
async fn dist_009_ak2_werkzeug_ruft_methoden_auf() {
    let mut env = TestEnv::new("ctl-call");
    let _c = env.client().await;
    let json = |out: std::process::Output| -> serde_json::Value {
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let adapters = json(env.ctl(&["call", "adapters.list"]).output().unwrap());
    assert!(adapters.as_array().is_some_and(|a| !a.is_empty()));

    // Parameter als Argument
    let set = r#"{"key": "session_logs", "value": true}"#;
    json(env.ctl(&["call", "settings.set", set]).output().unwrap());
    let got = json(env.ctl(&["call", "settings.get"]).output().unwrap());
    assert_eq!(got["settings"]["session_logs"], true);

    // Parameter von der Eingabe
    let mut child = env
        .ctl(&["call", "settings.set", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().unwrap();
        stdin
            .write_all(br#"{"key": "session_logs", "value": false}"#)
            .unwrap();
    }
    json(child.wait_with_output().unwrap());
    let got = json(env.ctl(&["call", "settings.get"]).output().unwrap());
    assert_eq!(got["settings"]["session_logs"], false);

    let bad = env.ctl(&["call", "gibt.es.nicht"]).output().unwrap();
    assert!(!bad.status.success());
    let bad = env
        .ctl(&["call", "settings.set", "kein json"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("kein JSON"));
}

/// DL-003/AK3 und Spec v1.10 §8.4: `infvr-ctl` bedient Empfehlungsliste, Aufträge und
/// Vorlagen; `laden` ohne `--ja` nennt nur Quelle, Größe und Ziel und lädt nichts.
#[tokio::test]
async fn dl_003_ak3_werkzeug_empfehlungen_laden_vorlagen() {
    let mut env = TestEnv::new("ctl-laden");
    let _c = env.client().await;
    let json = |out: std::process::Output| -> serde_json::Value {
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let list = json(env.ctl(&["empfehlungen"]).output().unwrap());
    assert_eq!(list["origin"], "shipped");
    let entry = list["entries"][0]["entry"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let ask = json(env.ctl(&["laden", &entry]).output().unwrap());
    assert!(
        ask["confirm"]["source"]
            .as_str()
            .is_some_and(|s| s.starts_with("https://"))
    );
    let jobs = json(env.ctl(&["laden", "--stand"]).output().unwrap());
    assert_eq!(jobs, serde_json::json!([]));
    let templates = json(env.ctl(&["vorlagen"]).output().unwrap());
    assert!(!templates["templates"].as_array().unwrap().is_empty());
    let unknown = env
        .ctl(&["laden", "gibt-es-nicht", "--ja"])
        .output()
        .unwrap();
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("nicht in der Empfehlungsliste"));
    let usage = env.ctl(&["vorlage", "x"]).output().unwrap();
    assert!(!usage.status.success());
}

/// DL-003/AK4: Ein Auftrag gehört dem Dienst und läuft ohne verbundene Oberfläche weiter; eine
/// wieder verbundene zeigt ihn. DL-006/AK4: Endet der Dienst, endet der Auftrag mit ihm; kein
/// Werkzeug bleibt verwaist, und der Eintrag ist danach „unvollständig“.
#[tokio::test]
async fn dl_003_ak4_dl_006_ak4_auftrag_gehoert_dem_dienst() {
    let mut env = TestEnv::new("dl-dienst");
    let data = env.root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let tool = env.root.join("hf");
    let mock = mock_engine().with_file_name("mock-download");
    std::fs::write(
        &tool,
        format!(
            "#!/bin/sh\necho $$ > '{}/pid'\nexport MOCK_DL_MODE=hang MOCK_DL_BYTES=300000 MOCK_DL_STEP_MS=20\nexec '{}' \"$@\"\n",
            env.root.display(),
            mock.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        data.join("empfehlungen.toml"),
        format!(
            r#"version = 1

[actions.hf_download]
tool = "{}"
run = ["download", "{{repo}}", "{{file}}", "--local-dir", "{{target}}"]

[[entries]]
id = "modell"
group = "B"
title = "Modell"
action = "hf_download"
repo = "pub/repo"
file = "m.rad"
source_url = "https://example.org/m"
engine = "radiance"
why = "Test"
disk_bytes = 300000
"#,
            tool.display()
        ),
    )
    .unwrap();
    let args: Vec<String> = [
        ("--data-dir", "data"),
        ("--config-dir", "config"),
        ("--cache-dir", "cache"),
    ]
    .iter()
    .flat_map(|(flag, dir)| {
        [
            (*flag).to_string(),
            env.root.join(dir).display().to_string(),
        ]
    })
    .chain(["--idle-timeout-ms".to_string(), "200".to_string()])
    .collect();
    let spawn = |paths: Paths, args: Vec<String>| async move {
        Client::connect_or_spawn_with(&paths, Path::new(DAEMON), &args)
            .await
            .unwrap()
    };
    let mut c = spawn(env.paths.clone(), args.clone()).await;
    let daemon = c.welcome.daemon_pid;
    env.daemon_pid = Some(daemon);
    let _: serde_json::Value = c
        .call(
            "settings.set",
            serde_json::json!({ "key": "download_reserve_gb", "value": 0 }),
        )
        .await
        .unwrap();
    let job: serde_json::Value = c
        .call(
            "downloads.start",
            serde_json::json!({ "entry": "modell", "confirm": true }),
        )
        .await
        .unwrap();
    let part = data.join("modelle/pub/repo/.cache/huggingface/download/m.rad.incomplete");
    let pidfile = env.root.join("pid");
    assert!(
        wait_until(Duration::from_secs(10), || {
            pidfile.exists() && std::fs::metadata(&part).is_ok_and(|m| m.len() > 0)
        }),
        "Werkzeug schreibt nicht"
    );
    let tool_pid: u32 = std::fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    // ohne Oberfläche läuft der Auftrag weiter, länger als die Leerlaufzeit
    drop(c);
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert!(alive(daemon), "Dienst endete trotz laufendem Auftrag");
    assert!(alive(tool_pid), "Werkzeug endete ohne Oberfläche");
    let mut c = spawn(env.paths.clone(), args.clone()).await;
    assert_eq!(c.welcome.daemon_pid, daemon);
    let jobs: serde_json::Value = c
        .call("downloads.list", serde_json::Value::Null)
        .await
        .unwrap();
    assert_eq!(jobs[0]["id"], job["id"]);
    assert_eq!(jobs[0]["state"], "running");
    drop(c);

    // der Dienst endet hart: das Werkzeug endet mit ihm
    let _ = Command::new("kill")
        .args(["-9", &daemon.to_string()])
        .status();
    assert!(wait_until(Duration::from_secs(10), || !alive(daemon)));
    assert!(
        wait_until(Duration::from_secs(10), || !alive(tool_pid)),
        "Werkzeug verwaist"
    );
    let mut c = spawn(env.paths.clone(), args).await;
    env.daemon_pid = Some(c.welcome.daemon_pid);
    let list: serde_json::Value = c
        .call("recommendations.list", serde_json::Value::Null)
        .await
        .unwrap();
    assert_eq!(list["entries"][0]["state"]["kind"], "partial", "{list}");
}

/// DIST-022/AK2: `system.info` nennt Version und optionale Bau-Revision.
#[tokio::test]
async fn dist_022_ak2_version_und_bau_revision() {
    let mut env = TestEnv::new("version-info");
    let mut c = env.client().await;
    let info: infvr_daemon::protocol::SystemInfo = c
        .call("system.info", serde_json::Value::Null)
        .await
        .unwrap();
    assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(
        info.build.as_deref(),
        infvr_daemon::protocol::BUILD,
        "Bau-Revision aus build.rs"
    );
}
