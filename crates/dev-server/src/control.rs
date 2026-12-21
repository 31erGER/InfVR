//! Steuerschnittstelle über HTTP (CTL-001 bis CTL-003; Spec v1.11 §2, E-013).
//!
//! Jede Adresse ruft einen Befehl des Dienstes über [`App::dispatch`] auf – denselben, den
//! die Oberfläche über `/api/rpc` aufruft (CTL-001/AK2). Antworten sind JSON mit festen
//! Feldnamen; ihre Typen entstehen wie alle Schnittstellentypen aus den Rust-Typen
//! (CTL-001/AK3). Fehler haben die Form des Modell-Endpunkts (GW-008, CTL-001/AK4).
//!
//! Ströme sind Server-Sent Events (CTL-002): je Strom eine laufende Kennung und ein
//! begrenzter Speicher. Wer mit `Last-Event-ID` wiederkommt, erhält, was der Speicher noch
//! hält; was fehlt, meldet das Ereignis `luecke`. Ein langsamer Client hält niemanden auf.
//!
//! Der Schutz des Server-Modus (DIST-015) liegt als Schicht über allen Adressen; diese Datei
//! kennt ihn nicht (CTL-003).

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, Weak};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use infvr_core::analytics::{AnalyticsRange, AnalyticsSummary};
use infvr_core::recommend::{DownloadJob, DownloadState, Recommendations};
use infvr_core::state::ServerState;
use infvr_core::telemetry::Telemetry;
use infvr_core::throughput::Throughput;
use infvr_daemon::app::App;
use infvr_daemon::protocol::{
    ControlEvent, DownloadConfirm, ErrorKind, Event, GatewayStatus, GatewayTarget, PresetList,
    RemoteError, Snapshot, TemplateList,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

/// Ereignisse je Strom im Speicher (RES-001)
pub const RING: usize = 512;
/// Größe der Ereignisse je Strom im Speicher (RES-001/AK4): Ein Bündel der Ausgabe kann viele
/// Zeilen tragen, die Zahl allein begrenzt den Speicher deshalb nicht. Das neueste Ereignis
/// bleibt auch dann, wenn es allein größer ist.
pub const RING_BYTES: usize = 1 << 20;
/// Puffer zwischen Speicher und Clients; wer weiter zurückliegt, holt aus dem Speicher nach
const CHANNEL: usize = 256;

/// Eine Adresse der Steuerschnittstelle. Die Tabelle [`ROUTES`] ist die Quelle für den
/// Router-Test (CTL-003/AK3) und die erzeugte Beschreibung in `docs/` (CTL-001/AK3).
#[derive(Debug, Clone, Copy)]
pub struct Route {
    pub method: &'static str,
    /// Adresse; `{id}` steht für einen Teil des Pfads
    pub path: &'static str,
    pub effect: &'static str,
    /// Befehl(e) des Dienstes
    pub command: &'static str,
    /// Typ der Antwort (Datei unter `frontend/src/lib/generated`), bei Strömen die Ereignisse
    pub answer: &'static str,
    /// Körper der Anfrage
    pub body: &'static str,
}

/// Alle Adressen nach Spec v1.11 §2 (CTL-001/AK1).
pub const ROUTES: &[Route] = &[
    Route {
        method: "GET",
        path: "/api/status",
        effect: "Zustand des Servers, Ziel des festen Modellnamens, offene Anfragen, laufende Downloads",
        command: "status, gateway.target, gateway.status, downloads.list",
        answer: "ControlStatus",
        body: "",
    },
    Route {
        method: "POST",
        path: "/api/switch",
        effect: "Ziel setzen und dorthin wechseln; `preset` ist Kennung oder genauer Name",
        command: "gateway.set_target mit start: true",
        answer: "GatewayTarget",
        body: r#"{ "preset": "…" }"#,
    },
    Route {
        method: "GET",
        path: "/api/profiles",
        effect: "Templates mit Engine, Modell, Modellnamen und Regelsatz; dazu die Standard-Templates je Modell und ihre Vorlagen",
        command: "presets.list, templates.list",
        answer: "ControlProfiles",
        body: "",
    },
    Route {
        method: "GET",
        path: "/api/recommendations",
        effect: "Empfehlungsliste mit Zuständen",
        command: "recommendations.list",
        answer: "Recommendations",
        body: "",
    },
    Route {
        method: "POST",
        path: "/api/downloads",
        effect: "ohne `confirm` Rückfrage (Quelle, Größe, Ziel, freier Platz), mit `confirm: true` Auftrag anlegen",
        command: "downloads.start",
        answer: "DownloadStart",
        body: r#"{ "entry": "…", "confirm": true }"#,
    },
    Route {
        method: "DELETE",
        path: "/api/downloads/{id}",
        effect: "Auftrag abbrechen",
        command: "downloads.cancel",
        answer: "DownloadCancel",
        body: "",
    },
    Route {
        method: "GET",
        path: "/api/downloads/stream",
        effect: "Fortschritt der Downloads als Server-Sent Events",
        command: "Ereignis download",
        answer: "download: DownloadJob; luecke: StreamGap",
        body: "",
    },
    Route {
        method: "GET",
        path: "/api/logs/stream",
        effect: "Terminalausgabe der Engine als Server-Sent Events",
        command: "Ereignis output",
        answer: "output: LogLine; luecke: StreamGap",
        body: "",
    },
    Route {
        method: "GET",
        path: "/api/events/stream",
        effect: "Ereignisse der Leitplanken und Wächter als Server-Sent Events",
        command: "Ereignis control",
        answer: "guard, stall: ControlEvent; luecke: StreamGap",
        body: "",
    },
    Route {
        method: "GET",
        path: "/api/metrics",
        effect: "Telemetrie der GPUs, Zustand des Servers, offene Anfragen, Durchsatz",
        command: "telemetry.read, status, gateway.status, server.throughput",
        answer: "ControlMetrics",
        body: "",
    },
    Route {
        method: "GET",
        path: "/api/analytics",
        effect: "Lokale Nutzungs-, Leistungs-, Zuverlässigkeits- und Energie-Statistik (`?range=24h|7d|30d|90d|all&model=…`)",
        command: "analytics.summary",
        answer: "AnalyticsSummary",
        body: "",
    },
];

// --- Antworttypen --------------------------------------------------------------------------

/// Antwort von `GET /api/status`.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ControlStatus {
    pub server: Snapshot,
    pub target: GatewayTarget,
    /// laufende und wartende Anfragen am Modell-Endpunkt
    pub open_requests: u32,
    /// laufende und wartende Downloads
    pub downloads: Vec<DownloadJob>,
}

