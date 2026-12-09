//! Einheitliche Kommandozeile und Verzeichnisse von Dienst und Steuerbefehl (DIST-016).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_daemon::client::Client;
use infvr_daemon::paths::Paths;
use serde_json::{Value, json};

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");
const CTL: &str = env!("CARGO_BIN_EXE_infvr-ctl");

fn output(program: &str, args: &[&str], env: &[(&str, &str)]) -> String {
    let mut cmd = Command::new(program);
    cmd.args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{program} {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// DIST-016/AK2: Dienst und Steuerbefehl nennen mit `--help` ihre Schalter samt Variable
/// und mit `--version` ihre Version.
#[test]
fn dist_016_ak2_hilfe_und_version() {
    for (program, name, own) in [
        (DAEMON, "infvr-daemon", "INFVR_SECRET_STORE"),
        (CTL, "infvr-ctl", "INFVR_DAEMON"),
    ] {
        let help = output(program, &["--help"], &[]);
        for expected in [
            own,
            "--config-dir",
            "INFVR_CONFIG_DIR",
            "INFVR_DATA_DIR",
            "INFVR_CACHE_DIR",
            "INFVR_STATE_DIR",
            "INFVR_RUNTIME_DIR",
            "--dirs",
            "--version",
        ] {
            assert!(help.contains(expected), "{name} --help ohne {expected}");
        }
        assert_eq!(
            output(program, &["--version"], &[]),
            format!("{name} {}\n", env!("CARGO_PKG_VERSION"))
        );
    }
}

/// DIST-016/AK1: Die Verzeichnis-Variablen wirken in Dienst und Steuerbefehl gleich: Der
/// über den Steuerbefehl gestartete Dienst legt Socket und Einstellungen dort ab.
#[tokio::test]
async fn dist_016_ak1_verzeichnisse_wirken_gleich() {
    let root: PathBuf = std::env::temp_dir().join(format!("infvr-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = |name: &str| root.join(name).display().to_string();
    let env_owned = [
        ("INFVR_CONFIG_DIR", dir("config")),
        ("INFVR_DATA_DIR", dir("data")),
        ("INFVR_CACHE_DIR", dir("cache")),
        ("INFVR_STATE_DIR", dir("state")),
        ("INFVR_RUNTIME_DIR", dir("run")),
        ("INFVR_DAEMON", DAEMON.to_string()),
        ("INFVR_SECRET_STORE", "memory".to_string()),
        ("INFVR_TELEMETRY", "none".to_string()),
    ];
    let env: Vec<(&str, &str)> = env_owned.iter().map(|(k, v)| (*k, v.as_str())).collect();

    for program in [DAEMON, CTL] {
        let listed = output(program, &["--dirs"], &env);
        for (var, value) in env.iter().take(5) {
            assert!(
                listed.contains(&format!("{var}={value}\n")),
                "{program}: {listed}"
            );
        }
        // Ein Schalter geht der Variable vor.
        let listed = output(program, &["--state-dir", "/y/state", "--dirs"], &env);
        assert!(listed.contains("INFVR_STATE_DIR=/y/state\n"), "{listed}");
    }

    // Der Steuerbefehl startet den Dienst; beide verwenden die Verzeichnisse der Umgebung.
    let status = output(CTL, &["status"], &env);
    assert!(status.contains("\"idle\""), "{status}");
    assert!(root.join("run/daemon.sock").exists());

    let paths = Paths {
        runtime_dir: root.join("run"),
        state_dir: root.join("state"),
    };
    let mut client = Client::connect(&paths).await.unwrap();
    let _: Value = client
        .call(
            "settings.set",
            json!({ "key": "ring_lines", "value": 4321 }),
        )
        .await
        .unwrap();
    let settings = std::fs::read_to_string(root.join("config/settings.toml")).unwrap();
    assert!(settings.contains("4321"), "{settings}");

    // aufräumen: Dienst beenden
    let pid = client.welcome.daemon_pid;
    drop(client);
    let _ = Command::new("kill").arg(pid.to_string()).status();
    let deadline = Instant::now() + Duration::from_secs(10);
    while std::path::Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&root);
}
