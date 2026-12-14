//! Server-Modus und Entwicklungsserver (DIST-012, DEV-001): dieselbe Anwendungslogik wie
//! der Hintergrunddienst (DEV-002/AK1), erreichbar über HTTP und WebSocket, damit die
//! Oberfläche in einem beliebigen Browser läuft. Die Desktop-Pakete öffnen keinen
//! Netzwerkport (DIST-005/AK3); dieser Weg ist die dort vermerkte Ausnahme für den
//! Container und die Entwicklung, in der Vorgabe nur an der Loopback-Adresse.
//!
//! - `POST /api/rpc` mit `{"method": …, "params": …}` → `{"Ok": …}` bzw. `{"Err": …}`
//! - `GET /api/events` (WebSocket): zuerst der vollständige Stand (`resync`), danach jedes
//!   Ereignis wie beim Dienst
//! - `GET /api/bereit`: Zustandsprüfung des Containers, ohne Inhalt
//! - `POST /api/anmelden`: Sitzung gegen den Zugangsschlüssel (DIST-015/AK2)
//! - Steuerschnittstelle (CTL-001 bis CTL-003): benannte Adressen und Ströme, [`control`]
//! - alles andere: die Oberfläche – eingebaut oder aus einem Verzeichnis
//!
//! Jede Anfrage durchläuft zuerst die Schutzprüfungen ([`access`], DIST-015).

pub mod access;
pub mod control;
#[cfg(unix)]
pub mod program;
#[cfg(unix)]
pub mod protokoll;
pub mod ui;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use infvr_daemon::app::App;
use infvr_daemon::protocol::{Event, PROTOCOL, RemoteError, VERSION};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use crate::access::AccessPolicy;
use crate::ui::Ui;

/// Standardadresse: nur Loopback (DEV-001/AK2, DIST-012/AK5).
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8787";

/// Adresse zum Lauschen; ohne Angabe die Loopback-Adresse.
pub fn listen_addr(arg: Option<&str>) -> Result<SocketAddr, String> {
    arg.unwrap_or(DEFAULT_LISTEN)
        .parse()
        .map_err(|e| format!("ungültige Adresse: {e}"))
}

#[derive(Deserialize)]
struct RpcRequest {
    method: String,
    #[serde(default)]
    params: Value,
}

async fn rpc(
    State(app): State<App>,
    Json(req): Json<RpcRequest>,
) -> Json<Result<Value, RemoteError>> {
    Json(app.dispatch(&req.method, req.params).await)
}

async fn hello() -> Json<Value> {
    Json(json!({ "protocol": PROTOCOL, "version": VERSION }))
}

async fn ready() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn events(State(app): State<App>, ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(move |socket| forward(socket, app))
}

/// Leitet Ereignisse weiter; ein zu langsamer Browser erhält den vollständigen Stand
/// (RES-002/AK2). Schließen des Tabs entspricht dem Schließen der Oberfläche: Der Server
/// der Engine läuft weiter (DIST-012/AK4).
async fn forward(mut socket: WebSocket, app: App) {
    let (snapshot, mut rx) = app.supervisor().attach();
    let first = Event::Resync {
        snapshot: Box::new(snapshot),
    };
    if send(&mut socket, &first).await.is_err() {
        return;
    }
    loop {
        let event = match rx.recv().await {
            Ok(e) => e,
            Err(RecvError::Lagged(_)) => Event::Resync {
                snapshot: Box::new(app.supervisor().snapshot()),
            },
            Err(RecvError::Closed) => break,
        };
        if send(&mut socket, &event).await.is_err() {
            break;
        }
    }
}

async fn send(socket: &mut WebSocket, event: &Event) -> Result<(), ()> {
    let text = serde_json::to_string(event).map_err(|_| ())?;
    socket
        .send(Message::Text(text.into()))
        .await
        .map_err(|_| ())
}

#[derive(Deserialize)]
struct Login {
    schluessel: String,
}