/// Antwort von `GET /api/profiles`.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ControlProfiles {
    pub presets: PresetList,
    pub templates: TemplateList,
}

/// Antwort von `GET /api/metrics`.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ControlMetrics {
    pub telemetry: Telemetry,
    pub state: ServerState,
    pub open_requests: u32,
    /// Tokens je Sekunde, soweit die Engine sie meldet (UI-008/AK4)
    pub throughput: Throughput,
}

/// Antwort von `POST /api/downloads`: Rückfrage oder angelegter Auftrag.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[serde(untagged)]
#[ts(export)]
pub enum DownloadStart {
    Confirm { confirm: DownloadConfirm },
    Job(DownloadJob),
}

/// Antwort von `DELETE /api/downloads/{id}`: abgebrochen, bevor er begann, oder das
/// Beenden des Werkzeugs ist angestoßen.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[serde(untagged)]
#[ts(export)]
pub enum DownloadCancel {
    Cancelling { cancelling: String },
    Job(Box<DownloadJob>),
}

/// Zeile der Terminalausgabe im Strom `/api/logs/stream`.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct LogLine {
    pub text: String,
}

/// Ereignis `luecke`: was der Strom nicht mehr liefern kann (CTL-002/AK3).
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct StreamGap {
    /// erste fehlende Kennung; fehlt, wenn Ereignisse verloren gingen, bevor sie eine hatten
    pub from: Option<u64>,
    /// letzte fehlende Kennung
    pub to: Option<u64>,
    /// Zahl verlorener Ereignisse; ohne Kennungen eine obere Grenze über alle Ströme
    pub lost: u64,
}

