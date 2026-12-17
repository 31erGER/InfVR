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
    assert_eq!(
        kinds,
        vec![
            "vllm",
            "radiance",
            "mock",
            "mock-config",
            "paiton",
            "llamacpp"
        ]
    );

    let (_, body) = rpc(
        router(app("err"), None),
        json!({ "method": "gibt.es.nicht" }),
    )
    .await;
    assert_eq!(body["Err"]["kind"], "bad_request");

    let (_, body) = rpc(router(app("status"), None), json!({ "method": "status" })).await;
    assert_eq!(body["Ok"]["state"]["state"], "idle");
}

/// Methoden, die die Oberfläche aufruft: das erste Argument jedes `invoke(…)` in ihren
/// Quellen, auch wenn es zwischen zwei Methoden wählt (`a ? 'x.y' : 'x.z'`).
fn ui_methods(dir: &std::path::Path, out: &mut std::collections::BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            // erzeugte Typen und der simulierte Dienst der Tests rufen nichts auf
            if name != "generated" && name != "test" {
                ui_methods(&path, out);
            }
            continue;
        }
        let source = name.ends_with(".svelte") || name.ends_with(".ts");
        // Die Transportschicht selbst spricht mit der Hülle, nicht mit der Anwendungslogik.
        if !source || name.ends_with(".test.ts") || name == "transport.ts" {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for call in text.split("invoke").skip(1) {
            // optionale Typangabe `<…>` überspringen, dann muss die Klammer folgen
            let mut rest = call;
            if rest.starts_with('<') {
                let mut depth = 0;
                let end = rest.char_indices().find_map(|(i, c)| {
                    depth += match c {
                        '<' => 1,
                        '>' => -1,
                        _ => 0,
                    };
                    (depth == 0).then_some(i + 1)
                });
                rest = &rest[end.unwrap_or(rest.len())..];
            }
            let Some(args) = rest.strip_prefix('(') else {
                continue;
            };
            // erstes Argument: bis zum Komma oder zur schließenden Klammer auf oberster Ebene
            let mut depth = 0;
            let end = args.char_indices().find_map(|(i, c)| {
                match c {
                    '(' => depth += 1,
                    ')' if depth == 0 => return Some(i),
                    ')' => depth -= 1,
                    ',' if depth == 0 => return Some(i),
                    _ => {}
                }
                None
            });
            let first = &args[..end.unwrap_or(args.len())];
            for literal in first.split('\'').skip(1).step_by(2) {
                let is_method = !literal.is_empty()
                    && literal
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_');
                if is_method {
                    out.insert(literal.to_string());
                }
            }
        }
    }
}

/// DIST-012/AK3: Alle Funktionen der Oberfläche sind im Browser nutzbar wie im Fenster der
/// Desktop-Pakete – jede Methode, die die Oberfläche aufruft, beantwortet der Server-Modus
/// mit derselben Anwendungslogik. Ausgenommen ist nur, was die Anwendungshülle selbst
/// beantwortet (Eintrag des AppImage im Anwendungsmenü, Ersetzen eines Dienstes anderer
/// Version): Das gibt es im Browser nicht, und die Oberfläche ruft es dort nicht auf.
#[tokio::test]
async fn dist_012_ak3_alle_funktionen_der_oberflaeche_im_browser() {
    let frontend = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../frontend/src");
    let mut methods = std::collections::BTreeSet::new();
    ui_methods(&frontend, &mut methods);
    for known in [
        "status",
        "server.start",
        "server.restart",
        "catalog.list",
        "catalog.scan",
        "settings.set",
        "system.check",
        "engines.install",
    ] {
        assert!(
            methods.contains(known),
            "{known} nicht unter den Aufrufen der Oberfläche gefunden: {methods:?}"
        );
    }
    assert!(
        methods.len() >= 50,
        "nur {} Aufrufe gefunden",
        methods.len()
    );

    let shell_only: Vec<&String> = methods
        .iter()
        .filter(|m| m.starts_with("app.") || m.starts_with("daemon."))
        .collect();
    assert_eq!(
        shell_only,
        [
            "app.menu.set",
            "app.menu.status",
            "daemon.foreign",
            "daemon.replace"
        ],
        "neue Aufrufe an die Anwendungshülle brauchen eine Entsprechung im Browser oder eine Begründung hier"
    );

    let root = std::env::temp_dir().join(format!("infvr-dev-{}-alle", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let app = infvr_daemon::app::App::with_secrets(
        infvr_adapters::files::DataDirs {
            config: root.join("config"),
            cache: root.join("cache"),
            data: root.join("data"),
        },
        infvr_daemon::paths::Paths {
            runtime_dir: root.join("run"),
            state_dir: root.join("state"),
        },
        infvr_daemon::supervisor::Supervisor::new(Default::default()),
        Box::new(infvr_adapters::secrets::MemoryStore::default()),
    );
    for method in methods.iter().filter(|m| !shell_only.contains(m)) {
        let (status, body) = rpc(
            router(app.clone(), None),
            json!({ "method": method, "params": null }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{method}");
        // Ohne Parameter antworten viele Methoden mit einem Fehler – aber jede ist bekannt.
        let text = body.to_string();
        assert!(
            !text.contains("unbekannte Methode"),
            "{method} kennt der Server-Modus nicht: {text}"
        );
    }
    // Die Aufrufe an die Hülle stehen in der Oberfläche hinter der Abfrage, ob sie in der
    // Desktop-App läuft.
    for file in ["lib/store.svelte.ts", "views/Settings.svelte"] {
        let text = std::fs::read_to_string(frontend.join(file)).unwrap();
        assert!(text.contains("inDesktopApp()"), "{file}");
    }
}
