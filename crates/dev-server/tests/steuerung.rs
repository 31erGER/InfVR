//! Steuerschnittstelle über HTTP (CTL-001 bis CTL-003; Spec v1.11 §2).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use infvr_daemon::app::App;
use infvr_daemon::protocol::Event;
use infvr_dev_server::access::AccessPolicy;
use infvr_dev_server::control::{Channel, RING, RING_BYTES, ROUTES};
use infvr_dev_server::ui::Ui;
use infvr_dev_server::{serve_router, serve_router_parts};
use serde_json::{Value, json};
use tower::ServiceExt;

const KEY: &str = "nur-fuer-diesen-test-0815";

fn app(name: &str) -> App {
    let root = std::env::temp_dir().join(format!("infvr-steuerung-{}-{name}", std::process::id()));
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
    let app = App::new(dirs, paths, sup);
    app.set_telemetry_source(infvr_adapters::telemetry::source_by_name("none").unwrap());
    app
}

fn policy(key: Option<&str>) -> AccessPolicy {
    AccessPolicy::new(8787, &[], key.map(str::to_string))
}

fn request(method: Method, path: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "127.0.0.1:8787")
}

fn with_key(b: axum::http::request::Builder) -> axum::http::request::Builder {
    b.header(header::AUTHORIZATION, format!("Bearer {KEY}"))
}

async fn json_of(response: axum::response::Response) -> (StatusCode, Value) {
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let v = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, v)
}

async fn call(router: &axum::Router, req: Request<Body>) -> (StatusCode, Value) {
    json_of(router.clone().oneshot(req).await.unwrap()).await
}