/// Fehler nach GW-008 (CTL-001/AK4).
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ControlError {
    pub error: ControlErrorBody,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ControlErrorBody {
    pub message: String,
    /// `invalid_request_error` bei Fehlern der Anfrage, sonst `server_error`
    #[serde(rename = "type")]
    pub kind: String,
    pub param: Option<String>,
    pub code: String,
}

fn error(status: StatusCode, code: &str, message: impl Into<String>) -> Response {
    let kind = if status.is_client_error() {
        "invalid_request_error"
    } else {
        "server_error"
    };
    let body = ControlError {
        error: ControlErrorBody {
            message: message.into(),
            kind: kind.into(),
            param: None,
            code: code.into(),
        },
    };
    (status, axum::Json(body)).into_response()
}

fn remote_error(e: RemoteError) -> Response {
    let (status, code) = match e.kind {
        ErrorKind::BadRequest | ErrorKind::VersionMismatch | ErrorKind::NotGreeted => {
            (StatusCode::BAD_REQUEST, "bad_request")
        }
        ErrorKind::NotAllowed => (StatusCode::CONFLICT, "not_allowed"),
        ErrorKind::Spawn => (StatusCode::INTERNAL_SERVER_ERROR, "spawn_failed"),
        ErrorKind::Io => (StatusCode::INTERNAL_SERVER_ERROR, "io_error"),
    };
    error(status, code, e.message)
}

fn ok<T: Serialize>(value: &T) -> Response {
    (StatusCode::OK, axum::Json(value)).into_response()
}

#[derive(Clone)]
struct Ctl {
    app: App,
    hub: Arc<StreamHub>,
}

impl Ctl {
    /// Befehl des Dienstes, Antwort in ihrem Typ
    async fn call<T: DeserializeOwned>(&self, method: &str, p: Value) -> Result<T, Response> {
        let v = self.app.dispatch(method, p).await.map_err(remote_error)?;
        serde_json::from_value(v).map_err(|e| {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_answer",
                format!("Antwort von {method} unerwartet: {e}"),
            )
        })
    }

    async fn open_requests(&self) -> Result<u32, Response> {
        let g: GatewayStatus = self.call("gateway.status", Value::Null).await?;
        Ok(g.running.saturating_add(g.waiting))
    }
}

fn either(r: Result<Response, Response>) -> Response {
    r.unwrap_or_else(|e| e)
}

/// Körper einer ändernden Anfrage: nur `application/json` (CTL-003/AK2).
fn json_body<T: DeserializeOwned>(headers: &HeaderMap, body: &Bytes) -> Result<T, Response> {
    let json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
            "Körper nur als application/json",
        ));
    }
    serde_json::from_slice(body).map_err(|e| {
        error(
            StatusCode::BAD_REQUEST,
            "bad_request",
            format!("Körper nicht lesbar: {e}"),
        )
    })
}

// --- Adressen ------------------------------------------------------------------------------

async fn status(State(c): State<Ctl>) -> Response {
    either(
        async {
            let server: Snapshot = c.call("status", Value::Null).await?;
            let target: GatewayTarget = c.call("gateway.target", Value::Null).await?;
            let open_requests = c.open_requests().await?;
            let downloads: Vec<DownloadJob> = c.call("downloads.list", Value::Null).await?;
            let downloads = downloads
                .into_iter()
                .filter(|j| matches!(j.state, DownloadState::Queued | DownloadState::Running))
                .collect();
            Ok(ok(&ControlStatus {
                server,
                target,
                open_requests,
                downloads,
            }))
        }
        .await,
    )
}

#[derive(Deserialize)]
struct SwitchBody {
    preset: String,
}

