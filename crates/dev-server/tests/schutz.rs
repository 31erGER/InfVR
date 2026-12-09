//! Schutz des Server-Modus (DIST-015) und eingebaute Oberfläche (DIST-012).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use infvr_dev_server::access::{AccessPolicy, bind_warning};
use infvr_dev_server::ui::{Asset, Ui};
use infvr_dev_server::{router, serve_router};
use serde_json::{Value, json};
use tower::ServiceExt;

const KEY: &str = "nur-fuer-diesen-test-4711";

fn app(name: &str) -> infvr_daemon::app::App {
    let root = std::env::temp_dir().join(format!("infvr-schutz-{}-{name}", std::process::id()));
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

static ASSETS: &[Asset] = &[
    Asset {
        path: "index.html",
        bytes: b"<!doctype html><title>InfVR</title><script src=\"/assets/app.js\"></script>",
    },
    Asset {
        path: "assets/app.js",
        bytes: b"console.log('oberflaeche')",
    },
];

fn policy(key: Option<&str>) -> AccessPolicy {
    AccessPolicy::new(8787, &[], key.map(str::to_string))
}

fn guarded(name: &str, key: Option<&str>) -> axum::Router {
    serve_router(app(name), Ui::Embedded(ASSETS), policy(key))
}

fn get(path: &str) -> axum::http::request::Builder {
    Request::get(path).header(header::HOST, "127.0.0.1:8787")
}

fn rpc_request(host: &str, origin: Option<&str>) -> Request<Body> {
    let mut b = Request::post("/api/rpc")
        .header(header::HOST, host)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(o) = origin {
        b = b.header(header::ORIGIN, o);
    }
    b.body(Body::from(json!({ "method": "status" }).to_string()))
        .unwrap()
}

async fn text(response: axum::response::Response) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// DIST-015/AK1: Ein fremder `Host` wird abgewiesen (Schutz vor DNS-Rebinding); die
/// erlaubten Namen sind in der Vorgabe `127.0.0.1` und `localhost` mit dem eigenen Port.
#[tokio::test]
async fn dist_015_ak1_fremder_host_wird_abgewiesen() {
    for host in ["127.0.0.1:8787", "localhost:8787", "LOCALHOST:8787"] {
        let r = guarded("host-ok", None)
            .oneshot(rpc_request(host, None))
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "{host}");
    }
    for host in [
        "boese.example:8787",
        "127.0.0.1:9999",
        "localhost",
        "127.0.0.1.boese.example:8787",
    ] {
        let r = guarded("host-fremd", None)
            .oneshot(rpc_request(host, None))
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::FORBIDDEN, "{host}");
    }
    // ohne Host-Kopfzeile ebenfalls
    let r = guarded("host-fehlt", None)
        .oneshot(
            Request::post("/api/rpc")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{\"method\":\"status\"}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    // auch die Oberfläche selbst wird einem fremden Namen nicht ausgeliefert
    let r = guarded("host-ui", None)
        .oneshot(
            Request::get("/")
                .header(header::HOST, "boese.example:8787")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

/// DIST-015/AK1: Eine fremde `Origin` wird abgewiesen, auch wenn der `Host` stimmt – eine
/// geöffnete Webseite kann die Oberfläche nicht fernsteuern.
#[tokio::test]
async fn dist_015_ak1_fremde_origin_wird_abgewiesen() {
    for origin in ["http://127.0.0.1:8787", "http://localhost:8787"] {
        let r = guarded("origin-ok", None)
            .oneshot(rpc_request("127.0.0.1:8787", Some(origin)))
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "{origin}");
    }
    for origin in [
        "https://boese.example",
        "http://127.0.0.1:5173",
        "null",
        "http://localhost:8787.boese.example",
    ] {
        let r = guarded("origin-fremd", None)
            .oneshot(rpc_request("127.0.0.1:8787", Some(origin)))
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::FORBIDDEN, "{origin}");
    }
    // Der Browser kennzeichnet seitenfremde Anfragen; an der Schnittstelle genügt das.
    let r = guarded("fetch-site", None)
        .oneshot(
            get("/api/hello")
                .header("sec-fetch-site", "cross-site")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

/// DIST-015/AK1: Dasselbe gilt für den Kanal der Terminalausgabe (WebSocket).
#[tokio::test]
async fn dist_015_ak1_kanal_der_terminalausgabe() {
    let upgrade = |host: &str, origin: &str| {
        Request::get("/api/events")
            .header(header::HOST, host)
            .header(header::ORIGIN, origin)
            .header(header::CONNECTION, "upgrade")
            .header(header::UPGRADE, "websocket")
            .header("sec-websocket-version", "13")
            .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
            .body(Body::empty())
            .unwrap()
    };
    let r = guarded("ws-origin", None)
        .oneshot(upgrade("127.0.0.1:8787", "https://boese.example"))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    let r = guarded("ws-host", None)
        .oneshot(upgrade("boese.example:8787", "http://boese.example:8787"))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    // Mit Zugangsschlüssel, aber ohne Anmeldung: keine Ausgabe.
    let r = guarded("ws-key", Some(KEY))
        .oneshot(upgrade("127.0.0.1:8787", "http://127.0.0.1:8787"))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
}

/// DIST-015/AK1: Weitere Namen müssen ausdrücklich erlaubt werden (z. B. der
/// Entwicklungsmodus mit der Oberfläche auf einem zweiten Port).
#[tokio::test]
async fn dist_015_ak1_weitere_namen_ausdruecklich() {
    let policy = AccessPolicy::new(8787, &["127.0.0.1:5173".into()], None);
    let r = serve_router(app("weitere"), Ui::None, policy)
        .oneshot(rpc_request("127.0.0.1:5173", Some("http://127.0.0.1:5173")))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
}

/// DIST-015/AK2: Mit gesetztem Zugangsschlüssel erhält eine Anfrage ohne ihn keine Daten
/// und löst keine Aktion aus.
#[tokio::test]
async fn dist_015_ak2_ohne_schluessel_keine_daten_und_keine_aktion() {
    let app = app("key");
    let router = serve_router(app.clone(), Ui::Embedded(ASSETS), policy(Some(KEY)));

    let r = router
        .clone()
        .oneshot(rpc_request("127.0.0.1:8787", Some("http://127.0.0.1:8787")))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    assert!(!text(r).await.contains("idle"));

    // Eine Aktion (Einstellung ändern) kommt nicht an.
    let set = Request::post("/api/rpc")
        .header(header::HOST, "127.0.0.1:8787")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "method": "settings.set", "params": { "key": "ring_lines", "value": 1234 } })
                .to_string(),
        ))
        .unwrap();
    assert_eq!(
        router.clone().oneshot(set).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    let settings = app.dispatch("settings.get", Value::Null).await.unwrap();
    assert_ne!(settings["settings"]["ring_lines"], 1234);

    // Statt der Oberfläche erscheint nur die Anmeldung; sie enthält keine Daten.
    let r = router
        .clone()
        .oneshot(get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let page = text(r).await;
    assert!(page.contains("type=\"password\""), "{page}");
    assert!(!page.contains("assets/app.js"));
    let r = router
        .clone()
        .oneshot(get("/assets/app.js").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert!(!text(r).await.contains("oberflaeche"));

    // Ein falscher Schlüssel meldet nicht an.
    let login = |key: &str| {
        Request::post("/api/anmelden")
            .header(header::HOST, "127.0.0.1:8787")
            .header(header::ORIGIN, "http://127.0.0.1:8787")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "schluessel": key }).to_string()))
            .unwrap()
    };
    let r = router.clone().oneshot(login("falsch")).await.unwrap();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    assert!(r.headers().get(header::SET_COOKIE).is_none());

    // Mit dem Schlüssel: Sitzung, danach Daten und Oberfläche.
    let r = router.clone().oneshot(login(KEY)).await.unwrap();
    assert_eq!(r.status(), StatusCode::NO_CONTENT);
    let cookie = r.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .to_string();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
    let session = cookie.split(';').next().unwrap().to_string();
    let mut request = rpc_request("127.0.0.1:8787", Some("http://127.0.0.1:8787"));
    request
        .headers_mut()
        .insert(header::COOKIE, session.parse().unwrap());
    let r = router.clone().oneshot(request).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert!(text(r).await.contains("idle"));
    let r = router
        .clone()
        .oneshot(
            get("/")
                .header(header::COOKIE, &session)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(text(r).await.contains("assets/app.js"));

    // Für Skripte: der Schlüssel als Bearer-Angabe.
    let mut request = rpc_request("127.0.0.1:8787", None);
    request.headers_mut().insert(
        header::AUTHORIZATION,
        format!("Bearer {KEY}").parse().unwrap(),
    );
    assert_eq!(
        router.clone().oneshot(request).await.unwrap().status(),
        StatusCode::OK
    );

    // Die Zustandsprüfung des Containers braucht keinen Schlüssel und verrät nichts.
    let r = router
        .oneshot(get("/api/bereit").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::NO_CONTENT);
    assert!(text(r).await.is_empty());
}