async fn get(router: &axum::Router, path: &str) -> (StatusCode, Value) {
    call(
        router,
        with_key(request(Method::GET, path))
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

async fn post(router: &axum::Router, path: &str, body: Value) -> (StatusCode, Value) {
    call(
        router,
        with_key(request(Method::POST, path))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
}

async fn dispatch(app: &App, method: &str, p: Value) -> Value {
    app.dispatch(method, p).await.unwrap()
}

/// Felder, die sich zwischen zwei Abfragen ändern dürfen
fn steady(mut v: Value) -> Value {
    if let Some(t) = v.pointer_mut("/telemetry/samples") {
        *t = json!(0);
    }
    same_space(&mut v);
    v
}

/// Freier Platz auf dem Datenträger: Andere Tests schreiben währenddessen. Dass er ermittelt
/// wurde, bleibt im Vergleich.
fn same_space(v: &mut Value) {
    match v {
        Value::Object(fields) => {
            for (key, value) in fields {
                if key == "free_bytes" && value.is_number() {
                    *value = json!(1);
                } else {
                    same_space(value);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(same_space),
        _ => {}
    }
}

/// CTL-001/AK1, AK2: Die lesenden Adressen liefern, was die Befehle des Dienstes liefern.
#[tokio::test]
async fn ctl_001_ak1_ak2_lesende_adressen_wie_die_befehle() {
    let app = app("lesen");
    let router = serve_router(app.clone(), Ui::None, policy(Some(KEY)));

    let (s, status) = get(&router, "/api/status").await;
    assert_eq!(s, StatusCode::OK, "{status}");
    assert_eq!(
        status["server"],
        dispatch(&app, "status", Value::Null).await
    );
    assert_eq!(
        status["target"],
        dispatch(&app, "gateway.target", Value::Null).await
    );
    assert_eq!(status["open_requests"], 0);
    assert_eq!(status["downloads"], json!([]));

    let (s, profiles) = get(&router, "/api/profiles").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        profiles["presets"],
        dispatch(&app, "presets.list", Value::Null).await
    );
    assert_eq!(
        profiles["templates"],
        dispatch(&app, "templates.list", Value::Null).await
    );

    let (s, reco) = get(&router, "/api/recommendations").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        steady(reco),
        steady(dispatch(&app, "recommendations.list", Value::Null).await)
    );

    let (s, metrics) = get(&router, "/api/metrics").await;
    assert_eq!(s, StatusCode::OK);
    let telemetry = dispatch(&app, "telemetry.read", Value::Null).await;
    assert_eq!(
        steady(json!({ "telemetry": metrics["telemetry"] })),
        steady(json!({ "telemetry": telemetry }))
    );
    assert_eq!(metrics["state"], json!({ "state": "idle" }));
    assert_eq!(metrics["open_requests"], 0);
    assert_eq!(
        metrics["throughput"],
        dispatch(&app, "server.throughput", Value::Null).await
    );
    assert_eq!(metrics["throughput"]["available"], false);

    // STAT-003/AK2: GET /api/analytics ruft analytics.summary auf und prüft den Zeitraum
    let (s, analytics) = get(&router, "/api/analytics?range=24h").await;
    assert_eq!(s, StatusCode::OK, "{analytics}");
    assert_eq!(analytics["range"], "24h");
    assert_eq!(analytics["overview"]["requests"], 0);
    assert_eq!(analytics["buckets"].as_array().unwrap().len(), 24);
    let (s_bad, bad_err) = get(&router, "/api/analytics?range=quatsch").await;
    assert_eq!(s_bad, StatusCode::BAD_REQUEST, "{bad_err}");
    assert_eq!(bad_err["error"]["code"], "bad_request");
}

/// CTL-001/AK1, AK2, AK4: Ändernde Adressen wirken wie die Befehle; Fehler mit Statuscode
/// und der Form nach GW-008.
#[tokio::test]
async fn ctl_001_ak2_ak4_aendernde_adressen_und_fehler() {
    let app = app("aendern");
    let router = serve_router(app.clone(), Ui::None, policy(Some(KEY)));

    // Rückfrage ohne Bezug, wie downloads.start ohne confirm
    let entry =
        dispatch(&app, "recommendations.list", Value::Null).await["entries"][0]["entry"]["id"]
            .as_str()
            .unwrap()
            .to_string();
    let (s, ask) = post(&router, "/api/downloads", json!({ "entry": entry })).await;
    assert_eq!(s, StatusCode::OK, "{ask}");
    assert_eq!(
        steady(ask),
        steady(dispatch(&app, "downloads.start", json!({ "entry": entry })).await)
    );
    assert!(dispatch(&app, "downloads.list", Value::Null).await == json!([]));

    // unbekannter Eintrag: 400 mit Fehler nach GW-008
    let (s, e) = post(
        &router,
        "/api/downloads",
        json!({ "entry": "gibt-es-nicht", "confirm": true }),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(e["error"]["type"], "invalid_request_error");
    assert_eq!(e["error"]["code"], "bad_request");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Empfehlungsliste")
    );
    assert!(e["error"].get("param").is_some());

    // Abbrechen eines unbekannten Auftrags: 409
    let (s, e) = call(
        &router,
        with_key(request(Method::DELETE, "/api/downloads/abc"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");
    assert_eq!(e["error"]["code"], "not_allowed");

    // Umschalten auf ein unbekanntes Preset: 404
    let (s, e) = post(&router, "/api/switch", json!({ "preset": "Gibt es nicht" })).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{e}");
    assert_eq!(e["error"]["code"], "preset_not_found");

    // Umschalten auf ein Preset per Name setzt das Ziel wie gateway.set_target
    let engine = dispatch(
        &app,
        "engines.register",
        json!({ "program": mock_engine(), "name": "Mock" }),
    )
    .await;
    let engine_id = engine["installation"]["id"].clone();
    let mut preset = infvr_core::preset::ServerPreset::new(
        uuid::Uuid::new_v4(),
        "Ziel-Test",
        serde_json::from_value(engine_id).unwrap(),
    );
    preset.settings.model_ref = Some("org/model".into());
    let id = preset.id.to_string();
    dispatch(&app, "presets.save", json!({ "preset": preset })).await;
    let (s, target) = post(&router, "/api/switch", json!({ "preset": "Ziel-Test" })).await;
    assert_eq!(s, StatusCode::OK, "{target}");
    assert_eq!(target["target"]["id"], id.as_str());
    let now = dispatch(&app, "gateway.target", Value::Null).await;
    assert_eq!(now["target"]["id"], id.as_str());
    let _ = app.dispatch("stop", Value::Null).await;
}

fn mock_engine() -> String {
    let exe = std::env::current_exe().unwrap();
    exe.ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden")
        .display()
        .to_string()
}

/// CTL-003/AK1, AK3: Keine Adresse der Tabelle antwortet ohne den Schutz: fremder `Host`,
/// fremder `Origin`, ohne Schlüssel. CTL-003/AK2: Ändernde Adressen nur mit JSON-Körper.
#[tokio::test]
async fn ctl_003_ak1_ak2_ak3_keine_adresse_ohne_schutz() {
    let router = serve_router(app("schutz"), Ui::None, policy(Some(KEY)));
    for r in ROUTES {
        let path = r.path.replace("{id}", "abc");
        let method: Method = r.method.parse().unwrap();
        let body = || {
            if method == Method::POST {
                Body::from("{}")
            } else {
                Body::empty()
            }
        };
        // ohne Schlüssel
        let resp = router
            .clone()
            .oneshot(request(method.clone(), &path).body(body()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::UNAUTHORIZED,
            "{} {path}",
            r.method
        );
        // fremder Host
        let resp = router
            .clone()
            .oneshot(
                with_key(
                    Request::builder()
                        .method(method.clone())
                        .uri(&path)
                        .header(header::HOST, "boese.example:8787"),
                )
                .body(body())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::FORBIDDEN,
            "Host: {} {path}",
            r.method
        );
        // fremder Origin
        let resp = router
            .clone()
            .oneshot(
                with_key(request(method.clone(), &path))
                    .header(header::ORIGIN, "http://boese.example")
                    .body(body())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::FORBIDDEN,
            "Origin: {} {path}",
            r.method
        );
        // CTL-003/AK2: ändernd nur mit application/json
        if method == Method::POST {
            let resp = router
                .clone()
                .oneshot(
                    with_key(request(method.clone(), &path))
                        .header(header::CONTENT_TYPE, "text/plain")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE, "{path}");
            let (_, e) = json_of(resp).await;
            assert_eq!(e["error"]["code"], "unsupported_media_type");
        }
    }
}

/// CTL-001/AK1, AK3: Die Tabelle nennt alle Adressen der Spec; die Beschreibung in `docs/`
/// ist aus ihr erzeugt und aktuell.
#[test]
fn ctl_001_ak1_ak3_tabelle_und_beschreibung() {
    let paths: Vec<String> = ROUTES
        .iter()
        .map(|r| format!("{} {}", r.method, r.path))
        .collect();
    assert_eq!(
        paths,
        [
            "GET /api/status",
            "POST /api/switch",
            "GET /api/profiles",
            "GET /api/recommendations",
            "POST /api/downloads",
            "DELETE /api/downloads/{id}",
            "GET /api/downloads/stream",
            "GET /api/logs/stream",
            "GET /api/events/stream",
            "GET /api/metrics",
            "GET /api/analytics",
        ]
    );
    let doc =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/steuerschnittstelle.md");
    let text = infvr_dev_server::control::describe();
    // wie die Schnittstellentypen: bei jedem Testlauf erzeugt
    std::fs::write(&doc, &text).unwrap();
    for r in ROUTES {
        assert!(text.contains(r.path) && text.contains(r.answer));
    }
}

/// Liest Ereignisse eines SSE-Stroms, bis `n` beisammen sind.
async fn events_of(body: &mut Body, n: usize) -> Vec<(Option<String>, String, String)> {
    let mut buf = String::new();
    let mut out = Vec::new();
    while out.len() < n {
        let frame = tokio::time::timeout(Duration::from_secs(5), body.frame())
            .await
            .expect("kein Ereignis")
            .unwrap()
            .unwrap();
        if let Some(data) = frame.data_ref() {
            buf.push_str(&String::from_utf8_lossy(data));
        }
        while let Some(i) = buf.find("\n\n") {
            let block: String = buf.drain(..i + 2).collect();
            let (mut id, mut kind, mut data) = (None, String::from("message"), String::new());
            for line in block.lines() {
                if let Some(v) = line.strip_prefix("id:") {
                    id = Some(v.trim().to_string());
                } else if let Some(v) = line.strip_prefix("event:") {
                    kind = v.trim().to_string();
                } else if let Some(v) = line.strip_prefix("data:") {
                    data.push_str(v.trim_start());
                }
            }
            if !data.is_empty() {
                out.push((id, kind, data));
            }
        }
    }
    out
}

async fn open_stream(
    router: &axum::Router,
    path: &str,
    last: Option<&str>,
) -> axum::response::Response {
    let mut b = with_key(request(Method::GET, path));
    if let Some(l) = last {
        b = b.header("last-event-id", l);
    }
    let resp = router
        .clone()
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(
        resp.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/event-stream")
    );
    resp
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(50)).await;
}

/// CTL-002/AK1, AK2, AK4: Ströme als Server-Sent Events mit laufender Kennung; wer mit
/// `Last-Event-ID` wiederkommt, erhält das Fehlende; nach dem Schließen läuft nichts weiter.
#[tokio::test]
async fn ctl_002_ak1_ak2_ak4_stroeme_mit_kennung() {
    let app = app("strom");
    let (router, hub) = serve_router_parts(app.clone(), Ui::None, policy(Some(KEY)));
    let before = hub.clients();
    let resp = open_stream(&router, "/api/logs/stream", None).await;
    assert_eq!(hub.clients(), before + 1);
    let mut body = resp.into_body();
    settle().await;
    for i in 1..=3 {
        app.supervisor().emit(Event::Output {
            text: format!("Zeile {i}"),
        });
    }
    let got = events_of(&mut body, 3).await;
    let ids: Vec<String> = got.iter().map(|e| e.0.clone().unwrap()).collect();
    assert_eq!(got[0].1, "output");
    assert_eq!(
        serde_json::from_str::<Value>(&got[2].2).unwrap()["text"],
        "Zeile 3"
    );
    // AK4: Schließen beendet die Zustellung an diesen Client
    drop(body);
    settle().await;
    assert_eq!(hub.clients(), before);

    // während der Trennung zwei weitere; Wiederkehr mit der letzten Kennung
    app.supervisor().emit(Event::Output {
        text: "Zeile 4".into(),
    });
    app.supervisor().emit(Event::Output {
        text: "Zeile 5".into(),
    });
    settle().await;
    let resp = open_stream(&router, "/api/logs/stream", Some(&ids[2])).await;
    let mut body = resp.into_body();
    let got = events_of(&mut body, 2).await;
    let texts: Vec<String> = got
        .iter()
        .map(|e| {
            serde_json::from_str::<Value>(&e.2).unwrap()["text"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(texts, ["Zeile 4", "Zeile 5"]);
    // nur Ereignisse des eigenen Stroms
    app.supervisor().emit(Event::Notice {
        message: "anderes".into(),
        routine: false,
    });
    app.supervisor().emit(Event::Output {
        text: "Zeile 6".into(),
    });
    let got = events_of(&mut body, 1).await;
    assert!(got[0].2.contains("Zeile 6"));
}

/// CTL-002/AK3: Ein langsamer Client hält niemanden auf; was der Speicher nicht mehr hält,
/// meldet der Strom als Lücke, danach geht es weiter.
#[tokio::test]
async fn ctl_002_ak3_langsamer_client_erhaelt_luecke() {
    let app = app("langsam");
    let (router, hub) = serve_router_parts(app.clone(), Ui::None, policy(Some(KEY)));
    let resp = open_stream(&router, "/api/logs/stream", None).await;
    let mut body = resp.into_body();
    settle().await;
    // der Client liest nicht; der Dienst erzeugt mehr, als Puffer und Speicher halten
    let total = infvr_dev_server::control::RING + 600;
    for i in 1..=total {
        app.supervisor().emit(Event::Output {
            text: format!("Zeile {i}"),
        });
        if i % 200 == 0 {
            tokio::task::yield_now().await;
        }
    }
    settle().await;
    // ein zweiter Client ist sofort bedient: niemand wartet auf den langsamen
    let (s, _) = get(&router, "/api/status").await;
    assert_eq!(s, StatusCode::OK);
    let mut kinds = Vec::new();
    let mut last_text = String::new();
    while !last_text.ends_with(&format!("Zeile {total}")) {
        let got = events_of(&mut body, 1).await;
        kinds.push(got[0].1.clone());
        if got[0].1 == "luecke" {
            let gap: Value = serde_json::from_str(&got[0].2).unwrap();
            assert!(gap["lost"].as_u64().unwrap() >= 1, "{gap}");
        }
        if got[0].1 == "output" {
            last_text = serde_json::from_str::<Value>(&got[0].2).unwrap()["text"]
                .as_str()
                .unwrap()
                .to_string();
        }
    }
    assert!(
        kinds.contains(&"luecke".to_string()),
        "keine Lücke gemeldet"
    );
    assert!(
        kinds.len() <= infvr_dev_server::control::RING + 300,
        "{}",
        kinds.len()
    );
    let _ = Channel::Logs;
    drop(hub);
}

/// CTL-002/AK1: Downloads und Ereignisse der Wächter haben eigene Ströme.
#[tokio::test]
async fn ctl_002_ak1_downloads_und_waechter() {
    let app = app("waechter");
    let (router, _hub) = serve_router_parts(app.clone(), Ui::None, policy(Some(KEY)));
    let mut events = open_stream(&router, "/api/events/stream", None)
        .await
        .into_body();
    settle().await;
    app.supervisor().emit(Event::Control {
        event: Box::new(infvr_daemon::protocol::ControlEvent::Stall {
            at: "2026-12-13T10:00:00Z".into(),
            preset: "P".into(),
            open: 1,
            silent_ms: 90_000,
            gpu_busy_pct: Some(1.0),
            note: None,
            restart: false,
        }),
    });
    let got = events_of(&mut events, 1).await;
    assert_eq!(got[0].1, "stall");
    assert_eq!(
        serde_json::from_str::<Value>(&got[0].2).unwrap()["kind"],
        "stall"
    );
}

/// RES-001/AK4: Der Speicher der Ströme ist nach Größe begrenzt, nicht nur nach Zahl. Große
/// Bündel der Ausgabe lassen den Dienst nicht wachsen (gemessen im Server-Modus: 8 auf 68 MB
/// über sechs Fluten, solange nur die Zahl begrenzt war); was herausfällt, meldet der Strom
/// bei der Wiederkehr als Lücke (CTL-002/AK3).
#[tokio::test]
async fn res_001_ak4_stroeme_nach_groesse_begrenzt() {
    let app = app("groesse");
    let (router, hub) = serve_router_parts(app.clone(), Ui::None, policy(Some(KEY)));
    let bundle = "x".repeat(100 * 1024);
    for _ in 0..RING {
        hub.push(Channel::Logs, "output", bundle.clone());
    }
    let (count, bytes) = hub.retained(Channel::Logs);
    assert!(bytes <= RING_BYTES, "{bytes} Bytes in {count} Ereignissen");
    assert!((1..RING).contains(&count), "{count}");
    // Ein einzelnes Ereignis über der Grenze bleibt als neuestes erhalten.
    hub.push(Channel::Logs, "output", "y".repeat(RING_BYTES + 1));
    assert_eq!(hub.retained(Channel::Logs).0, 1);
    for _ in 0..RING {
        hub.push(Channel::Logs, "output", bundle.clone());
    }
    let count = hub.retained(Channel::Logs).0;
    // kleine Ereignisse: weiterhin bis zur Zahl
    for _ in 0..(2 * RING) {
        hub.push(Channel::Events, "guard", "{}".into());
    }
    assert_eq!(hub.retained(Channel::Events).0, RING);
    // Wiederkehr von weit vorn: zuerst die Lücke, dann das Gehaltene
    let resp = open_stream(&router, "/api/logs/stream", Some("1")).await;
    let mut body = resp.into_body();
    let got = events_of(&mut body, 1).await;
    assert_eq!(got[0].1, "luecke");
    let gap: Value = serde_json::from_str(&got[0].2).unwrap();
    let last = 2 * RING + 1;
    assert_eq!(gap["lost"].as_u64().unwrap() as usize, last - count - 1);
}