/// Kennung eines Presets aus Kennung oder genauem Namen.
async fn preset_id(c: &Ctl, word: &str) -> Result<String, Response> {
    if uuid_like(word) {
        return Ok(word.to_string());
    }
    let list: PresetList = c.call("presets.list", Value::Null).await?;
    let mut found: Vec<String> = list
        .groups
        .iter()
        .flat_map(|g| g.presets.iter())
        .filter(|p| p.name == word)
        .map(|p| p.id.to_string())
        .collect();
    // CMD-010: ein Standard-Template, wenn kein eigenes so heißt
    if found.is_empty() {
        found = list
            .standards
            .iter()
            .filter(|s| s.preset.name == word)
            .map(|s| s.preset.id.to_string())
            .collect();
    }
    match found.as_slice() {
        [id] => Ok(id.clone()),
        [] => Err(error(
            StatusCode::NOT_FOUND,
            "preset_not_found",
            format!("kein Template mit dem Namen „{word}“"),
        )),
        _ => Err(error(
            StatusCode::CONFLICT,
            "preset_ambiguous",
            format!("mehrere Templates heißen „{word}“; bitte die Kennung angeben"),
        )),
    }
}

fn uuid_like(word: &str) -> bool {
    word.len() == 36
        && word.chars().enumerate().all(|(i, ch)| {
            matches!(i, 8 | 13 | 18 | 23) == (ch == '-') && (ch == '-' || ch.is_ascii_hexdigit())
        })
}

async fn switch(State(c): State<Ctl>, headers: HeaderMap, body: Bytes) -> Response {
    either(
        async {
            let SwitchBody { preset } = json_body(&headers, &body)?;
            let id = preset_id(&c, &preset).await?;
            let target: GatewayTarget = c
                .call(
                    "gateway.set_target",
                    json!({ "preset_id": id, "start": true }),
                )
                .await?;
            Ok(ok(&target))
        }
        .await,
    )
}

async fn profiles(State(c): State<Ctl>) -> Response {
    either(
        async {
            let presets: PresetList = c.call("presets.list", Value::Null).await?;
            let templates: TemplateList = c.call("templates.list", Value::Null).await?;
            Ok(ok(&ControlProfiles { presets, templates }))
        }
        .await,
    )
}

async fn recommendations(State(c): State<Ctl>) -> Response {
    either(
        async {
            let r: Recommendations = c.call("recommendations.list", Value::Null).await?;
            Ok(ok(&r))
        }
        .await,
    )
}

#[derive(Deserialize)]
struct DownloadBody {
    entry: String,
    #[serde(default)]
    confirm: bool,
}

async fn download_start(State(c): State<Ctl>, headers: HeaderMap, body: Bytes) -> Response {
    either(
        async {
            let DownloadBody { entry, confirm } = json_body(&headers, &body)?;
            let r: DownloadStart = c
                .call(
                    "downloads.start",
                    json!({ "entry": entry, "confirm": confirm }),
                )
                .await?;
            let status = match r {
                DownloadStart::Job(_) => StatusCode::CREATED,
                DownloadStart::Confirm { .. } => StatusCode::OK,
            };
            Ok((status, axum::Json(r)).into_response())
        }
        .await,
    )
}

async fn download_cancel(State(c): State<Ctl>, Path(id): Path<String>) -> Response {
    either(
        async {
            let r: DownloadCancel = c.call("downloads.cancel", json!({ "id": id })).await?;
            Ok(ok(&r))
        }
        .await,
    )
}

async fn metrics(State(c): State<Ctl>) -> Response {
    either(
        async {
            let telemetry: Telemetry = c.call("telemetry.read", Value::Null).await?;
            let server: Snapshot = c.call("status", Value::Null).await?;
            let open_requests = c.open_requests().await?;
            let throughput: Throughput = c.call("server.throughput", Value::Null).await?;
            Ok(ok(&ControlMetrics {
                telemetry,
                state: server.state,
                open_requests,
                throughput,
            }))
        }
        .await,
    )
}

#[derive(Debug, Default, Deserialize)]
struct AnalyticsQuery {
    range: Option<String>,
    model: Option<String>,
}

async fn analytics(State(c): State<Ctl>, Query(q): Query<AnalyticsQuery>) -> Response {
    let range = match q.range.as_deref() {
        None | Some("") => AnalyticsRange::Days7,
        Some(raw) => match AnalyticsRange::parse(raw) {
            Some(r) => r,
            None => {
                return error(
                    StatusCode::BAD_REQUEST,
                    "bad_request",
                    format!("Unbekannter Zeitraum {raw:?}; erlaubt: 24h, 7d, 30d, 90d, all"),
                );
            }
        },
    };
    either(
        async {
            let summary: AnalyticsSummary = c
                .call(
                    "analytics.summary",
                    json!({ "range": range, "model": q.model }),
                )
                .await?;
            Ok(ok(&summary))
        }
        .await,
    )
}

