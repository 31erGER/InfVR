//! Entwicklungsserver (DEV-001): dieselbe Anwendungslogik wie der Hintergrunddienst
//! (DEV-002/AK1), erreichbar über HTTP und WebSocket, damit die Oberfläche in einem
//! beliebigen Browser läuft. Nur für die Entwicklung; die ausgelieferte App öffnet keinen
//! Netzwerkport (DIST-005/AK3).
//!
//! - `POST /api/rpc` mit `{"method": …, "params": …}` → `{"Ok": …}` bzw. `{"Err": …}`
//! - `GET /api/events` (WebSocket): zuerst der vollständige Stand (`resync`), danach jedes
//!   Ereignis wie beim Dienst
//! - alles andere: statische Dateien der gebauten Oberfläche, falls angegeben

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use infvr_daemon::app::App;
use infvr_daemon::protocol::{Event, PROTOCOL, RemoteError, VERSION};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

/// Standardadresse: nur Loopback (DEV-001/AK2).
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

async fn events(State(app): State<App>, ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(move |socket| forward(socket, app))
}

/// Leitet Ereignisse weiter; ein zu langsamer Browser erhält den vollständigen Stand
/// (RES-002/AK2). Schließen des Tabs entspricht dem Schließen der Oberfläche.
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

/// Router mit API und optional den statischen Dateien der Oberfläche.
pub fn router(app: App, static_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/api/hello", get(hello))
        .route("/api/rpc", post(rpc))
        .route("/api/events", get(events))
        .with_state(app);
    match static_dir {
        Some(dir) => api.fallback_service(tower_http::services::ServeDir::new(dir)),
        None => api,
    }
}