/// Wartezeit nach einem falschen Schlüssel; bremst das Durchprobieren.
const LOGIN_DELAY: Duration = Duration::from_millis(400);

async fn login(State(policy): State<Arc<AccessPolicy>>, Json(body): Json<Login>) -> Response {
    match policy.login(&body.schluessel) {
        Some(cookie) => match HeaderValue::from_str(&cookie) {
            Ok(value) => (StatusCode::NO_CONTENT, [(header::SET_COOKIE, value)]).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        None => {
            tokio::time::sleep(LOGIN_DELAY).await;
            StatusCode::UNAUTHORIZED.into_response()
        }
    }
}

const CSP_APP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
                       connect-src 'self' ws: wss:; frame-ancestors 'none'";
const CSP_LOGIN: &str = "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; \
                         connect-src 'self'; frame-ancestors 'none'";

fn harden(mut response: Response, csp: &'static str) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(csp),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

/// Schutzprüfungen vor jeder Anfrage (DIST-015/AK1, AK2).
async fn protect(
    State(policy): State<Arc<AccessPolicy>>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    let api = path.starts_with("/api/");
    if let Err(rejection) = policy.check_origin(request.headers(), api) {
        return harden(
            (StatusCode::FORBIDDEN, rejection.to_string()).into_response(),
            CSP_APP,
        );
    }
    if !policy.authenticated(request.headers()) {
        let open = matches!(
            (request.method(), path),
            (&Method::GET, "/api/bereit") | (&Method::POST, "/api/anmelden")
        );
        if !open {
            // Statt der Oberfläche nur die Anmeldung; die Schnittstelle antwortet ohne Inhalt.
            let response = if !api && request.method() == Method::GET {
                (StatusCode::UNAUTHORIZED, Html(ui::LOGIN_PAGE)).into_response()
            } else {
                StatusCode::UNAUTHORIZED.into_response()
            };
            return harden(response, CSP_LOGIN);
        }
    }
    harden(next.run(request).await, CSP_APP)
}

/// Vollständiger Router des Server-Modus: Schnittstelle, Oberfläche und Schutzprüfungen.
/// Entwicklungsmodus und Server-Modus verwenden denselben (DIST-012/AK6).
pub fn serve_router(app: App, ui: Ui, policy: AccessPolicy) -> Router {
    serve_router_parts(app, ui, policy).0
}

/// Wie [`serve_router`], dazu der Verteiler der Ströme (für Tests von CTL-002).
pub fn serve_router_parts(
    app: App,
    ui: Ui,
    policy: AccessPolicy,
) -> (Router, Arc<control::StreamHub>) {
    let policy = Arc::new(policy);
    let hub = control::StreamHub::new();
    // CTL-003/AK1: die Steuerschnittstelle liegt unter derselben Schutzschicht
    let api = Router::new()
        .route("/api/hello", get(hello))
        .route("/api/bereit", get(ready))
        .route("/api/rpc", post(rpc))
        .route("/api/events", get(events))
        .with_state(app.clone())
        .route("/api/anmelden", post(login).with_state(policy.clone()))
        .merge(control::routes(app, hub.clone()));
    let with_ui = match ui {
        Ui::None => api,
        Ui::Dir(dir) => api.fallback_service(tower_http::services::ServeDir::new(dir)),
        Ui::Embedded([]) => api.fallback(|uri: Uri| async move {
            if uri.path() == "/" {
                Html(ui::MISSING_PAGE).into_response()
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        }),
        Ui::Embedded(assets) => {
            api.fallback(move |uri: Uri| async move { ui::embedded(assets, &uri) })
        }
    };
    (
        with_ui.layer(axum::middleware::from_fn_with_state(policy, protect)),
        hub,
    )
}

/// Router mit den Regeln der Vorgabe: nur die Namen der Loopback-Adresse mit dem
/// Standardport, kein Zugangsschlüssel.
pub fn router(app: App, static_dir: Option<PathBuf>) -> Router {
    serve_router(app, static_dir.into(), AccessPolicy::new(8787, &[], None))
}