// --- Ströme --------------------------------------------------------------------------------

/// Strom der Steuerschnittstelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Downloads,
    Logs,
    Events,
}

impl Channel {
    fn index(self) -> usize {
        match self {
            Channel::Downloads => 0,
            Channel::Logs => 1,
            Channel::Events => 2,
        }
    }
}

/// Ein Ereignis eines Stroms mit seiner Kennung.
#[derive(Debug)]
pub struct Item {
    channel: Channel,
    id: u64,
    kind: &'static str,
    data: String,
}

#[derive(Default)]
struct HubState {
    /// letzte vergebene Kennung je Strom
    last: [u64; 3],
    rings: [VecDeque<Arc<Item>>; 3],
    /// Größe der gehaltenen Ereignisse je Strom
    bytes: [usize; 3],
    started: bool,
}

/// Verteilt die Ereignisse des Dienstes auf die Ströme und hält je Strom die letzten
/// [`RING`] Ereignisse, zusammen höchstens [`RING_BYTES`] (CTL-002/AK2, RES-001/AK4).
pub struct StreamHub {
    state: Mutex<HubState>,
    tx: broadcast::Sender<Arc<Item>>,
}

/// Was ein Client beim Verbinden erhält: Lücke, nachzuholende Ereignisse, letzte Kennung.
type Backlog = (Option<StreamGap>, Vec<Arc<Item>>, u64);