/// DIST-015/AK3: Bindet das Programm an eine andere als die Loopback-Adresse und ist kein
/// Zugangsschlüssel gesetzt, gibt es eine deutliche Warnung. Im Container teilt die
/// Compose-Datei über `INFVR_VEROEFFENTLICHT_AN` mit, dass sie nur an die Loopback-Adresse
/// des Rechners veröffentlicht; dann entfällt die Warnung.
#[test]
fn dist_015_ak3_warnung_bei_offener_adresse_ohne_schluessel() {
    let open = "0.0.0.0:8787".parse().unwrap();
    let lan = "192.168.1.20:8787".parse().unwrap();
    let local = "127.0.0.1:8787".parse().unwrap();
    let local6 = "[::1]:8787".parse().unwrap();

    let warning = bind_warning(open, false, None).expect("Warnung");
    assert!(warning.contains("WARNUNG") && warning.contains("INFVR_ZUGANG"));
    assert!(bind_warning(lan, false, None).is_some());
    assert!(bind_warning(local, false, None).is_none());
    assert!(bind_warning(local6, false, None).is_none());
    // mit Schlüssel keine Warnung
    assert!(bind_warning(open, true, None).is_none());
    // die Compose-Datei veröffentlicht nur an 127.0.0.1
    assert!(bind_warning(open, false, Some("127.0.0.1")).is_none());
    // … oder eben nicht
    assert!(bind_warning(open, false, Some("0.0.0.0")).is_some());
    assert!(bind_warning(open, false, Some("")).is_some());
}

