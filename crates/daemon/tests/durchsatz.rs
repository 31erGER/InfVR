//! Durchsatz des laufenden Servers (UI-008/AK4) gegen die simulierte Engine.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use infvr_adapters::files::DataDirs;
use infvr_core::preset::ServerPreset;
use infvr_core::settings::ParamPath;
use infvr_core::state::StateKind;
use infvr_core::throughput::Throughput;
use infvr_daemon::app::App;
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::Snapshot;
use infvr_daemon::supervisor::Supervisor;
use serde_json::{Value, json};

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");

fn mock_engine() -> PathBuf {
    Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden")
}

fn app(name: &str) -> (App, PathBuf) {
    let root = std::env::temp_dir().join(format!("infvr-tp-{}-{name}", std::process::id()));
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
    (
        App::new(dirs, paths, Supervisor::new(Default::default())),
        root,
    )
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

async fn throughput(app: &App) -> Throughput {
    serde_json::from_value(
        app.dispatch("server.throughput", Value::Null)
            .await
            .unwrap(),
    )
    .unwrap()
}

async fn wait_ready(app: &App) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let s: Snapshot =
            serde_json::from_value(app.dispatch("status", Value::Null).await.unwrap()).unwrap();
        if s.state.kind() == StateKind::Ready {
            return;
        }
        assert!(Instant::now() < deadline, "nicht bereit: {:?}", s.state);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn ui_008_ak4_durchsatz_aus_dem_zaehler_der_engine() {
    let (app, root) = app("zaehler");
    // ohne Server: nicht verfügbar, mit Grund
    let t = throughput(&app).await;
    assert!(!t.available);
    assert_eq!(t.note.as_deref(), Some("kein bereiter Server"));

    let v = app
        .dispatch(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Mock" }),
        )
        .await
        .unwrap();
    let engine = serde_json::from_value(v["installation"]["id"].clone()).unwrap();
    let mut p = ServerPreset::new(uuid::Uuid::new_v4(), "Durchsatz", engine);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    // die simulierte Engine meldet 200 Tokens je Sekunde
    p.settings
        .env
        .insert("MOCK_TOKENS_PER_S".into(), "200".into());
    app.dispatch("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    wait_ready(&app).await;

    // erster Messpunkt: noch keine Rate
    let first = throughput(&app).await;
    assert!(first.available, "{first:?}");
    assert_eq!(
        first.metric.as_deref(),
        Some("mock:generation_tokens_total")
    );
    assert_eq!(first.tokens_per_s, None);
    assert_eq!(first.note.as_deref(), Some("wird gemessen"));

    tokio::time::sleep(Duration::from_millis(1300)).await;
    let second = throughput(&app).await;
    let rate = second
        .tokens_per_s
        .expect("Rate nach dem zweiten Messpunkt");
    assert!((120.0..=280.0).contains(&rate), "{rate}");
    assert_eq!(second.note, None);

    let _ = app.dispatch("stop", Value::Null).await;
    let _ = std::fs::remove_dir_all(root);
}