impl StreamHub {
    pub fn new() -> Arc<StreamHub> {
        let (tx, _) = broadcast::channel(CHANNEL);
        Arc::new(StreamHub {
            state: Mutex::new(HubState::default()),
            tx,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HubState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Verbundene Clients der Ströme (für Tests von CTL-002/AK4)
    pub fn clients(&self) -> usize {
        self.tx.receiver_count()
    }

    /// Zahl und Größe der gehaltenen Ereignisse eines Stroms (für Tests von RES-001/AK4)
    pub fn retained(&self, channel: Channel) -> (usize, usize) {
        let s = self.lock();
        let i = channel.index();
        (
            s.rings.get(i).map_or(0, VecDeque::len),
            s.bytes.get(i).copied().unwrap_or(0),
        )
    }

    /// Beginnt, die Ereignisse des Dienstes zu verteilen; nur einmal, nur in einer Laufzeit.
    pub fn start(self: &Arc<Self>, app: &App) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        {
            let mut s = self.lock();
            if std::mem::replace(&mut s.started, true) {
                return;
            }
        }
        let (_, rx) = app.supervisor().attach();
        tokio::spawn(pump(Arc::downgrade(self), rx));
    }

    /// Nimmt ein Ereignis in den Speicher und reicht es an die Clients.
    pub fn push(&self, channel: Channel, kind: &'static str, data: String) {
        let item = {
            let mut s = self.lock();
            let i = channel.index();
            let id = s.last.get(i).copied().unwrap_or(0) + 1;
            if let Some(l) = s.last.get_mut(i) {
                *l = id;
            }
            let item = Arc::new(Item {
                channel,
                id,
                kind,
                data,
            });
            let HubState { rings, bytes, .. } = &mut *s;
            if let (Some(ring), Some(size)) = (rings.get_mut(i), bytes.get_mut(i)) {
                *size += item.data.len();
                ring.push_back(item.clone());
                while ring.len() > RING || (*size > RING_BYTES && ring.len() > 1) {
                    if let Some(old) = ring.pop_front() {
                        *size = size.saturating_sub(old.data.len());
                    }
                }
            }
            item
        };
        // ohne Clients geht das Ereignis nur in den Speicher
        let _ = self.tx.send(item);
    }

    /// Ereignisse nach der Kennung `after`; ohne Angabe nichts, nur die letzte Kennung.
    fn since(&self, channel: Channel, after: Option<u64>) -> Backlog {
        let s = self.lock();
        let i = channel.index();
        let last = s.last.get(i).copied().unwrap_or(0);
        let Some(after) = after.filter(|a| *a < last) else {
            return (None, Vec::new(), last);
        };
        let empty = VecDeque::new();
        let ring = s.rings.get(i).unwrap_or(&empty);
        let oldest = ring.front().map_or(last + 1, |it| it.id);
        let gap = (after + 1 < oldest).then(|| StreamGap {
            from: Some(after + 1),
            to: Some(oldest - 1),
            lost: oldest - 1 - after,
        });
        let items = ring.iter().filter(|it| it.id > after).cloned().collect();
        (gap, items, last)
    }
}

async fn pump(hub: Weak<StreamHub>, mut rx: broadcast::Receiver<Event>) {
    loop {
        let event = rx.recv().await;
        let Some(hub) = hub.upgrade() else {
            return;
        };
        match event {
            Ok(Event::Download { job }) => {
                if let Ok(data) = serde_json::to_string(&job) {
                    hub.push(Channel::Downloads, "download", data);
                }
            }
            Ok(Event::Output { text }) => {
                if let Ok(data) = serde_json::to_string(&LogLine { text }) {
                    hub.push(Channel::Logs, "output", data);
                }
            }
            Ok(Event::Control { event }) => {
                let kind = match *event {
                    ControlEvent::Guard { .. } => "guard",
                    ControlEvent::Stall { .. } => "stall",
                };
                if let Ok(data) = serde_json::to_string(&event) {
                    hub.push(Channel::Events, kind, data);
                }
            }
            Ok(_) => {}
            // Der Verteiler selbst kam nicht nach: jeder Strom meldet die Lücke
            Err(RecvError::Lagged(n)) => {
                for ch in [Channel::Downloads, Channel::Logs, Channel::Events] {
                    let gap = StreamGap {
                        from: None,
                        to: None,
                        lost: n,
                    };
                    hub.push(
                        ch,
                        "luecke",
                        serde_json::to_string(&gap).unwrap_or_default(),
                    );
                }
            }
            Err(RecvError::Closed) => return,
        }
    }
}

fn sse(item: &Item) -> SseEvent {
    SseEvent::default()
        .id(item.id.to_string())
        .event(item.kind)
        .data(item.data.clone())
}

fn gap_event(gap: &StreamGap) -> SseEvent {
    SseEvent::default()
        .event("luecke")
        .data(serde_json::to_string(gap).unwrap_or_default())
}

struct ClientState {
    hub: Arc<StreamHub>,
    rx: broadcast::Receiver<Arc<Item>>,
    pending: VecDeque<SseEvent>,
    last_sent: u64,
    channel: Channel,
}

impl ClientState {
    fn catch_up(&mut self) {
        let (gap, items, last) = self.hub.since(self.channel, Some(self.last_sent));
        if let Some(g) = gap {
            self.pending.push_back(gap_event(&g));
        }
        for it in &items {
            self.pending.push_back(sse(it));
        }
        self.last_sent = items.last().map_or(last.max(self.last_sent), |it| it.id);
    }
}

/// Strom eines Clients: zuerst Nachzuholendes, dann laufend. Endet die Verbindung, wird der
/// Strom verworfen und mit ihm der Empfänger (CTL-002/AK4).
fn client_stream(
    hub: Arc<StreamHub>,
    channel: Channel,
    last_event_id: Option<u64>,
) -> impl futures_util::Stream<Item = Result<SseEvent, Infallible>> {
    // erst empfangen, dann den Speicher lesen: so geht nichts dazwischen verloren
    let rx = hub.tx.subscribe();
    let (gap, items, last) = hub.since(channel, last_event_id);
    let mut pending: VecDeque<SseEvent> = gap.iter().map(gap_event).collect();
    pending.extend(items.iter().map(|it| sse(it)));
    let last_sent = items.last().map_or(last, |it| it.id);
    let state = ClientState {
        hub,
        rx,
        pending,
        last_sent,
        channel,
    };
    futures_util::stream::unfold(state, |mut s| async move {
        loop {
            if let Some(ev) = s.pending.pop_front() {
                return Some((Ok(ev), s));
            }
            match s.rx.recv().await {
                Ok(item) if item.channel == s.channel && item.id > s.last_sent => {
                    s.last_sent = item.id;
                    let ev = sse(&item);
                    return Some((Ok(ev), s));
                }
                Ok(_) => {}
                // CTL-002/AK3: zu langsam – aus dem Speicher nachholen, Rest als Lücke
                Err(RecvError::Lagged(_)) => s.catch_up(),
                Err(RecvError::Closed) => return None,
            }
        }
    })
}

fn last_event_id(headers: &HeaderMap) -> Option<u64> {
    headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok())
}

fn stream_response(c: &Ctl, channel: Channel, headers: &HeaderMap) -> Response {
    c.hub.start(&c.app);
    let stream = client_stream(c.hub.clone(), channel, last_event_id(headers));
    let mut response = Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response();
    // Zwischenspeicher von Vermittlern abschalten, damit Ereignisse sofort ankommen
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
}

async fn downloads_stream(State(c): State<Ctl>, headers: HeaderMap) -> Response {
    stream_response(&c, Channel::Downloads, &headers)
}

async fn logs_stream(State(c): State<Ctl>, headers: HeaderMap) -> Response {
    stream_response(&c, Channel::Logs, &headers)
}

async fn events_stream(State(c): State<Ctl>, headers: HeaderMap) -> Response {
    stream_response(&c, Channel::Events, &headers)
}

/// Adressen der Steuerschnittstelle; der Aufrufer legt den Schutz darüber.
pub fn routes(app: App, hub: Arc<StreamHub>) -> Router {
    hub.start(&app);
    Router::new()
        .route("/api/status", get(status))
        .route("/api/switch", post(switch))
        .route("/api/profiles", get(profiles))
        .route("/api/recommendations", get(recommendations))
        .route("/api/downloads", post(download_start))
        .route("/api/downloads/{id}", delete(download_cancel))
        .route("/api/downloads/stream", get(downloads_stream))
        .route("/api/logs/stream", get(logs_stream))
        .route("/api/events/stream", get(events_stream))
        .route("/api/metrics", get(metrics))
        .route("/api/analytics", get(analytics))
        .with_state(Ctl { app, hub })
}

/// Beschreibung der Adressen als Markdown für `docs/steuerschnittstelle.md` (CTL-001/AK3).
pub fn describe() -> String {
    let mut out = String::from(
        "# Steuerschnittstelle über HTTP\n\n\
         Erzeugt aus `crates/dev-server/src/control.rs` (Tabelle `ROUTES`) bei jedem `cargo test`; nicht von Hand ändern.\n\n\
         Benannte Adressen am Port des Server-Modus (`infvr-server`), jede eine Abbildung auf einen Befehl des Dienstes. \
         Es gilt derselbe Schutz wie für den Server-Modus: Prüfung von `Host` und `Origin`, Zugangsschlüssel als `Authorization: Bearer …` oder Sitzung. \
         Ändernde Adressen nehmen nur `Content-Type: application/json` an. \
         Fehler: Statuscode und `{ \"error\": { \"message\", \"type\", \"param\", \"code\" } }` (`ControlError`).\n\n\
         Ströme sind Server-Sent Events mit `id` je Ereignis. Mit `Last-Event-ID` liefert der Strom nach, was der Speicher noch hält (je Strom die letzten 512 Ereignisse, zusammen höchstens 1 MiB); \
         was fehlt, meldet das Ereignis `luecke` mit den fehlenden Kennungen (`StreamGap`).\n\n\
         Die Typen der Antworten stehen unter `frontend/src/lib/generated/`.\n\n\
         | Methode | Adresse | Körper | Wirkung | Befehl des Dienstes | Antwort |\n\
         |---|---|---|---|---|---|\n",
    );
    for r in ROUTES {
        let body = if r.body.is_empty() {
            "–".to_string()
        } else {
            format!("`{}`", r.body)
        };
        out.push_str(&format!(
            "| {} | `{}` | {} | {} | {} | `{}` |\n",
            r.method, r.path, body, r.effect, r.command, r.answer
        ));
    }
    out
}