/// DIST-015/AK4: Der Zugangsschlüssel steht weder in Antworten der Oberfläche noch in
/// der Sitzung noch in der Darstellung der Regeln (Protokolle).
#[tokio::test]
async fn dist_015_ak4_schluessel_nie_im_klartext() {
    let policy = policy(Some(KEY));
    assert!(!format!("{policy:?}").contains(KEY));
    assert!(!policy.describe().contains(KEY));
    let router = serve_router(app("klartext"), Ui::Embedded(ASSETS), policy);

    let r = router
        .clone()
        .oneshot(get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert!(!text(r).await.contains(KEY));
    let r = router
        .clone()
        .oneshot(
            Request::post("/api/anmelden")
                .header(header::HOST, "127.0.0.1:8787")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "schluessel": KEY }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let cookie = r.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .to_string();
    assert!(!cookie.contains(KEY), "Sitzung enthält den Schlüssel");
    assert!(!text(r).await.contains(KEY));
    // Auch eine Abweisung nennt ihn nicht.
    let r = router
        .oneshot(rpc_request("127.0.0.1:8787", None))
        .await
        .unwrap();
    assert!(!text(r).await.contains(KEY));
}

/// DIST-012/AK1, AK2: Ein Port liefert die eingebaute Oberfläche und deren Schnittstelle
/// zum Dienst; Quellcode, Build oder Node sind dafür nicht nötig.
#[tokio::test]
async fn dist_012_ak1_ak2_ein_port_fuer_oberflaeche_und_schnittstelle() {
    let router = guarded("einport", None);
    let r = router
        .clone()
        .oneshot(get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert!(
        r.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    assert!(text(r).await.contains("<title>InfVR</title>"));

    let r = router
        .clone()
        .oneshot(get("/assets/app.js").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert!(
        r.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .contains("javascript")
    );
    assert_eq!(text(r).await, "console.log('oberflaeche')");

    let r = router
        .clone()
        .oneshot(rpc_request("127.0.0.1:8787", None))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);

    // Unbekannte Dateien sind kein Einfallstor: kein Griff ins Dateisystem.
    for path in [
        "/assets/fehlt.js",
        "/../etc/passwd",
        "/assets/../../etc/passwd",
    ] {
        let r = router
            .clone()
            .oneshot(get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::NOT_FOUND, "{path}");
    }
}

/// DIST-012/AK6, PROC-009/AK2: Server-Modus und Entwicklungsmodus verwenden denselben
/// Router und dieselbe Anwendungslogik; eine Inferenz-API stellt auch der Server-Modus
/// an seinem Port nicht bereit (dafür gibt es nur den Modell-Endpunkt, GW-001).
#[tokio::test]
async fn dist_012_ak6_dieselbe_logik_wie_im_entwicklungsmodus() {
    let request = || rpc_request("127.0.0.1:8787", None);
    let server = guarded("gleich-server", None)
        .oneshot(request())
        .await
        .unwrap();
    let dev = router(app("gleich-dev"), None)
        .oneshot(request())
        .await
        .unwrap();
    assert_eq!(text(server).await, text(dev).await);

    for path in ["/v1/models", "/v1/chat/completions", "/health"] {
        let r = guarded("keine-api", None)
            .oneshot(get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::NOT_FOUND, "{path}");
    }
}
