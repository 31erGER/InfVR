//! Prozesstreiber gegen die simulierte Engine (PROC-001, PROC-002, PROC-005, TERM-002/AK1).
//! Nur unter Linux; ausgeführt in der Container-Umgebung Stufe 1 (DEV-005/AK1).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use infvr_adapters::health::probe;
use infvr_adapters::process::{ExitInfo, PtyProcess, group_members, spawn_in_pty, terminate_group};
use infvr_core::cmdline::{CommandSpec, Segment, SegmentKind};

fn mock_engine() -> PathBuf {
    if let Ok(p) = std::env::var("MOCK_ENGINE") {
        return p.into();
    }
    let exe = std::env::current_exe().unwrap();
    exe.ancestors()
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

fn spec(args: &[&str], env: &[(&str, &str)]) -> CommandSpec {
    let program = mock_engine().display().to_string();
    let mut segments = vec![Segment {
        kind: SegmentKind::Program,
        text: program.clone(),
    }];
    segments.extend(args.iter().map(|a| Segment {
        kind: SegmentKind::Raw,
        text: (*a).to_string(),
    }));
    CommandSpec {
        env: env
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect::<BTreeMap<_, _>>(),
        program,
        args: args.iter().map(|a| (*a).to_string()).collect(),
        segments,
    }
}

/// Sammelt die Ausgabe, bis `needle` erscheint oder die Zeit abläuft.
async fn read_until(proc: &mut PtyProcess, needle: &str, limit: Duration) -> String {
    let mut text = String::new();
    let deadline = Instant::now() + limit;
    while !text.contains(needle) {
        let left = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(left, proc.output.recv()).await {
            Ok(Some(chunk)) => text.push_str(&String::from_utf8_lossy(&chunk)),
            _ => break,
        }
    }
    text
}

async fn wait_members(pgid: u32, n: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while group_members(pgid).len() < n {
        assert!(
            Instant::now() < deadline,
            "Gruppe {pgid} erreicht nicht {n} Prozesse"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// PROC-001/AK1, AK2: Argumente und Umgebung kommen einzeln und unverändert an, ohne Shell.
#[tokio::test]
async fn proc_001_ak1_ak2_argumente_und_umgebung_exakt() {
    let dir = std::env::temp_dir().join(format!("infvr-dump-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dump = dir.join("invocation.json");
    let port = free_port().to_string();
    let tricky = "a b $HOME \"q\" 'x' ; | `id` ä€";
    let dump_s = dump.display().to_string();
    let args = [
        "serve",
        "my model",
        "--port",
        &port,
        "--weird",
        tricky,
        "--dump-invocation",
        &dump_s,
    ];
    let cmd = spec(
        &args,
        &[("INFVR_TEST", "x y $z"), ("HIP_VISIBLE_DEVICES", "0")],
    );
    let mut proc = spawn_in_pty(&cmd).unwrap();
    read_until(&mut proc, "Listening", Duration::from_secs(5)).await;

    let dumped: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&dump).unwrap()).unwrap();
    let argv: Vec<String> = serde_json::from_value(dumped["argv"].clone()).unwrap();
    assert_eq!(&argv[1..], &cmd.args[..]);
    assert_eq!(dumped["env"]["INFVR_TEST"], "x y $z");
    assert_eq!(dumped["env"]["HIP_VISIBLE_DEVICES"], "0");

    terminate_group(proc.pid, Duration::from_secs(5), || {})
        .await
        .unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

/// PROC-001/AK4: Kann das Programm nicht gestartet werden, wird die Ursache genannt.
#[tokio::test]
async fn proc_001_ak4_ursache_des_betriebssystems() {
    let mut cmd = spec(&[], &[]);
    cmd.program = "/gibt/es/nicht/engine".into();
    let err = spawn_in_pty(&cmd).unwrap_err().to_string();
    assert!(err.contains("/gibt/es/nicht/engine"), "{err}");
    assert!(err.contains("No such file or directory"), "{err}");
}

/// TERM-002/AK1: Die Engine erkennt ihre Ausgabe als Terminal.
#[tokio::test]
async fn term_002_ak1_engine_sieht_terminal() {
    let port = free_port().to_string();
    let mut proc = spawn_in_pty(&spec(&["serve", "m", "--port", &port], &[])).unwrap();
    let out = read_until(&mut proc, "tty=", Duration::from_secs(5)).await;
    assert!(out.contains("tty=yes"), "{out}");
    assert!(
        out.contains("\u{1b}[32m"),
        "Farbcodes kommen unverändert an"
    );
    terminate_group(proc.pid, Duration::from_secs(5), || {})
        .await
        .unwrap();
}

/// PROC-002/AK1, AK3, AK4: SIGTERM an die ganze Gruppe beendet Engine und echte
/// Kindprozesse; danach ist der Port frei.
#[tokio::test]
async fn proc_002_ak1_ak3_ak4_gruppe_wird_beendet() {
    let port = free_port();
    let port_s = port.to_string();
    let mut proc = spawn_in_pty(&spec(
        &["serve", "m", "--port", &port_s, "--simulate-children", "3"],
        &[],
    ))
    .unwrap();
    read_until(&mut proc, "Listening", Duration::from_secs(5)).await;
    wait_members(proc.pid, 4).await;

    let mut escalated_called = false;
    let outcome = terminate_group(proc.pid, Duration::from_secs(10), || {
        escalated_called = true
    })
    .await
    .unwrap();
    assert!(!outcome.escalated && !escalated_called);
    assert!(!outcome.survivors);
    assert!(
        group_members(proc.pid).is_empty(),
        "kein Prozess der Gruppe mehr"
    );
    TcpListener::bind(("127.0.0.1", port)).expect("Port ist frei");
    let exit: ExitInfo = proc.exit.await.unwrap();
    assert_eq!(exit.code, Some(0));
}

/// PROC-002/AK2: Ignoriert die Gruppe SIGTERM, folgt nach der Frist SIGKILL; die
/// Eskalation wird gemeldet.
#[tokio::test]
async fn proc_002_ak2_eskalation_nach_frist() {
    let port = free_port().to_string();
    let mut proc = spawn_in_pty(&spec(
        &[
            "serve",
            "m",
            "--port",
            &port,
            "--simulate-children",
            "2",
            "--ignore-sigterm",
        ],
        &[],
    ))
    .unwrap();
    read_until(&mut proc, "Listening", Duration::from_secs(5)).await;
    wait_members(proc.pid, 3).await;

    let start = Instant::now();
    let mut escalated_called = false;
    let outcome = terminate_group(proc.pid, Duration::from_millis(400), || {
        escalated_called = true
    })
    .await
    .unwrap();
    assert!(outcome.escalated && escalated_called);
    assert!(
        start.elapsed() >= Duration::from_millis(400),
        "Frist wird eingehalten"
    );
    assert!(group_members(proc.pid).is_empty());
    assert_eq!(proc.exit.await.unwrap().signal, Some(9));
}

/// PROC-005/AK1 (Treiber): Exit-Code und Ausgabe eines Absturzes kommen an.
#[tokio::test]
async fn proc_005_ak1_absturz_mit_exit_code() {
    let port = free_port().to_string();
    let mut proc = spawn_in_pty(&spec(
        &[
            "serve",
            "m",
            "--port",
            &port,
            "--simulate-crash",
            "3",
            "--crash-after-ms",
            "100",
        ],
        &[],
    ))
    .unwrap();
    let out = read_until(&mut proc, "RuntimeError", Duration::from_secs(5)).await;
    assert!(out.contains("simulierter Absturz"), "{out}");
    let exit = proc.exit.await.unwrap();
    assert_eq!(
        exit,
        ExitInfo {
            code: Some(3),
            signal: None
        }
    );
}

/// PROC-005/AK1, ENG-014/AK7 (Treiber): Schließt ein Programm seine Standardkanäle, bevor
/// es endet (GNU `cp` tut das beim Beenden), kommt trotzdem sein Exit-Code an. Das
/// Terminal bleibt offen, bis der Prozess geendet hat – sonst legt der Kernel auf und
/// beendet ihn mit SIGHUP, und ein gelungener Schritt eines Bezugs gälte als gescheitert.
#[tokio::test]
async fn proc_005_ak1_exit_code_nach_geschlossenen_standardkanaelen() {
    let spec = CommandSpec {
        env: BTreeMap::new(),
        program: "sh".into(),
        args: vec![
            "-c".into(),
            "exec 0<&- 1>&- 2>&-; sleep 0.3; exit 7".into(),
        ],
        segments: Vec::new(),
    };
    let mut proc = spawn_in_pty(&spec).unwrap();
    // Die Ausgabe endet, sobald alle Kanäle geschlossen sind – der Prozess lebt noch.
    while proc.output.recv().await.is_some() {}
    let exit = tokio::time::timeout(Duration::from_secs(5), proc.exit)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        exit,
        ExitInfo {
            code: Some(7),
            signal: None
        }
    );
}

/// PROC-003/AK2 (Treiber): Die Bereitschaftsprüfung sieht 200 erst nach dem Laden.
#[tokio::test]
async fn proc_003_ak2_bereitschaft_per_http() {
    let port = free_port();
    let port_s = port.to_string();
    let mut proc = spawn_in_pty(&spec(
        &[
            "serve",
            "m",
            "--port",
            &port_s,
            "--simulate-startup-ms",
            "600",
        ],
        &[],
    ))
    .unwrap();
    read_until(&mut proc, "Listening", Duration::from_secs(5)).await;
    let url = format!("http://127.0.0.1:{port}/health");
    assert_eq!(probe(&url, Duration::from_secs(2)).await.unwrap(), 503);
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(probe(&url, Duration::from_secs(2)).await.unwrap(), 200);
    terminate_group(proc.pid, Duration::from_secs(5), || {})
        .await
        .unwrap();
}

/// Ausgabeflut mit Farbcodes und Wagenrückläufen kommt vollständig und in Reihenfolge an
/// (Grundlage für TERM-001/AK2 und RES-002).
#[tokio::test]
async fn ausgabeflut_vollstaendig_und_geordnet() {
    let port = free_port().to_string();
    let mut proc = spawn_in_pty(&spec(
        &[
            "serve",
            "m",
            "--port",
            &port,
            "--simulate-log-flood",
            "20000",
        ],
        &[],
    ))
    .unwrap();
    let out = read_until(&mut proc, "Zeile 19999 ", Duration::from_secs(20)).await;
    let a = out.find("Zeile 100 ").unwrap();
    let b = out.find("Zeile 19999 ").unwrap();
    assert!(a < b);
    assert!(out.contains("\rLoading safetensors"));
    terminate_group(proc.pid, Duration::from_secs(5), || {})
        .await
        .unwrap();
}
