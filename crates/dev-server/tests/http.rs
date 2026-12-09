//! Entwicklungsserver (DEV-001, DEV-002/AK1).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use infvr_dev_server::{DEFAULT_LISTEN, listen_addr, router};
use serde_json::{Value, json};
use tower::ServiceExt;

fn app(name: &str) -> infvr_daemon::app::App {
    let root = std::env::temp_dir().join(format!("infvr-dev-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dirs = infvr_adapters::files::DataDirs {
        config: root.join("config"),
        cache: root.join("cache"),
        data: root.join("data"),
    };
    let paths = infvr_daemon::paths::Paths {
        runtime_dir: root.join("run"),
        state_dir: root.join("state"),
    };
    let sup = infvr_daemon::supervisor::Supervisor::new(Default::default());
    infvr_daemon::app::App::new(dirs, paths, sup)
}

async fn rpc(router: axum::Router, body: Value) -> (StatusCode, Value) {
    let response = router
        .oneshot(
            Request::post("/api/rpc")
                .header("host", "127.0.0.1:8787")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

/// DEV-001/AK2, DIST-012/AK5, DIST-005/AK3: Entwicklungsserver und Server-Modus binden ohne
/// ausdrückliche Angabe nur an die Loopback-Adresse.
#[test]
fn dev_001_ak2_nur_loopback() {
    assert_eq!(DEFAULT_LISTEN, "127.0.0.1:8787");
    assert!(listen_addr(None).unwrap().ip().is_loopback());
    assert!(
        listen_addr(Some("127.0.0.1:9000"))
            .unwrap()
            .ip()
            .is_loopback()
    );
    assert!(listen_addr(Some("kein-socket")).is_err());
}

/// PROC-009/AK2: Das Produkt stellt selbst keine Inferenz-API bereit; am Port der
/// Oberfläche gibt es keine Pfade der Engine.
#[tokio::test]
async fn proc_009_ak2_keine_eigene_inferenz_api() {
    for path in ["/v1/models", "/v1/chat/completions", "/health"] {
        let response = router(app("noapi"), None)
            .oneshot(
                Request::get(path)
                    .header("host", "127.0.0.1:8787")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
}

/// DEV-002/AK1, DEV-001/AK1: Der Entwicklungsserver ruft dieselbe Anwendungslogik auf wie
/// der Dienst; Anfragen und Fehler haben dieselbe Form.
#[tokio::test]
async fn dev_002_ak1_dieselbe_anwendungslogik() {
    let (status, body) = rpc(
        router(app("rpc"), None),
        json!({ "method": "adapters.list" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let kinds: Vec<&str> = body["Ok"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["vllm", "mock", "mock-config"]);

    let (_, body) = rpc(
        router(app("err"), None),
        json!({ "method": "gibt.es.nicht" }),
    )
    .await;
    assert_eq!(body["Err"]["kind"], "bad_request");

    let (_, body) = rpc(router(app("status"), None), json!({ "method": "status" })).await;
    assert_eq!(body["Ok"]["state"]["state"], "idle");
}
