//! Modell-Endpunkt: der Vermittler im Dienst (Spec v1.6, GW-001 bis GW-014).
//!
//! Nimmt OpenAI-kompatible Anfragen an der Loopback-Adresse an (im Container an der
//! Adresse des Server-Modus, veröffentlicht nur an der Loopback-Adresse des Rechners), liest
//! aus dem Körper nur das Feld `model`, lässt die Steuerung aus `infvr_core::gateway` über
//! Wechsel entscheiden und reicht Anfrage wie Antwort unverändert an die laufende Engine
//! weiter. Inhalte werden weder gespeichert noch protokolliert (GW-014/AK1).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::convert::Infallible;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::combinators::UnsyncBoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::{Body, Frame, Incoming};
use hyper::header::{
    ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN,
    ACCESS_CONTROL_MAX_AGE, ACCESS_CONTROL_REQUEST_HEADERS, ACCESS_CONTROL_REQUEST_METHOD,
    AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, HOST, HeaderMap, HeaderValue, ORIGIN, RETRY_AFTER,
    TRANSFER_ENCODING, USER_AGENT, VARY,
};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use infvr_adapters::files::now_rfc3339;
use infvr_core::analytics::{
    MAX_NON_STREAM_SNIFF_BYTES, RequestOutcome, RequestRecord, SseUsageSniffer, SwitchEventRecord,
    classify_request_kind, client_from_headers, compute_tokens_per_s, count_tools,
    extract_reasoning_effort, extract_usage_json, inject_stream_include_usage,
};
use infvr_core::app_settings::AppSettings;
use infvr_core::gateway::access::{AccessRules, RequestMeta};
use infvr_core::gateway::{
    Action, FixedConflict, FixedNames, ModelField, ModelName, ModelNames, NameConflict, Observed,
    Rejection, Resolution, Route, SchedConfig, Scheduler, StopReason, fill_names,
    fixed_name_conflicts, is_listed, name_conflicts, preset_names, read_model, replace_model,
    resolve_name, routes,
};
use infvr_core::guardrail::{Effect, EffectKind, OnTrigger};
use infvr_core::preset::ServerPreset;
use infvr_core::stall::{Need, StallConfig, StallReport, StallWatch, busiest};
use infvr_core::state::ServerState;
use infvr_core::stream_watch::{StreamWatch, Trigger};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, oneshot};
use tokio::task::JoinHandle;
use uuid::Uuid;

use super::{App, RemoteError, err};
use crate::protocol::{
    ControlEvent, ErrorKind, Event, GatewayState, GatewayStatus, GatewayTarget, PresetRef, RunInfo,
    SwitchRecord, SwitchResult,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Resp = Response<UnsyncBoxBody<Bytes, BoxError>>;

/// so viele Wechsel zeigt die Oberfläche (GW-012/AK2)
const HISTORY: usize = 20;
/// Ereignisse der Steuerungsebene im Speicher (Spec v1.9 §3.4)
const CONTROL_EVENTS: usize = 500;
/// Kopfzeile mit den wirksamen Regeln (GW-018/AK5)
const GUARD_HEADER: &str = "x-infvr-leitplanken";
/// Takt für Fristen
const TICK: Duration = Duration::from_millis(100);
/// Hinweis an wiederholende Clients (GW-008/AK4)
const RETRY_AFTER_S: &str = "5";

/// Zustand des Vermittlers; gehört der App.
pub(super) struct Gateway {
    sched: Mutex<Scheduler>,
    /// wartende Anfragen und ihr Bescheid
    waiting: Mutex<HashMap<u64, oneshot::Sender<Decision>>>,
    /// Abbruch weitergegebener Anfragen bei Stillstand (GW-022/AK4)
    aborts: Mutex<HashMap<u64, oneshot::Sender<AbortKind>>>,
    /// offene Anfragen an die Engine: Zeitpunkt des letzten Bytes (GW-022)
    open: Mutex<HashMap<u64, Arc<AtomicU64>>>,
    stall: Mutex<StallWatch>,
    /// eine Messung der Auslastung für den Stillstandswächter läuft
    stall_sampling: AtomicBool,
    next: AtomicU64,
    epoch: Instant,
    table: Mutex<Option<Arc<Table>>>,
    listening: tokio::sync::Mutex<Option<Listening>>,
    /// Adresse und Port, an denen gerade gelauscht wird
    bound: Mutex<Option<(IpAddr, u16)>>,
    error: Mutex<Option<String>>,
    history: Mutex<Vec<Record>>,
    /// zuletzt angefragter Name je Preset: Auslöser eines Wechsels
    asked: Mutex<HashMap<Uuid, String>>,
    host: Mutex<IpAddr>,
    /// erlaubte Namen und Zugangsschlüssel des Server-Modus (GW-015/AK1, AK4)
    access: Mutex<AccessRules>,
    last: Mutex<Option<GatewayStatus>>,
    /// Ereignisse der Steuerungsebene, älteste zuerst (GW-018/AK5)
    control: Mutex<std::collections::VecDeque<ControlEvent>>,
}

struct Listening {
    tasks: Vec<JoinHandle<()>>,
}

struct Record {
    shown: SwitchRecord,
    to: Uuid,
    began: Instant,
}

/// Namen am Endpunkt, aus allen Presets (Spec v1.12 §2)
#[derive(Default)]
pub(super) struct Table {
    routes: BTreeMap<String, Route>,
    /// Namen, die nur die Engine vorgibt und die mehrere Presets tragen (GW-003/AK7), mit den
    /// Modellnamen dieser Presets
    ambiguous: BTreeMap<String, Vec<String>>,
    /// Modellname je Preset (GW-003/AK1)
    model_names: BTreeMap<Uuid, String>,
    /// Namen je Preset (aller Presets, auch der Ziele des festen Namens, GW-016/AK8), der
    /// erste ist der der Engine
    names: BTreeMap<Uuid, Vec<String>>,
    titles: BTreeMap<Uuid, String>,
    /// Engine-Art je Preset für Statistik-Metadaten (STAT-001/AK1)
    engine_kinds: BTreeMap<Uuid, String>,
    /// Kontextlänge je Preset für `GET /v1/models` (GW-002/AK1)
    context_lengths: BTreeMap<Uuid, u64>,
    /// maximale Ausgabelänge je Preset für `GET /v1/models` (GW-002/AK1)
    max_output_tokens: BTreeMap<Uuid, u64>,
    /// Stand des Katalogs, aus dem die Namen der Standard-Presets stammen (CMD-010/AK5)
    revision: u64,
}

impl Table {
    /// Namen für `GET /v1/models` und die Oberfläche (GW-002/AK1)
    fn listed(&self) -> impl Iterator<Item = &str> {
        self.routes
            .keys()
            .map(String::as_str)
            .filter(|n| is_listed(n))
    }
}

enum Decision {
    Forward,
    Reject(Rejection),
}

/// Grund, eine weitergegebene Anfrage abzubrechen.
#[derive(Debug, Clone, Copy)]
enum AbortKind {
    /// Stillstand, der Server startet neu (GW-022/AK4)
    Stall,
}

impl AbortKind {
    /// Kennung und Meldung nach GW-008
    fn text(self) -> (&'static str, &'static str) {
        match self {
            AbortKind::Stall => ("engine_stalled", STALL_ABORT),
        }
    }
}

const STALL_ABORT: &str = "Abgebrochen wegen Stillstands: Die Engine hat seit der Frist keine Daten geliefert, die GPU war unbeschäftigt; der Modell-Endpunkt startet den Server neu.";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Gateway {
    pub(super) fn new() -> Gateway {
        Gateway {
            sched: Mutex::new(Scheduler::new(SchedConfig::from_settings(
                &infvr_core::app_settings::AppSettings::default(),
            ))),
            waiting: Mutex::new(HashMap::new()),
            aborts: Mutex::new(HashMap::new()),
            open: Mutex::new(HashMap::new()),
            stall: Mutex::new(StallWatch::new()),
            stall_sampling: AtomicBool::new(false),
            next: AtomicU64::new(1),
            epoch: Instant::now(),
            table: Mutex::new(None),
            listening: tokio::sync::Mutex::new(None),
            bound: Mutex::new(None),
            error: Mutex::new(None),
            history: Mutex::new(Vec::new()),
            asked: Mutex::new(HashMap::new()),
            host: Mutex::new(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            access: Mutex::new(AccessRules::default()),
            last: Mutex::new(None),
            control: Mutex::new(std::collections::VecDeque::new()),
        }
    }

    fn now(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

/// Beobachteter Zustand aus dem des Servers; `failure` ist der Grund eines vor dem Prozess
/// gescheiterten Starts (PROC-007, PROC-014).
fn observed(
    state: &ServerState,
    run: Option<&RunInfo>,
    failure: Option<String>,
) -> (Observed, Option<String>) {
    let preset = run
        .and_then(|r| r.preset_id.as_deref())
        .and_then(|p| p.parse::<Uuid>().ok());
    match state {
        ServerState::Idle => (Observed::Down, failure),
        ServerState::Crashed { last_error, .. } => (Observed::Down, Some(last_error.clone())),
        ServerState::Inspecting
        | ServerState::Downloading { .. }
        | ServerState::Starting { .. } => (
            Observed::Up {
                preset,
                ready: false,
            },
            None,
        ),
        ServerState::Ready { .. } => (
            Observed::Up {
                preset,
                ready: true,
            },
            None,
        ),
        ServerState::Stopping { .. } => (Observed::Stopping, None),
    }
}

/// Fehler in der Form der OpenAI-Schnittstelle (GW-008/AK5).
fn error_response(status: StatusCode, code: &str, message: &str, retry: bool) -> Resp {
    error_with_param(status, code, message, retry, None)
}

fn error_with_param(
    status: StatusCode,
    code: &str,
    message: &str,
    retry: bool,
    param: Option<&str>,
) -> Resp {
    let kind = if status.is_client_error() {
        "invalid_request_error"
    } else {
        "server_error"
    };
    let body = serde_json::json!({
        "error": { "message": message, "type": kind, "param": param, "code": code }
    })
    .to_string();
    let mut resp = Response::new(
        Full::new(Bytes::from(body))
            .map_err(|never| match never {})
            .boxed_unsync(),
    );
    *resp.status_mut() = status;
    resp.headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    if retry {
        resp.headers_mut()
            .insert(RETRY_AFTER, HeaderValue::from_static(RETRY_AFTER_S));
    }
    resp
}

/// Antwort auf die Vorabanfrage des Browsers für eine erlaubte Herkunft (GW-015/AK3);
/// `Access-Control-Allow-Origin` setzt der Aufrufer.
fn preflight(request: &HeaderMap) -> Resp {
    let mut resp = Response::new(
        Full::new(Bytes::new())
            .map_err(|never| match never {})
            .boxed_unsync(),
    );
    *resp.status_mut() = StatusCode::NO_CONTENT;
    let headers = resp.headers_mut();
    headers.insert(
        ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    if let Some(asked) = request.get(ACCESS_CONTROL_REQUEST_HEADERS) {
        headers.insert(ACCESS_CONTROL_ALLOW_HEADERS, asked.clone());
    }
    headers.insert(ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
    resp
}

fn json_response(value: &serde_json::Value) -> Resp {
    let mut resp = Response::new(
        Full::new(Bytes::from(value.to_string()))
            .map_err(|never| match never {})
            .boxed_unsync(),
    );
    resp.headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    resp
}

/// Abmeldung einer Anfrage beim Ende, auch wenn der Client vorher geht (GW-007/AK6).
struct Guard {
    app: App,
    id: u64,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let gw = &self.app.inner.gateway;
        lock(&gw.waiting).remove(&self.id);
        lock(&gw.aborts).remove(&self.id);
        lock(&gw.open).remove(&self.id);
        let acts = lock(&gw.sched).cancel(self.id, gw.now());
        self.app.gw_exec(acts);
    }
}

/// Passive Statistik-Erfassung für eine weitergeleitete Anfrage (`STAT-001/AK1`).
/// Speichert niemals Gesprächsinhalte oder Antworten (`GW-014`).
struct RequestTracker {
    app: App,
    at_ms: u64,
    forwarded: Instant,
    queue_wait_ms: u64,
    model_alias: String,
    preset_id: Option<String>,
    preset_name: String,
    engine_kind: String,
    path: String,
    client: Option<String>,
    request_kind: Option<String>,
    tool_count: Option<u32>,
    stream: bool,
    status: u16,
    reasoning_effort: Option<String>,
    ttft_ms: Option<u64>,
    expected_len: Option<u64>,
    bytes_received: u64,
    sse_sniffer: Option<SseUsageSniffer>,
    json_buf: Vec<u8>,
    json_overflow: bool,
    recorded: bool,
}

impl RequestTracker {
    fn on_data(&mut self, sse: bool, data: &[u8]) {
        self.bytes_received = self.bytes_received.saturating_add(data.len() as u64);
        if sse {
            if let Some(sniffer) = self.sse_sniffer.as_mut() {
                if sniffer.feed(data) && self.ttft_ms.is_none() {
                    self.ttft_ms = Some(
                        u64::try_from(self.forwarded.elapsed().as_millis()).unwrap_or(u64::MAX),
                    );
                }
            }
        } else {
            if !data.is_empty() && self.ttft_ms.is_none() {
                self.ttft_ms =
                    Some(u64::try_from(self.forwarded.elapsed().as_millis()).unwrap_or(u64::MAX));
            }
            if self.status < 300 && !self.json_overflow {
                if self.json_buf.len().saturating_add(data.len()) <= MAX_NON_STREAM_SNIFF_BYTES {
                    self.json_buf.extend_from_slice(data);
                } else {
                    self.json_buf.clear();
                    self.json_overflow = true;
                }
            }
        }
    }

    fn finish(&mut self, outcome: RequestOutcome) {
        if self.recorded {
            return;
        }
        self.recorded = true;
        let usage = if let Some(mut sniffer) = self.sse_sniffer.take() {
            sniffer.finish()
        } else if !self.json_overflow && !self.json_buf.is_empty() {
            extract_usage_json(&self.json_buf).unwrap_or_default()
        } else {
            Default::default()
        };
        let duration_ms = u64::try_from(self.forwarded.elapsed().as_millis()).unwrap_or(u64::MAX);
        let tokens_per_s = compute_tokens_per_s(
            usage.completion_tokens,
            duration_ms,
            self.ttft_ms,
            usage.tokens_per_s,
        );
        self.app.analytics_record_request(RequestRecord {
            at_ms: self.at_ms,
            model_alias: std::mem::take(&mut self.model_alias),
            preset_id: self.preset_id.take(),
            preset_name: std::mem::take(&mut self.preset_name),
            engine_kind: std::mem::take(&mut self.engine_kind),
            path: std::mem::take(&mut self.path),
            stream: self.stream,
            status: self.status,
            outcome,
            queue_wait_ms: self.queue_wait_ms,
            ttft_ms: self.ttft_ms,
            duration_ms,
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            cached_tokens: usage.cached_tokens,
            reasoning_tokens: usage.reasoning_tokens,
            draft_accepted: usage.draft_accepted,
            draft_proposed: usage.draft_proposed,
            draft_acceptance_rate: usage.draft_acceptance_rate,
            mean_acceptance_length: usage.mean_acceptance_length,
            client: self.client.take(),
            request_kind: self.request_kind.take(),
            tool_count: self.tool_count.take(),
            reasoning_effort: self.reasoning_effort.take(),
            tokens_per_s,
        });
    }
}

impl Drop for RequestTracker {
    fn drop(&mut self) {
        if !self.recorded {
            let complete = self
                .expected_len
                .is_some_and(|len| self.bytes_received >= len);
            let outcome = if complete {
                if self.status < 400 {
                    RequestOutcome::Ok
                } else {
                    RequestOutcome::Error
                }
            } else {
                RequestOutcome::Aborted
            };
            self.finish(outcome);
        }
    }
}

/// Antwortkörper der Engine, Stück für Stück weitergereicht (GW-007/AK2).
struct Relay {
    inner: Incoming,
    guard: Option<Guard>,
    abort: Option<oneshot::Receiver<AbortKind>>,
    sse: bool,
    ended: bool,
    conn: JoinHandle<()>,
    /// Zeitpunkt des letzten Bytes für den Stillstandswächter (GW-022)
    last_byte: Arc<AtomicU64>,
    epoch: Instant,
    /// Schleifenwächter des Regelsatzes (GW-021)
    watch: Option<Box<Watch>>,
    /// nach dem letzten weitergereichten Stück ohne Abschluss enden (`on_trigger = "abort"`)
    fail_next: bool,
    /// Passive Statistik-Erfassung (`STAT-001/AK1`)
    tracker: Option<Box<RequestTracker>>,
}

/// Schleifenwächter einer Antwort und die Meldung beim Auslösen.
struct Watch {
    watch: StreamWatch,
    report: Box<dyn FnOnce(&Trigger) + Send>,
}

const LOOP_ABORT: &str = "Abgebrochen vom Schleifenwächter: Die Antwort wiederholt sich oder ihr Denkanteil ist zu lang.";

impl Relay {
    /// Beendet den Strom nach dem auslösenden Ereignis (GW-021/AK1, AK2).
    fn cut(&mut self, trigger: Trigger, data: Bytes) -> Option<Result<Frame<Bytes>, BoxError>> {
        // Verbindung zur Engine schließen; die Anfrage gilt als beendet
        self.conn.abort();
        self.guard = None;
        if let Some(t) = self.tracker.as_mut() {
            t.finish(RequestOutcome::Aborted);
        }
        let watch = self.watch.take()?;
        (watch.report)(&trigger);
        let prefix = data.slice(..trigger.cut.min(data.len()));
        match watch.watch.guard().on_trigger {
            OnTrigger::Finish => {
                self.ended = true;
                let mut out = prefix.to_vec();
                out.extend_from_slice(&watch.watch.finish_events());
                Some(Ok(Frame::data(Bytes::from(out))))
            }
            OnTrigger::Abort if prefix.is_empty() => {
                self.ended = true;
                Some(Err(LOOP_ABORT.into()))
            }
            OnTrigger::Abort => {
                self.fail_next = true;
                Some(Ok(Frame::data(prefix)))
            }
        }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        // Verbindung zur Engine schließen: der Client ist gegangen oder die Antwort ist zu Ende
        self.conn.abort();
    }
}

impl Body for Relay {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        let this = self.get_mut();
        if this.ended {
            return Poll::Ready(None);
        }
        if this.fail_next {
            this.ended = true;
            return Poll::Ready(Some(Err(LOOP_ABORT.into())));
        }
        if let Some(rx) = this.abort.as_mut() {
            match Pin::new(rx).poll(cx) {
                Poll::Ready(Ok(kind)) => {
                    // GW-022/AK4: Stillstand, der Server startet neu
                    let (code, message) = kind.text();
                    this.abort = None;
                    this.ended = true;
                    this.guard = None;
                    this.conn.abort();
                    if let Some(t) = this.tracker.as_mut() {
                        t.finish(RequestOutcome::Aborted);
                    }
                    if this.sse {
                        let event = serde_json::json!({"error": {
                            "message": message, "type": "server_error", "param": null,
                            "code": code
                        }});
                        return Poll::Ready(Some(Ok(Frame::data(Bytes::from(format!(
                            "data: {event}\n\n"
                        ))))));
                    }
                    return Poll::Ready(Some(Err(message.into())));
                }
                Poll::Ready(Err(_)) => this.abort = None,
                Poll::Pending => {}
            }
        }
        match Pin::new(&mut this.inner).poll_frame(cx) {
            Poll::Ready(None) => {
                this.ended = true;
                this.guard = None;
                if let Some(t) = this.tracker.as_mut() {
                    let outcome = if t.status < 400 {
                        RequestOutcome::Ok
                    } else {
                        RequestOutcome::Error
                    };
                    t.finish(outcome);
                }
                Poll::Ready(None)
            }
            Poll::Ready(Some(Err(e))) => {
                this.guard = None;
                if let Some(t) = this.tracker.as_mut() {
                    t.finish(RequestOutcome::Error);
                }
                Poll::Ready(Some(Err(Box::new(e))))
            }
            Poll::Ready(Some(Ok(frame))) => {
                let now = u64::try_from(this.epoch.elapsed().as_millis()).unwrap_or(u64::MAX);
                this.last_byte.store(now, Ordering::Relaxed);
                if let Some(data) = frame.data_ref()
                    && let Some(t) = this.tracker.as_mut()
                {
                    t.on_data(this.sse, data);
                }
                if this.inner.is_end_stream() {
                    this.ended = true;
                    this.guard = None;
                    if let Some(t) = this.tracker.as_mut() {
                        let outcome = if t.status < 400 {
                            RequestOutcome::Ok
                        } else {
                            RequestOutcome::Error
                        };
                        t.finish(outcome);
                    }
                }
                // GW-021/AK3: weiterreichen wie bisher, daneben beobachten
                if this.sse
                    && let Some(w) = this.watch.as_mut()
                    && let Some(data) = frame.data_ref()
                    && let Some(trigger) = w.watch.feed(data)
                {
                    let data = data.clone();
                    return Poll::Ready(this.cut(trigger, data));
                }
                Poll::Ready(Some(Ok(frame)))
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

/// Liest den Körper bis zur Höchstgröße (GW-007/AK7); `None`, wenn er größer ist.
async fn read_body(mut body: Incoming, max: u64) -> Result<Option<Bytes>, hyper::Error> {
    let mut out = Vec::new();
    while let Some(frame) = body.frame().await {
        if let Ok(data) = frame?.into_data() {
            out.extend_from_slice(&data);
            if u64::try_from(out.len()).unwrap_or(u64::MAX) > max {
                return Ok(None);
            }
        }
    }
    Ok(Some(Bytes::from(out)))
}

/// Liest `stream: true` aus einem JSON-Anfragekörper ohne Inhalte zu speichern (`STAT-001/AK1`).
fn read_stream_flag(body: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(body) else {
        return false;
    };
    if !text.contains("stream") {
        return false;
    }
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("stream").and_then(serde_json::Value::as_bool))
        .unwrap_or(false)
}

/// Stellt die Anfrage an die Engine (nur an deren Adresse, GW-014/AK3).
async fn forward(
    endpoint: &str,
    mut parts: hyper::http::request::Parts,
    body: Bytes,
    original_len: usize,
) -> Result<(Response<Incoming>, JoinHandle<()>), BoxError> {
    let authority = endpoint
        .strip_prefix("http://")
        .unwrap_or(endpoint)
        .trim_end_matches('/');
    let stream = TcpStream::connect(authority).await?;
    stream.set_nodelay(true)?;
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
    let conn = tokio::spawn(async move {
        let _ = conn.await;
    });
    // Der Körper ist gesammelt: Länge statt Stückelung; sonst bleiben die Kopfzeilen gleich.
    let chunked = parts.headers.remove(TRANSFER_ENCODING).is_some();
    if chunked || parts.headers.contains_key(CONTENT_LENGTH) || original_len > 0 {
        parts
            .headers
            .insert(CONTENT_LENGTH, HeaderValue::from(body.len()));
    }
    let req = Request::from_parts(parts, Full::new(body));
    let resp = sender.send_request(req).await;
    match resp {
        Ok(r) => Ok((r, conn)),
        Err(e) => {
            conn.abort();
            Err(Box::new(e))
        }
    }
}

/// Pfad einer Unit des Benutzerdienstes von systemd.
fn user_unit_path(env: &dyn Fn(&str) -> Option<String>, file: &str) -> Option<PathBuf> {
    let base = env("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env("HOME").map(|h| Path::new(&h).join(".config")))?;
    Some(base.join("systemd/user").join(file))
}

/// Pfad der Unit für den Start mit der Anmeldung (GW-010/AK3).
pub fn autostart_unit_path(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    user_unit_path(env, "infvr-daemon.service")
}

/// Name der Unit des Server-Modus als Benutzerdienst (DIST-019/AK3).
pub const SERVER_UNIT: &str = "infvr-server.service";

/// Pfad der Unit des Server-Modus als Benutzerdienst (DIST-019/AK3).
pub fn server_unit_path(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    user_unit_path(env, SERVER_UNIT)
}

/// Unit, die den Server-Modus mit der Anmeldung startet (DIST-019/AK3, Spec v1.8 §3);
/// `args` sind die Schalter, mit denen er eingerichtet wurde.
pub fn server_unit(program: &Path, args: &[String]) -> String {
    let mut exec = systemd_quote(&program.display().to_string());
    for a in args {
        exec.push(' ');
        exec.push_str(&systemd_quote(a));
    }
    format!(
        "[Unit]\nDescription=InfVR im Server-Modus: Oberfläche und Modell-Endpunkt\n\n[Service]\nExecStart={exec}\nRestart=on-failure\n\n[Install]\nWantedBy=default.target\n"
    )
}

/// Dienstprogramm, das die Unit starten soll (GW-010/AK3). Aus einem AppImage heraus läuft
/// eine Kopie je Version (`infvr-daemon-<Version>`); daneben liegt der feste Verweis
/// `infvr-daemon` auf die zuletzt gestartete Version. Die Unit nennt den Verweis, damit nach
/// einem Update nicht weiter der alte Dienst startet.
pub fn autostart_daemon(exe: &Path) -> PathBuf {
    let versioned = exe
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("infvr-daemon-"));
    match exe.parent().map(|dir| dir.join("infvr-daemon")) {
        Some(stable) if versioned && stable.exists() => stable,
        _ => exe.to_path_buf(),
    }
}

/// Wort für `ExecStart` in Anführungszeichen; Leerzeichen, `"`, `\`, `%` und `$` bleiben
/// wörtlich (systemd.service, Abschnitt „Command lines“).
fn systemd_quote(word: &str) -> String {
    let mut out = String::from("\"");
    for c in word.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Unit des Benutzerdienstes von systemd, die den Dienst mit der Anmeldung startet
/// (GW-010/AK3, Spec v1.6 §7).
pub fn autostart_unit(daemon: &Path) -> String {
    format!(
        "[Unit]\nDescription=InfVR-Dienst mit Modell-Endpunkt\n\n[Service]\nExecStart={}\nRestart=on-failure\n\n[Install]\nWantedBy=default.target\n",
        systemd_quote(&daemon.display().to_string())
    )
}

impl App {
    fn gw(&self) -> &Gateway {
        &self.inner.gateway
    }

    /// Adresse, an der der Endpunkt lauscht; Vorgabe 127.0.0.1 (GW-001/AK2). Der Server-Modus
    /// im Container lauscht an seiner Adresse; veröffentlicht wird nur an 127.0.0.1.
    pub fn set_gateway_host(&self, host: IpAddr) {
        *lock(&self.gw().host) = host;
    }

    /// Übernimmt die erlaubten Namen und den Zugangsschlüssel des Server-Modus
    /// (GW-015/AK1, AK4). Ohne Aufruf gelten nur die Loopback-Namen und kein Schlüssel.
    pub fn set_gateway_access(&self, extra_hosts: Vec<String>, key: Option<String>) {
        let mut access = lock(&self.gw().access);
        access.extra_hosts = extra_hosts;
        access.key = key.filter(|k| !k.is_empty());
    }

    /// Hält der Endpunkt den Dienst am Leben (GW-010/AK1)?
    pub fn gateway_enabled(&self) -> bool {
        self.settings().gateway_enabled
    }

    /// Verwirft die Namen nach Änderungen an Presets oder Engines.
    pub(super) fn gw_invalidate(&self) {
        *lock(&self.gw().table) = None;
        // Gemerkte effektive Längen gehören zu den alten Preset-Einstellungen.
        if let Ok(mut cache) = self.inner.effective_contexts.lock() {
            cache.clear();
        }
        self.gw_publish();
    }

    /// Richtet den Endpunkt nach den Einstellungen ein: lauschen, Fristen (GW-001, GW-012/AK3).
    pub async fn apply_gateway(&self) {
        self.analytics_start_observer();
        let settings = self.settings();
        if settings.gateway_autostart {
            self.refresh_autostart_unit();
        }
        lock(&self.gw().sched).set_config(SchedConfig::from_settings(&settings));
        let host = *lock(&self.gw().host);
        let want = settings
            .gateway_enabled
            .then_some((host, settings.gateway_port));
        let mut listening = self.gw().listening.lock().await;
        let current = *lock(&self.gw().bound);
        if want != current || (want.is_some() && listening.is_none()) {
            if let Some(old) = listening.take() {
                for t in &old.tasks {
                    t.abort();
                }
                for t in old.tasks {
                    let _ = t.await;
                }
            }
            *lock(&self.gw().bound) = None;
            *lock(&self.gw().error) = None;
            if let Some((host, port)) = want {
                match TcpListener::bind((host, port)).await {
                    Ok(listener) => {
                        let app = self.clone();
                        let accept = tokio::spawn(async move { app.gw_accept(listener).await });
                        let app = self.clone();
                        let driver = tokio::spawn(async move { app.gw_drive().await });
                        *listening = Some(Listening {
                            tasks: vec![accept, driver],
                        });
                        *lock(&self.gw().bound) = Some((host, port));
                    }
                    Err(e) => {
                        // GW-001/AK5
                        let why = if e.kind() == std::io::ErrorKind::AddrInUse {
                            format!(
                                "Port {port} ist belegt; der Modell-Endpunkt bleibt aus. Anderen Port wählen oder das belegende Programm beenden."
                            )
                        } else {
                            format!("Port {port} ist nicht verfügbar: {e}")
                        };
                        *lock(&self.gw().error) = Some(why);
                    }
                }
            }
        }
        drop(listening);
        if want.is_some() {
            self.gw_table().await;
        }
        self.gw_publish();
    }

    /// Schreibt eine vorhandene Unit neu, wenn sie nicht mehr auf dieses Dienstprogramm zeigt,
    /// etwa weil eine ältere Version sie auf einen versionsgebundenen Pfad gesetzt hat
    /// (GW-010/AK3). Ohne Unit geschieht nichts; ein- und ausschalten bleibt beim Benutzer.
    fn refresh_autostart_unit(&self) {
        let env = |k: &str| std::env::var(k).ok();
        let Some(path) = autostart_unit_path(&env) else {
            return;
        };
        let Ok(old) = std::fs::read_to_string(&path) else {
            return;
        };
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let new = autostart_unit(&autostart_daemon(&exe));
        if old != new {
            let _ = std::fs::write(&path, new);
        }
    }

    /// Start mit der Anmeldung ein- oder ausschalten (GW-010/AK3).
    pub(super) fn apply_autostart(&self, enabled: bool) -> Result<(), RemoteError> {
        let env = |k: &str| std::env::var(k).ok();
        let path = autostart_unit_path(&env).ok_or_else(|| {
            err(
                ErrorKind::Io,
                "kein Konfigurationsverzeichnis des Benutzers",
            )
        })?;
        let unit = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if enabled {
            let daemon = std::env::current_exe()
                .map(|exe| autostart_daemon(&exe))
                .map_err(|e| err(ErrorKind::Io, e.to_string()))?;
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| err(ErrorKind::Io, e.to_string()))?;
            }
            std::fs::write(&path, autostart_unit(&daemon))
                .map_err(|e| err(ErrorKind::Io, e.to_string()))?;
        }
        let verb = if enabled { "enable" } else { "disable" };
        let status = std::process::Command::new("systemctl")
            .args(["--user", verb, &unit])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if !enabled {
            let _ = std::fs::remove_file(&path);
        }
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(err(
                ErrorKind::Io,
                format!("systemctl --user {verb} {unit} endete mit {s}"),
            )),
            Err(e) => Err(err(
                ErrorKind::Io,
                format!(
                    "systemctl nicht ausführbar ({e}); die Unit liegt in {}",
                    path.display()
                ),
            )),
        }
    }

    async fn gw_accept(&self, listener: TcpListener) {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            };
            let _ = stream.set_nodelay(true);
            let app = self.clone();
            tokio::spawn(async move {
                let service = hyper::service::service_fn(move |req| {
                    let app = app.clone();
                    async move { Ok::<_, Infallible>(app.gw_handle(req).await) }
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    }

    /// Folgt dem Zustand des Servers und den Fristen.
    async fn gw_drive(&self) {
        let (snap, mut rx) = self.supervisor().attach();
        self.gw_observe(&snap.state, snap.run.as_ref());
        let mut tick = tokio::time::interval(TICK);
        // GW-022: Stillstandswächter einmal je Sekunde
        let mut stall_tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tokio::select! {
                _ = stall_tick.tick() => self.gw_stall_check(),
                ev = rx.recv() => match ev {
                    Ok(Event::State { state }) => {
                        let run = self.supervisor().snapshot().run;
                        self.gw_observe(&state, run.as_ref());
                    }
                    // CMD-010/AK5: Mit den Modellen ändern sich die Standard-Presets.
                    Ok(Event::CatalogChanged) => {
                        let app = self.clone();
                        tokio::spawn(async move {
                            app.gw_table().await;
                            app.gw_publish();
                        });
                    }
                    Ok(_) => {}
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let snap = self.supervisor().snapshot();
                        self.gw_observe(&snap.state, snap.run.as_ref());
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                },
                _ = tick.tick() => {
                    let acts = {
                        let gw = self.gw();
                        lock(&gw.sched).tick(gw.now())
                    };
                    self.gw_exec(acts);
                }
            }
        }
    }

    fn gw_observe(&self, state: &ServerState, run: Option<&RunInfo>) {
        let failure = matches!(state, ServerState::Idle)
            .then(|| self.supervisor().last_failure())
            .flatten();
        let (obs, error) = observed(state, run, failure);
        let acts = {
            let gw = self.gw();
            lock(&gw.sched).observe(obs, error, gw.now())
        };
        self.gw_exec(acts);
    }

    /// Führt die Entscheidungen der Steuerung aus.
    fn gw_exec(&self, acts: Vec<Action>) {
        let gw = self.gw();
        let runtime = tokio::runtime::Handle::try_current().ok();
        for act in acts {
            match act {
                Action::Forward(id) => {
                    if let Some(tx) = lock(&gw.waiting).remove(&id) {
                        let _ = tx.send(Decision::Forward);
                    }
                }
                Action::Reject(id, why) => {
                    if let Some(tx) = lock(&gw.waiting).remove(&id) {
                        let _ = tx.send(Decision::Reject(why));
                    }
                }
                Action::Stalled(id) => {
                    if let Some(tx) = lock(&gw.aborts).remove(&id) {
                        let _ = tx.send(AbortKind::Stall);
                    }
                }
                Action::Stop(reason) => {
                    if reason == StopReason::Idle {
                        self.supervisor().announce_routine(
                            "Modell-Endpunkt: Leerlaufzeit abgelaufen, der Server wird beendet"
                                .into(),
                        );
                    }
                    if let Some(rt) = &runtime {
                        let sup = self.supervisor().clone();
                        rt.spawn(async move {
                            let _ = sup.stop().await;
                        });
                    }
                }
                Action::Start(preset) => {
                    if let Some(rt) = &runtime {
                        let app = self.clone();
                        rt.spawn(async move {
                            if let Err(e) = app.gw_start(preset).await {
                                let acts = {
                                    let gw = app.gw();
                                    lock(&gw.sched).start_failed(e.message, gw.now())
                                };
                                app.gw_exec(acts);
                            }
                        });
                    }
                }
                Action::SwitchBegan { from, to } => {
                    let trigger = lock(&gw.asked).get(&to).cloned().unwrap_or_default();
                    let to_title = self.gw_title(to);
                    let from_title = from.map(|f| self.gw_title(f));
                    if from.is_some() {
                        self.supervisor().announce_routine(format!(
                            "Modell-Endpunkt: Anfrage für „{trigger}“ – Wechsel zu „{to_title}“, dieser Server wird beendet"
                        ));
                    }
                    let mut history = lock(&gw.history);
                    history.push(Record {
                        shown: SwitchRecord {
                            at: now_rfc3339(),
                            trigger,
                            from: from_title,
                            to: to_title,
                            duration_ms: None,
                            result: SwitchResult::Running,
                        },
                        to,
                        began: Instant::now(),
                    });
                    let excess = history.len().saturating_sub(HISTORY);
                    history.drain(..excess);
                }
                Action::SwitchEnded { to, error } => {
                    let mut ended = None;
                    {
                        let mut history = lock(&gw.history);
                        if let Some(r) = history
                            .iter_mut()
                            .rev()
                            .find(|r| r.to == to && r.shown.result == SwitchResult::Running)
                        {
                            let duration_ms =
                                u64::try_from(r.began.elapsed().as_millis()).unwrap_or(u64::MAX);
                            r.shown.duration_ms = Some(duration_ms);
                            let ok = error.is_none();
                            r.shown.result = match error {
                                None => SwitchResult::Ok,
                                Some(message) => SwitchResult::Failed { message },
                            };
                            ended = Some(SwitchEventRecord {
                                at_ms: super::analytics::now_ms(),
                                from: r.shown.from.clone(),
                                to: r.shown.to.clone(),
                                duration_ms,
                                ok,
                            });
                        }
                    }
                    if let Some(rec) = ended {
                        self.analytics_record_switch(rec);
                    }
                }
            }
        }
        self.gw_publish();
    }

    /// Startet das Standard-Preset für den Endpunkt, mit abgesetzter Zeile im Terminal.
    async fn gw_start(&self, id: Uuid) -> Result<(), RemoteError> {
        let app = self.clone();
        let preset = super::blocking(move || {
            app.find_preset(id).ok_or_else(|| {
                err(
                    ErrorKind::BadRequest,
                    format!("Template {id} gibt es nicht mehr"),
                )
            })
        })
        .await?;
        let trigger = lock(&self.gw().asked).get(&id).cloned().unwrap_or_default();
        let banner = format!(
            "\x1b[7m ── Modell-Endpunkt: „{}“ für die Anfrage nach „{trigger}“ ── \x1b[0m",
            preset.name
        );
        self.start_preset_with(preset, Some(banner))
            .await
            .map(|_| ())
    }

    fn gw_title(&self, id: Uuid) -> String {
        lock(&self.gw().table)
            .as_ref()
            .and_then(|t| t.titles.get(&id).cloned())
            .unwrap_or_else(|| id.to_string())
    }

    /// Presets mit Modellnamen: eingetragene bleiben, fehlende vergibt der Dienst, ohne die
    /// Datei zu ändern (GW-003/AK6); dazu, welche er vergeben hat.
    pub(super) fn name_presets(&self, presets: &mut [ServerPreset]) -> BTreeSet<Uuid> {
        let settings = self.settings();
        let fixed = FixedNames::from_settings(&settings);
        fill_names(
            presets,
            |p| self.engine_model_names(p),
            &[fixed.fixed, fixed.active],
        )
    }

    /// Vergibt `preset` beim Speichern einen Modellnamen, wenn es keinen trägt (GW-003/AK6).
    pub(super) fn give_name(&self, preset: &mut ServerPreset, others: &[ServerPreset]) {
        preset.aliases.retain(|a| !a.trim().is_empty());
        if !preset.aliases.is_empty() {
            return;
        }
        let mut all: Vec<ServerPreset> = others
            .iter()
            .filter(|p| p.id != preset.id)
            .cloned()
            .collect();
        all.push(preset.clone());
        self.name_presets(&mut all);
        if let Some(named) = all.pop() {
            preset.aliases = named.aliases;
        }
    }

    /// Trägt `name` als Modellnamen ein, wenn er noch frei ist (CMD-009/AK10).
    pub(super) fn give_this_name(
        &self,
        preset: &mut ServerPreset,
        name: &str,
        others: &[ServerPreset],
    ) {
        let settings = self.settings();
        let fixed = FixedNames::from_settings(&settings);
        let name = infvr_core::gateway::slug(name);
        let mut all: Vec<ServerPreset> = others
            .iter()
            .filter(|p| p.id != preset.id)
            .cloned()
            .collect();
        self.name_presets(&mut all);
        let used = all.iter().any(|p| p.aliases.contains(&name));
        if !name.is_empty() && !used && name != fixed.fixed && name != fixed.active {
            preset.aliases = vec![name];
        }
    }

    /// Namen, die die Engine dem Preset gibt, ohne die eingetragenen.
    fn engine_model_names(&self, preset: &ServerPreset) -> Vec<String> {
        let Ok((_, adapter)) = self.install(preset.engine_id) else {
            return Vec::new();
        };
        let mut bare = self.with_model_location(preset, adapter.as_ref());
        bare.aliases.clear();
        // Ob die Engine weitere Namen annimmt, ist hier gleich; das Schema zu lesen, kostete
        // beim ersten Mal Sekunden und verbrauchte den Hinweis auf Änderungen.
        preset_names(&bare, &adapter.profile().model_names, false)
            .into_iter()
            .map(|n| n.name)
            .collect()
    }

    /// Namen eines Presets am Endpunkt (GW-003/AK1); `None` ohne Adapter.
    pub(super) fn preset_model_names(&self, preset: &ServerPreset) -> Option<Vec<ModelName>> {
        let (inst, adapter) = self.install(preset.engine_id).ok()?;
        let profile = adapter.profile();
        let list_param = match &profile.model_names {
            ModelNames::Param { param, .. } => self
                .schema_of(&inst, adapter.as_ref())
                .ok()
                .is_some_and(|s| {
                    let def = s.find(&param.section, &param.name);
                    profile.model_names.takes_list(def)
                }),
            _ => false,
        };
        let resolved = self.with_model_location(preset, adapter.as_ref());
        Some(preset_names(&resolved, &profile.model_names, list_param))
    }

    /// Das Preset mit der Modellangabe, die sich aus seinem Katalogeintrag ergibt.
    fn with_model_location(
        &self,
        preset: &ServerPreset,
        adapter: &dyn infvr_adapters::engines::EngineAdapter,
    ) -> ServerPreset {
        let mut resolved = preset.clone();
        if let Some((location, _)) = preset
            .settings
            .model_entry
            .and_then(|id| self.entry_location(id))
        {
            resolved.settings.model_ref = Some(adapter.model_argument(&location));
        }
        infvr_core::gateway::with_model_instance(
            &mut resolved.settings,
            &adapter.profile().model_names,
        );
        resolved
    }

    /// Doppelt eingetragene Namen, wenn `preset` so gespeichert würde (GW-003/AK2).
    pub(super) fn name_conflicts_with(
        &self,
        presets: &[ServerPreset],
        preset: &ServerPreset,
    ) -> Vec<NameConflict> {
        let mut all: Vec<&ServerPreset> = presets.iter().filter(|p| p.id != preset.id).collect();
        all.push(preset);
        name_conflicts(&all)
            .into_iter()
            .filter(|c| preset.aliases.contains(&c.name))
            .collect()
    }

    /// Feste Namen der Einstellungen, die mit Modellnamen von Presets zusammenfielen
    /// (GW-016/AK7, GW-017/AK4).
    pub(super) fn fixed_conflicts_for(
        &self,
        settings: &AppSettings,
        presets: &[ServerPreset],
    ) -> Vec<FixedConflict> {
        let entries: Vec<(&ServerPreset, Vec<ModelName>)> = presets
            .iter()
            .filter_map(|p| self.preset_model_names(p).map(|n| (p, n)))
            .collect();
        fixed_name_conflicts(&FixedNames::from_settings(settings), &entries)
    }

    fn build_table(&self) -> Table {
        let revision = self.inner.catalog.revision();
        let mut listing = self.presets().list();
        let given = self.name_presets(&mut listing.presets);
        let entries: Vec<(&ServerPreset, Vec<ModelName>)> = listing
            .presets
            .iter()
            .filter_map(|p| self.preset_model_names(p).map(|n| (p, n)))
            .map(|(p, mut names)| {
                // Einen vergebenen Namen kennt die Engine nicht: Er steht nicht in der Datei.
                let own = names.first().map(|n| n.name.clone());
                if given.contains(&p.id) {
                    for n in names.iter_mut().filter(|n| p.aliases.contains(&n.name)) {
                        n.rewrite_to = own.clone().filter(|o| *o != n.name);
                    }
                }
                (p, names)
            })
            .collect();
        // CMD-010/AK4: Standard-Presets nur unter ihrem eingetragenen Namen; Namen der Engine
        // gehören den eigenen Presets. `give_names` hat Doppelte schon ausgeschlossen.
        let standards = self.standards(&listing.presets);
        let fixed: Vec<(&ServerPreset, Vec<ModelName>)> = standards
            .iter()
            .filter_map(|s| self.preset_model_names(&s.preset).map(|n| (&s.preset, n)))
            .collect();
        let mut routed = entries.clone();
        routed.extend(fixed.iter().map(|(p, names)| {
            let own = names.iter().filter(|n| p.aliases.contains(&n.name));
            (*p, own.cloned().collect())
        }));
        let table = routes(&routed);
        let model_names: BTreeMap<Uuid, String> = routed
            .iter()
            .filter_map(|(p, _)| Some((p.id, p.aliases.first()?.clone())))
            .collect();
        Table {
            ambiguous: table
                .ambiguous
                .into_iter()
                .map(|(name, ids)| {
                    let meant = ids.iter().filter_map(|i| model_names.get(i).cloned());
                    (name, meant.collect())
                })
                .collect(),
            routes: table.routes,
            model_names,
            names: entries
                .iter()
                .chain(&fixed)
                .map(|(p, n)| (p.id, n.iter().map(|m| m.name.clone()).collect()))
                .collect(),
            titles: listing
                .presets
                .iter()
                .chain(standards.iter().map(|s| &s.preset))
                .map(|p| (p.id, p.name.clone()))
                .collect(),
            engine_kinds: listing
                .presets
                .iter()
                .chain(standards.iter().map(|s| &s.preset))
                .filter_map(|p| {
                    self.install(p.engine_id)
                        .ok()
                        .map(|(inst, _)| (p.id, inst.kind))
                })
                .collect(),
            context_lengths: listing
                .presets
                .iter()
                .chain(standards.iter().map(|s| &s.preset))
                .filter_map(|p| {
                    let cat_ctx = self
                        .preset_entry(&p.settings)
                        .and_then(|id| self.inner.catalog.item(id))
                        .and_then(|item| item.facts.and_then(|f| f.max_context));
                    let ctx = infvr_core::gateway::preset_context_length(&p.settings, cat_ctx)?;
                    Some((p.id, ctx))
                })
                .collect(),
            max_output_tokens: listing
                .presets
                .iter()
                .chain(standards.iter().map(|s| &s.preset))
                .filter_map(|p| {
                    let cat_ctx = self
                        .preset_entry(&p.settings)
                        .and_then(|id| self.inner.catalog.item(id))
                        .and_then(|item| item.facts.and_then(|f| f.max_context));
                    let ctx = infvr_core::gateway::preset_context_length(&p.settings, cat_ctx);
                    let out = infvr_core::gateway::preset_max_output_tokens(&p.settings, ctx)?;
                    Some((p.id, out))
                })
                .collect(),
            revision,
        }
    }

    /// Liest den Katalog im Hintergrund neu ein, wenn sein Stand veraltet ist.
    fn gw_look_again(&self) {
        if self.inner.catalog.stale() {
            let app = self.clone();
            tokio::task::spawn_blocking(move || {
                app.inner.catalog.start_scan(app.catalog_ctx(), false);
            });
        }
    }

    async fn gw_table(&self) -> Arc<Table> {
        let revision = self.inner.catalog.revision();
        if let Some(t) = lock(&self.gw().table)
            .clone()
            .filter(|t| t.revision == revision)
        {
            return t;
        }
        let app = self.clone();
        let table = Arc::new(
            super::blocking(move || Ok(app.build_table()))
                .await
                .unwrap_or_default(),
        );
        *lock(&self.gw().table) = Some(table.clone());
        table
    }

    /// Basisadresse für Clients
    pub(super) fn gw_address(&self) -> Option<String> {
        lock(&self.gw().bound).map(|(host, port)| {
            let shown = if host.is_unspecified() {
                IpAddr::V4(Ipv4Addr::LOCALHOST)
            } else {
                host
            };
            format!("http://{shown}:{port}/v1")
        })
    }

    /// Modellname des laufenden Presets am Endpunkt (für den Smoke-Test, GW-012/AK5)
    pub(super) async fn gw_running_name(&self) -> Option<String> {
        let current = lock(&self.gw().sched).view().current?;
        let table = self.gw_table().await;
        table.model_names.get(&current).cloned()
    }

    /// Testanfrage unter einem Modellnamen über den Modell-Endpunkt (START-003/AK8): Sie
    /// wechselt wie jede andere Anfrage und wartet so lange, wie ein Wechsel dauern darf.
    pub(super) async fn gw_test(
        &self,
        model: &str,
        prompt: &str,
        max_tokens: u32,
    ) -> Result<infvr_core::smoke::SmokeResult, RemoteError> {
        let address = self.gw_address().ok_or_else(|| {
            err(
                ErrorKind::NotAllowed,
                "Der Modell-Endpunkt ist ausgeschaltet",
            )
        })?;
        let s = self.settings();
        let wait = s.gateway_load_s.saturating_add(120);
        infvr_adapters::smoke::run_smoke(
            address.trim_end_matches("/v1"),
            Some(model),
            prompt,
            max_tokens,
            Duration::from_secs(wait),
        )
        .await
        .map_err(|e| err(ErrorKind::Io, e.to_string()))
    }

    /// Sperre ein- oder ausschalten (GW-011).
    pub(super) fn gw_lock(&self, locked: bool) -> GatewayStatus {
        let acts = {
            let gw = self.gw();
            lock(&gw.sched).set_locked(locked, gw.now())
        };
        self.gw_exec(acts);
        self.gw_status()
    }

    /// Läuft im Modell-Endpunkt gerade ein Modellwechsel?
    pub(super) fn gw_is_switching(&self) -> bool {
        lock(&self.gw().sched).view().switching.is_some()
    }

    pub(super) fn gw_status(&self) -> GatewayStatus {
        let gw = self.gw();
        let enabled = self.settings().gateway_enabled;
        let address = self.gw_address();
        let view = lock(&gw.sched).view();
        let state = if address.is_none() {
            GatewayState::Off
        } else if let Some((to, stage)) = view.switching {
            GatewayState::Switching {
                to: self.gw_title(to),
                stage,
            }
        } else if let Some(p) = view.current {
            GatewayState::Ready {
                preset: self.gw_title(p),
            }
        } else {
            GatewayState::Idle
        };
        let models = lock(&gw.table)
            .as_ref()
            .map(|t| t.listed().map(str::to_string).collect())
            .unwrap_or_default();
        GatewayStatus {
            enabled,
            address,
            error: lock(&gw.error).clone(),
            state,
            locked: view.locked,
            running: u32::try_from(view.running).unwrap_or(u32::MAX),
            waiting: u32::try_from(view.waiting).unwrap_or(u32::MAX),
            models,
            history: lock(&gw.history).iter().map(|r| r.shown.clone()).collect(),
        }
    }

    /// Frist, Schwelle und Neustart des Stillstandswächters; ein Regelsatz des bereiten Presets
    /// überschreibt sie (Spec v1.9 §5).
    fn stall_config(&self) -> StallConfig {
        let running = lock(&self.gw().sched).view().current;
        let over = running
            .and_then(|p| self.active_guard(p))
            .map(|a| a.set.stall);
        StallConfig::new(&self.settings(), over.as_ref())
    }

    fn gw_open_times(&self) -> Vec<u64> {
        lock(&self.gw().open)
            .values()
            .map(|t| t.load(Ordering::Relaxed))
            .collect()
    }

    /// Stillstandswächter (GW-022): fragt die Auslastung nur ab, wenn eine offene Anfrage
    /// länger als die halbe Frist schweigt (AK7).
    fn gw_stall_check(&self) {
        let gw = self.gw();
        let cfg = self.stall_config();
        let open = self.gw_open_times();
        let need = lock(&gw.stall).observe(gw.now(), &open, &cfg);
        if need != Need::Sample || gw.stall_sampling.swap(true, Ordering::AcqRel) {
            return;
        }
        let app = self.clone();
        tokio::spawn(async move {
            let busy = app.gpu_busy().await;
            let gw = app.gw();
            let open = app.gw_open_times();
            let report = lock(&gw.stall).sample(gw.now(), &open, busy, &cfg);
            gw.stall_sampling.store(false, Ordering::Release);
            if let Some(r) = report {
                app.gw_stalled(r);
            }
        });
    }

    /// Höchste Auslastung über alle GPUs, dieselbe Quelle wie RES-003.
    async fn gpu_busy(&self) -> Result<f32, String> {
        let app = self.clone();
        super::blocking(move || {
            let t = app.telemetry_now();
            let busy: Vec<Option<f32>> = t.gpus.iter().map(|g| g.utilization_pct).collect();
            Ok(busiest(&busy, &t.notes))
        })
        .await
        .unwrap_or_else(|e| Err(e.message))
    }

    /// Meldet einen Stillstand und startet, wenn verlangt, neu (GW-022/AK1, AK4).
    fn gw_stalled(&self, r: StallReport) {
        let gw = self.gw();
        let running = lock(&gw.sched).view().current;
        let preset = running.map(|p| self.gw_title(p)).unwrap_or_default();
        let busy = r
            .busy_pct
            .map_or_else(|| "nicht verfügbar".to_string(), |b| format!("{b:.0} %"));
        let mut line = format!(
            "Stillstand: {} offene Anfrage(n) seit {} s ohne Daten, Auslastung der GPU {busy}",
            r.open,
            r.silent_ms / 1_000
        );
        if let Some(note) = &r.note {
            line.push_str(&format!(" ({note})"));
        }
        if r.restart {
            line.push_str("; der Server wird neu gestartet");
        }
        self.supervisor().announce(line);
        self.analytics_record_guard(
            preset.clone(),
            if r.restart { "stall_restart" } else { "stall" },
        );
        self.gw_control(ControlEvent::Stall {
            at: now_rfc3339(),
            preset,
            open: r.open,
            silent_ms: r.silent_ms,
            gpu_busy_pct: r.busy_pct,
            note: r.note.clone(),
            restart: r.restart,
        });
        if r.restart {
            let acts = lock(&gw.sched).restart(gw.now());
            self.gw_exec(acts);
        }
    }

    /// Meldung, wenn der Schleifenwächter einen Strom beendet (GW-021/AK6): Grund und
    /// Zählwerte, kein Text.
    fn loop_report(
        &self,
        active: &super::guardrails::ActiveGuard,
    ) -> Box<dyn FnOnce(&Trigger) + Send> {
        let app = self.clone();
        let preset = active.preset_name.clone();
        let rule_set = active.set.id.clone();
        let finish = active
            .set
            .stream
            .as_ref()
            .is_none_or(|s| s.on_trigger == OnTrigger::Finish);
        Box::new(move |t: &Trigger| {
            let c = &t.counts;
            let what = if c.reason == "denkanteil" {
                format!("Denkanteil mit {} Zeichen über der Höchstmenge", c.chars)
            } else {
                format!(
                    "Wiederholung im {}: {} × {} Zeichen nach {} Zeichen",
                    if t.part == "inhalt" {
                        "Inhalt"
                    } else {
                        "Denkanteil"
                    },
                    c.repeats,
                    c.unit_len,
                    c.chars
                )
            };
            let how = if finish {
                "beendet mit finish_reason length"
            } else {
                "Verbindung ohne Abschluss geschlossen"
            };
            app.analytics_record_guard(preset.clone(), "loop_cut");
            app.gw_control(ControlEvent::Guard {
                at: now_rfc3339(),
                preset,
                rule_set,
                effect: Effect {
                    rule: "stream".into(),
                    field: format!("choices[{}]", t.index),
                    kind: EffectKind::StreamEnded,
                    old: None,
                    new: None,
                    note: Some(format!("{what}; {how}")),
                },
                counts: Some(c.clone()),
            });
        })
    }

    /// Legt ein Ereignis der Steuerungsebene ab und meldet es (GW-018/AK5).
    pub(super) fn gw_control(&self, event: ControlEvent) {
        {
            let mut ring = lock(&self.gw().control);
            ring.push_back(event.clone());
            while ring.len() > CONTROL_EVENTS {
                ring.pop_front();
            }
        }
        self.supervisor().emit(Event::Control {
            event: Box::new(event),
        });
    }

    /// Die letzten Ereignisse der Steuerungsebene, älteste zuerst.
    pub(super) fn gw_control_events(&self) -> Vec<ControlEvent> {
        lock(&self.gw().control).iter().cloned().collect()
    }

    /// Meldet einen geänderten Stand an die Oberfläche.
    fn gw_publish(&self) {
        let status = self.gw_status();
        let mut last = lock(&self.gw().last);
        if last.as_ref() != Some(&status) {
            *last = Some(status.clone());
            drop(last);
            self.supervisor().emit(Event::Gateway {
                status: Box::new(status),
            });
        }
    }

    /// Prüft eine Anfrage am Endpunkt, bevor irgendetwas anderes geschieht (GW-015), und
    /// beantwortet CORS für erlaubte Herkünfte (GW-015/AK3).
    async fn gw_handle(&self, req: Request<Incoming>) -> Resp {
        let mut rules = lock(&self.gw().access).clone();
        rules.origins = self.settings().gateway_allowed_origins;
        let checked = {
            let h = req.headers();
            let get = |name: &str| h.get(name).and_then(|v| v.to_str().ok());
            infvr_core::gateway::access::check(
                &rules,
                &RequestMeta {
                    host: get(HOST.as_str()),
                    origin: get(ORIGIN.as_str()),
                    sec_fetch_site: get("sec-fetch-site"),
                    authorization: get(AUTHORIZATION.as_str()),
                },
            )
        };
        let cors = match checked {
            Ok(cors) => cors,
            Err(denied) => {
                return error_response(
                    StatusCode::from_u16(denied.status()).unwrap_or(StatusCode::FORBIDDEN),
                    denied.code(),
                    &denied.to_string(),
                    false,
                );
            }
        };
        let Some(origin) = cors.and_then(|o| HeaderValue::from_str(&o).ok()) else {
            return self.gw_serve(req).await;
        };
        let mut resp = if req.method() == Method::OPTIONS
            && req.headers().contains_key(ACCESS_CONTROL_REQUEST_METHOD)
        {
            preflight(req.headers())
        } else {
            self.gw_serve(req).await
        };
        let headers = resp.headers_mut();
        headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        headers.append(VARY, HeaderValue::from_static("Origin"));
        resp
    }

    /// Bedient eine geprüfte Anfrage am Endpunkt.
    async fn gw_serve(&self, req: Request<Incoming>) -> Resp {
        let max = self
            .settings()
            .gateway_max_body_mib
            .saturating_mul(1024 * 1024);
        let (parts, body) = req.into_parts();
        let body = match read_body(body, max).await {
            Ok(Some(b)) => b,
            Ok(None) => {
                return error_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "body_too_large",
                    &format!(
                        "Der Körper der Anfrage ist größer als {} MiB (Einstellung des Modell-Endpunkts).",
                        max / 1024 / 1024
                    ),
                    false,
                );
            }
            Err(e) => {
                return error_response(
                    StatusCode::BAD_REQUEST,
                    "bad_request",
                    &format!("Körper der Anfrage nicht lesbar: {e}"),
                    false,
                );
            }
        };
        let table = self.gw_table().await;
        let settings = self.settings();
        let fixed = FixedNames::from_settings(&settings);
        // GW-002: alle erreichbaren Namen, gleich ob geladen, samt bekannter Kontextlänge;
        // GW-002/AK4: das laufende Preset nennt die effektive Länge der Engine (auch
        // bei ungesetztem `--ctx-size` mit `--fit`), nicht die Preset-Angabe
        if parts.method == Method::GET && parts.uri.path() == "/v1/models" {
            let live = self.live_context().await;
            let mut entries: Vec<(&str, Option<Uuid>)> = table
                .listed()
                .map(|name| (name, table.routes.get(name).map(|r| r.preset)))
                .collect();
            // GW-016/AK5: der feste Name, sobald ein Ziel gesetzt ist
            if !fixed.fixed.is_empty() && fixed.target.is_some_and(|t| table.names.contains_key(&t))
            {
                entries.push((fixed.fixed, fixed.target));
            }
            // GW-017/AK4: der Name für den laufenden Server, solange einer läuft
            let current = lock(&self.gw().sched).view().current;
            if !fixed.active.is_empty() && current.is_some() {
                entries.push((fixed.active, current));
            }
            // Ohne bereiten Server gilt für das zuletzt gestartete Preset und das
            // Ziel des festen Namens die zuletzt gemeldete Länge (GW-002/AK4),
            // damit neue Sitzungen nicht auf einen Standardwert zurückfallen.
            let last_id = self
                .inner
                .last_preset
                .lock()
                .ok()
                .and_then(|p| p.as_ref().map(|p| p.id));
            let data: Vec<serde_json::Value> = entries
                .into_iter()
                .map(|(name, preset_id)| {
                    let is_live = preset_id
                        .is_some_and(|id| live.as_ref().is_some_and(|l| l.preset_id == id));
                    let remembered = !is_live
                        && preset_id.is_some_and(|id| {
                            last_id.is_some_and(|l| l == id)
                                || fixed.target.is_some_and(|t| t == id)
                        })
                        && preset_id.and_then(|id| self.cached_context(id)).is_some();
                    let mut obj = serde_json::json!({
                        "id": name,
                        "object": "model",
                        "created": 0,
                        "owned_by": "infvr",
                    });
                    let ctx = if is_live {
                        live.as_ref().map(|l| l.tokens)
                    } else if remembered {
                        preset_id
                            .and_then(|id| self.cached_context(id))
                            .map(|c| c.tokens)
                    } else {
                        preset_id.and_then(|id| table.context_lengths.get(&id).copied())
                    };
                    if let Some(ctx) = ctx
                        && let Some(map) = obj.as_object_mut()
                    {
                        map.insert("max_model_len".into(), serde_json::json!(ctx));
                        map.insert("context_length".into(), serde_json::json!(ctx));
                        map.insert("context_window".into(), serde_json::json!(ctx));
                        map.insert("contextWindow".into(), serde_json::json!(ctx));
                    }
                    let out = if is_live {
                        live.as_ref().and_then(|l| l.max_output_tokens)
                    } else if remembered {
                        preset_id
                            .and_then(|id| self.cached_context(id))
                            .and_then(|c| c.max_output_tokens)
                    } else {
                        preset_id.and_then(|id| table.max_output_tokens.get(&id).copied())
                    };
                    if let Some(out) = out
                        && let Some(map) = obj.as_object_mut()
                    {
                        map.insert("max_output_tokens".into(), serde_json::json!(out));
                        map.insert("max_completion_tokens".into(), serde_json::json!(out));
                        map.insert("max_tokens".into(), serde_json::json!(out));
                        map.insert("maxTokens".into(), serde_json::json!(out));
                    }
                    obj
                })
                .collect();
            return json_response(&serde_json::json!({"object": "list", "data": data}));
        }
        // `active`: Ersetzung erst, wenn feststeht, welcher Server bereit ist (GW-017/AK2)
        let req_at_ms = super::analytics::now_ms();
        let req_arrived = Instant::now();
        let req_path = parts.uri.path().to_string();
        let req_client = client_from_headers(
            parts.headers.get(USER_AGENT).and_then(|v| v.to_str().ok()),
            parts
                .headers
                .get("x-infvr-client")
                .and_then(|v| v.to_str().ok()),
        );
        let req_stream = read_stream_flag(&body);
        let req_request_kind = classify_request_kind(&req_path, &body);
        let req_tool_count = count_tools(&body);
        let req_reasoning_effort = extract_reasoning_effort(&body);
        let mut requested_model = String::new();
        let mut active = false;
        let (target, rewrite) = match read_model(&body) {
            ModelField::Name(name) => {
                requested_model = name.clone();
                match resolve_name(&name, &fixed, &table.routes) {
                    Resolution::Preset(route) => {
                        lock(&self.gw().asked).insert(route.preset, name.clone());
                        (Some(route.preset), route.rewrite_to.clone())
                    }
                    // GW-016/AK2, AK3, AK8: wie eine Anfrage mit dem Namen des Ziel-Presets
                    Resolution::Fixed(Some(t)) if table.names.contains_key(&t) => {
                        lock(&self.gw().asked).insert(t, name.clone());
                        let engine_name = table.names.get(&t).and_then(|n| n.first()).cloned();
                        (Some(t), engine_name.filter(|n| *n != name))
                    }
                    Resolution::Fixed(target) => {
                        // GW-016/AK6: nichts starten, nichts beenden
                        let why = match target {
                            None => format!(
                                "Der feste Modellname „{name}“ hat kein Ziel-Template (Einstellung gateway_fixed_target). Ziel setzen: infvr-ctl ziel <Template>."
                            ),
                            Some(t) => format!(
                                "Das Ziel-Template {t} des festen Modellnamens „{name}“ gibt es nicht mehr oder seine Engine ist nicht mehr eingerichtet (Einstellung gateway_fixed_target). Neues Ziel setzen: infvr-ctl ziel <Template>."
                            ),
                        };
                        self.analytics_record_request(RequestRecord {
                            at_ms: req_at_ms,
                            model_alias: requested_model,
                            preset_id: None,
                            preset_name: String::new(),
                            engine_kind: String::new(),
                            path: req_path,
                            stream: req_stream,
                            status: StatusCode::NOT_FOUND.as_u16(),
                            outcome: RequestOutcome::Rejected,
                            queue_wait_ms: 0,
                            ttft_ms: None,
                            duration_ms: u64::try_from(req_arrived.elapsed().as_millis())
                                .unwrap_or(u64::MAX),
                            prompt_tokens: None,
                            completion_tokens: None,
                            cached_tokens: None,
                            reasoning_tokens: None,
                            draft_accepted: None,
                            draft_proposed: None,
                            draft_acceptance_rate: None,
                            mean_acceptance_length: None,
                            client: req_client.clone(),
                            request_kind: req_request_kind.clone(),
                            tool_count: req_tool_count,
                            reasoning_effort: req_reasoning_effort.clone(),
                            tokens_per_s: None,
                        });
                        return error_response(
                            StatusCode::NOT_FOUND,
                            "model_not_found",
                            &why,
                            false,
                        );
                    }
                    // GW-017/AK2, AK3: wie ohne Modellangabe
                    Resolution::Active => {
                        active = true;
                        (None, None)
                    }
                    Resolution::Unknown => {
                        // CMD-010/AK5: vielleicht eine neue Datei im Modellordner
                        self.gw_look_again();
                        // GW-008/AK1: nichts starten, nichts beenden
                        let known: Vec<&str> = table.listed().collect();
                        let why = match table.ambiguous.get(&name) {
                            // GW-003/AK7
                            Some(meant) => format!(
                                "Das Modell „{name}“ meint mehrere Templates. Einen ihrer Modellnamen verwenden: {}",
                                meant.join(", ")
                            ),
                            None if known.is_empty() => format!(
                                "Das Modell „{name}“ ist am Modell-Endpunkt nicht bekannt: Es gibt noch kein Template."
                            ),
                            None => format!(
                                "Das Modell „{name}“ ist am Modell-Endpunkt nicht bekannt. Erreichbar: {}",
                                known.join(", ")
                            ),
                        };
                        self.analytics_record_request(RequestRecord {
                            at_ms: req_at_ms,
                            model_alias: requested_model,
                            preset_id: None,
                            preset_name: String::new(),
                            engine_kind: String::new(),
                            path: req_path,
                            stream: req_stream,
                            status: StatusCode::NOT_FOUND.as_u16(),
                            outcome: RequestOutcome::Rejected,
                            queue_wait_ms: 0,
                            ttft_ms: None,
                            duration_ms: u64::try_from(req_arrived.elapsed().as_millis())
                                .unwrap_or(u64::MAX),
                            prompt_tokens: None,
                            completion_tokens: None,
                            cached_tokens: None,
                            reasoning_tokens: None,
                            draft_accepted: None,
                            draft_proposed: None,
                            draft_acceptance_rate: None,
                            mean_acceptance_length: None,
                            client: req_client.clone(),
                            request_kind: req_request_kind.clone(),
                            tool_count: req_tool_count,
                            reasoning_effort: req_reasoning_effort.clone(),
                            tokens_per_s: None,
                        });
                        return error_response(
                            StatusCode::NOT_FOUND,
                            "model_not_found",
                            &why,
                            false,
                        );
                    }
                }
            }
            ModelField::Absent => (None, None),
        };
        let original_len = body.len();
        let mut body = match rewrite.and_then(|to| replace_model(&body, &to)) {
            Some(b) => Bytes::from(b),
            None => body,
        };

        let gw = self.gw();
        let id = gw.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        lock(&gw.waiting).insert(id, tx);
        let guard = Guard {
            app: self.clone(),
            id,
        };
        let acts = lock(&gw.sched).request(id, target, gw.now());
        self.gw_exec(acts);
        match rx.await {
            Ok(Decision::Forward) => {}
            Ok(Decision::Reject(why)) => {
                let wait_ms = u64::try_from(req_arrived.elapsed().as_millis()).unwrap_or(u64::MAX);
                self.analytics_record_request(RequestRecord {
                    at_ms: req_at_ms,
                    model_alias: requested_model,
                    preset_id: target.map(|id| id.to_string()),
                    preset_name: target
                        .and_then(|id| table.titles.get(&id).cloned())
                        .unwrap_or_default(),
                    engine_kind: target
                        .and_then(|id| table.engine_kinds.get(&id).cloned())
                        .unwrap_or_default(),
                    path: req_path,
                    stream: req_stream,
                    status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
                    outcome: RequestOutcome::Rejected,
                    queue_wait_ms: wait_ms,
                    ttft_ms: None,
                    duration_ms: wait_ms,
                    prompt_tokens: None,
                    completion_tokens: None,
                    cached_tokens: None,
                    reasoning_tokens: None,
                    draft_accepted: None,
                    draft_proposed: None,
                    draft_acceptance_rate: None,
                    mean_acceptance_length: None,
                    client: req_client.clone(),
                    request_kind: req_request_kind.clone(),
                    tool_count: req_tool_count,
                    reasoning_effort: req_reasoning_effort.clone(),
                    tokens_per_s: None,
                });
                return self.rejection(why, target);
            }
            Err(_) => {
                let wait_ms = u64::try_from(req_arrived.elapsed().as_millis()).unwrap_or(u64::MAX);
                self.analytics_record_request(RequestRecord {
                    at_ms: req_at_ms,
                    model_alias: requested_model,
                    preset_id: target.map(|id| id.to_string()),
                    preset_name: target
                        .and_then(|id| table.titles.get(&id).cloned())
                        .unwrap_or_default(),
                    engine_kind: target
                        .and_then(|id| table.engine_kinds.get(&id).cloned())
                        .unwrap_or_default(),
                    path: req_path,
                    stream: req_stream,
                    status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
                    outcome: RequestOutcome::Rejected,
                    queue_wait_ms: wait_ms,
                    ttft_ms: None,
                    duration_ms: wait_ms,
                    prompt_tokens: None,
                    completion_tokens: None,
                    cached_tokens: None,
                    reasoning_tokens: None,
                    draft_accepted: None,
                    draft_proposed: None,
                    draft_acceptance_rate: None,
                    mean_acceptance_length: None,
                    client: req_client.clone(),
                    request_kind: req_request_kind.clone(),
                    tool_count: req_tool_count,
                    reasoning_effort: req_reasoning_effort.clone(),
                    tokens_per_s: None,
                });
                return error_response(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "unavailable",
                    "Der Modell-Endpunkt wurde beendet.",
                    false,
                );
            }
        }
        let queue_wait_ms = u64::try_from(req_arrived.elapsed().as_millis()).unwrap_or(u64::MAX);
        let ServerState::Ready { endpoint_url, .. } = self.supervisor().state() else {
            self.analytics_record_request(RequestRecord {
                at_ms: req_at_ms,
                model_alias: requested_model,
                preset_id: target.map(|id| id.to_string()),
                preset_name: target
                    .and_then(|id| table.titles.get(&id).cloned())
                    .unwrap_or_default(),
                engine_kind: target
                    .and_then(|id| table.engine_kinds.get(&id).cloned())
                    .unwrap_or_default(),
                path: req_path,
                stream: req_stream,
                status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
                outcome: RequestOutcome::Rejected,
                queue_wait_ms,
                ttft_ms: None,
                duration_ms: queue_wait_ms,
                prompt_tokens: None,
                completion_tokens: None,
                cached_tokens: None,
                reasoning_tokens: None,
                draft_accepted: None,
                draft_proposed: None,
                draft_acceptance_rate: None,
                mean_acceptance_length: None,
                client: req_client.clone(),
                request_kind: req_request_kind.clone(),
                tool_count: req_tool_count,
                reasoning_effort: req_reasoning_effort.clone(),
                tokens_per_s: None,
            });
            return error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "no_server",
                "Der Server ist nicht mehr bereit.",
                true,
            );
        };
        let running = lock(&gw.sched).view().current;
        let resolved_preset_id = running.or(target);
        let resolved_preset_name = resolved_preset_id
            .and_then(|id| table.titles.get(&id).cloned())
            .or_else(|| self.supervisor().snapshot().run.map(|r| r.label))
            .unwrap_or_default();
        let resolved_engine_kind = resolved_preset_id
            .and_then(|id| table.engine_kinds.get(&id).cloned())
            .unwrap_or_default();
        if active {
            // GW-017/AK2: Feld `model` durch den Namen des bereiten Servers ersetzen
            if let Some(to) = running
                .and_then(|p| table.names.get(&p))
                .and_then(|n| n.first())
                && let Some(b) = replace_model(&body, to)
            {
                body = Bytes::from(b);
            }
        }
        // GW-018 bis GW-020: Leitplanken des bereiten Presets
        let mut guard_header = None;
        let mut watch = None;
        if let Some(active) = running.and_then(|p| self.active_guard(p)) {
            // GW-021: Schleifenwächter für die Pfade des Regelsatzes
            if let Some(stream) = active.set.stream.as_ref()
                && active.set.paths.iter().any(|p| p == parts.uri.path())
            {
                watch = Some(Box::new(Watch {
                    watch: StreamWatch::new(stream.clone()),
                    report: self.loop_report(&active),
                }));
            }
            let out = infvr_core::guardrail::apply(&active.set, parts.uri.path(), &body);
            for effect in &out.effects {
                self.gw_control(ControlEvent::Guard {
                    at: now_rfc3339(),
                    preset: active.preset_name.clone(),
                    rule_set: active.set.id.clone(),
                    effect: effect.clone(),
                    counts: None,
                });
            }
            guard_header = infvr_core::guardrail::header_value(&out.effects)
                .and_then(|h| HeaderValue::from_str(&h).ok());
            if let Some(rejected) = out.reject {
                // GW-019/AK2
                self.analytics_record_guard(active.preset_name.clone(), "guard_reject");
                self.analytics_record_request(RequestRecord {
                    at_ms: req_at_ms,
                    model_alias: requested_model,
                    preset_id: resolved_preset_id.map(|id| id.to_string()),
                    preset_name: resolved_preset_name,
                    engine_kind: resolved_engine_kind,
                    path: req_path,
                    stream: req_stream,
                    status: StatusCode::BAD_REQUEST.as_u16(),
                    outcome: RequestOutcome::Rejected,
                    queue_wait_ms,
                    ttft_ms: None,
                    duration_ms: u64::try_from(req_arrived.elapsed().as_millis())
                        .unwrap_or(u64::MAX),
                    prompt_tokens: None,
                    completion_tokens: None,
                    cached_tokens: None,
                    reasoning_tokens: None,
                    draft_accepted: None,
                    draft_proposed: None,
                    draft_acceptance_rate: None,
                    mean_acceptance_length: None,
                    client: req_client.clone(),
                    request_kind: req_request_kind.clone(),
                    tool_count: req_tool_count,
                    reasoning_effort: req_reasoning_effort.clone(),
                    tokens_per_s: None,
                });
                let mut resp = error_with_param(
                    StatusCode::BAD_REQUEST,
                    "guard_rejected",
                    &rejected.message,
                    false,
                    Some(&rejected.field),
                );
                if let Some(h) = guard_header {
                    resp.headers_mut().insert(GUARD_HEADER, h);
                }
                return resp;
            }
            if !out.effects.is_empty() {
                self.analytics_record_guard(active.preset_name.clone(), "guard_rewrite");
            }
            if let Some(b) = out.body {
                body = Bytes::from(b);
            }
        }
        // STAT-001/AK4: Auf ausdrücklichen Wunsch des Benutzers bei gestreamten Vervollständigungen
        // `stream_options.include_usage = true` ergänzen, sofern der Client es nicht gesetzt hat.
        if settings.analytics_include_usage
            && matches!(
                req_path.as_str(),
                "/v1/chat/completions" | "/v1/completions"
            )
            && let Some(patched) = inject_stream_include_usage(&body)
        {
            body = Bytes::from(patched);
        }
        // STAT-001/AK1: wirksame Reasoning-Stufe und Anfrageart des weitergereichten
        // Körpers (Leitplanken können sie geändert oder entfernt haben).
        let reasoning_effort = extract_reasoning_effort(&body);
        let request_kind = classify_request_kind(&req_path, &body);
        let tool_count = count_tools(&body);
        let (abort_tx, mut abort_rx) = oneshot::channel();
        lock(&gw.aborts).insert(id, abort_tx);
        // GW-022: ohne Antwort zählt der Zeitpunkt des Weiterreichens
        let last_byte = Arc::new(AtomicU64::new(gw.now()));
        lock(&gw.open).insert(id, last_byte.clone());
        let forwarded = Instant::now();
        let upstream = forward(&endpoint_url, parts, body, original_len);
        tokio::pin!(upstream);
        let answer = tokio::select! {
            res = &mut upstream => res,
            r = &mut abort_rx => {
                if let Ok(kind) = r {
                    // GW-022/AK4: vor der ersten Antwort abgebrochen
                    let (code, message) = kind.text();
                    self.analytics_record_request(RequestRecord {
                        at_ms: req_at_ms,
                        model_alias: requested_model,
                        preset_id: resolved_preset_id.map(|id| id.to_string()),
                        preset_name: resolved_preset_name,
                        engine_kind: resolved_engine_kind,
                        path: req_path,
                        stream: req_stream,
                        status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
                        outcome: RequestOutcome::Aborted,
                        queue_wait_ms,
                        ttft_ms: None,
                        duration_ms: u64::try_from(forwarded.elapsed().as_millis()).unwrap_or(u64::MAX),
                        prompt_tokens: None,
                        completion_tokens: None,
                        cached_tokens: None,
                        reasoning_tokens: None,
                            draft_accepted: None,
                            draft_proposed: None,
                            draft_acceptance_rate: None,
                            mean_acceptance_length: None,
                        client: req_client.clone(),
                        request_kind: request_kind.clone(),
                        tool_count,
                        reasoning_effort: reasoning_effort.clone(),
                        tokens_per_s: None,
                    });
                    return error_response(StatusCode::SERVICE_UNAVAILABLE, code, message, true);
                }
                upstream.await
            }
        };
        match answer {
            Ok((resp, conn)) => {
                let status = resp.status().as_u16();
                let sse = resp
                    .headers()
                    .get(CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v.starts_with("text/event-stream"));
                let expected_len = resp
                    .headers()
                    .get(CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok());
                let (mut parts, inner) = resp.into_parts();
                if let Some(h) = guard_header {
                    parts.headers.insert(GUARD_HEADER, h);
                }
                let tracker = Box::new(RequestTracker {
                    app: self.clone(),
                    at_ms: req_at_ms,
                    forwarded,
                    queue_wait_ms,
                    model_alias: requested_model,
                    preset_id: resolved_preset_id.map(|id| id.to_string()),
                    preset_name: resolved_preset_name,
                    engine_kind: resolved_engine_kind,
                    path: req_path,
                    client: req_client,
                    request_kind,
                    tool_count,
                    stream: req_stream || sse,
                    status,
                    reasoning_effort,
                    ttft_ms: None,
                    expected_len,
                    bytes_received: 0,
                    sse_sniffer: sse.then(SseUsageSniffer::new),
                    json_buf: Vec::new(),
                    json_overflow: false,
                    recorded: false,
                });
                let relay = Relay {
                    inner,
                    guard: Some(guard),
                    abort: Some(abort_rx),
                    sse,
                    ended: false,
                    conn,
                    watch,
                    fail_next: false,
                    last_byte,
                    epoch: gw.epoch,
                    tracker: Some(tracker),
                };
                Response::from_parts(parts, relay.boxed_unsync())
            }
            Err(e) => {
                self.analytics_record_request(RequestRecord {
                    at_ms: req_at_ms,
                    model_alias: requested_model,
                    preset_id: resolved_preset_id.map(|id| id.to_string()),
                    preset_name: resolved_preset_name,
                    engine_kind: resolved_engine_kind,
                    path: req_path,
                    stream: req_stream,
                    status: StatusCode::BAD_GATEWAY.as_u16(),
                    outcome: RequestOutcome::Error,
                    queue_wait_ms,
                    ttft_ms: None,
                    duration_ms: u64::try_from(forwarded.elapsed().as_millis()).unwrap_or(u64::MAX),
                    prompt_tokens: None,
                    completion_tokens: None,
                    cached_tokens: None,
                    reasoning_tokens: None,
                    draft_accepted: None,
                    draft_proposed: None,
                    draft_acceptance_rate: None,
                    mean_acceptance_length: None,
                    client: req_client.clone(),
                    request_kind: request_kind.clone(),
                    tool_count,
                    reasoning_effort: reasoning_effort.clone(),
                    tokens_per_s: None,
                });
                error_response(
                    StatusCode::BAD_GATEWAY,
                    "engine_unreachable",
                    &format!("Die Engine hat die Anfrage nicht beantwortet: {e}"),
                    false,
                )
            }
        }
    }

    fn rejection(&self, why: Rejection, target: Option<Uuid>) -> Resp {
        let (code, message, retry) = self.rejection_text(why, target);
        error_response(StatusCode::SERVICE_UNAVAILABLE, code, &message, retry)
    }

    /// Kennung, Meldung und ob ein Wiederholen lohnt (GW-008).
    fn rejection_text(&self, why: Rejection, target: Option<Uuid>) -> (&'static str, String, bool) {
        let title = target.map(|t| self.gw_title(t)).unwrap_or_default();
        match why {
            Rejection::NoServer => (
                "no_server",
                "Es läuft kein Server. Anfragen ohne Modellangabe gehen an den laufenden Server; mit Modellangabe startet der Modell-Endpunkt das Modell.".into(),
                false,
            ),
            Rejection::Locked => (
                "switch_locked",
                format!(
                    "Der Modellwechsel ist gesperrt („Modell halten“); „{title}“ wird nicht geladen. Die Sperre lässt sich in der Oberfläche aufheben."
                ),
                false,
            ),
            Rejection::LoadTimeout => (
                "load_timeout",
                format!(
                    "„{title}“ war nicht innerhalb der Ladefrist von {} s bereit.",
                    self.settings().gateway_load_s
                ),
                false,
            ),
            Rejection::StartFailed(message) => (
                "start_failed",
                format!("Der Start von „{title}“ ist gescheitert: {message}"),
                false,
            ),
            Rejection::Switching => (
                "switching",
                "Der Modell-Endpunkt wechselt gerade das Modell; bitte später wiederholen.".into(),
                true,
            ),
        }
    }

    /// Fester Name, Ziel und bereites Preset (GW-016/AK1, Spec v1.9 §2.5).
    pub(super) async fn gw_target(&self) -> GatewayTarget {
        let settings = self.settings();
        let snap = self.supervisor().snapshot();
        let running_id = match snap.state {
            ServerState::Ready { .. } => snap
                .run
                .as_ref()
                .and_then(|r| r.preset_id.as_deref())
                .and_then(|p| p.parse::<Uuid>().ok()),
            _ => None,
        };
        let app = self.clone();
        let wanted = settings.gateway_fixed_target;
        let (target, running) = super::blocking(move || {
            let find = |id: Uuid| app.find_preset(id).map(|p| PresetRef { id, name: p.name });
            Ok((wanted.and_then(find), running_id.and_then(find)))
        })
        .await
        .unwrap_or_default();
        GatewayTarget {
            fixed_name: settings.gateway_fixed_name.clone(),
            active_name: settings.gateway_active_name.clone(),
            target_missing: settings.gateway_fixed_target.filter(|_| target.is_none()),
            target,
            running,
        }
    }

    /// Setzt das Ziel des festen Namens (GW-016/AK1, AK4, AK8); mit `start` wird sofort
    /// dorthin gewechselt.
    pub(super) async fn gw_set_target(
        &self,
        preset: Option<Uuid>,
        start: bool,
    ) -> Result<GatewayTarget, RemoteError> {
        let chosen = match preset {
            None => None,
            Some(id) => {
                let app = self.clone();
                Some(
                    super::blocking(move || {
                        let p = app.find_preset(id).ok_or_else(|| {
                            err(
                                ErrorKind::BadRequest,
                                format!("Template {id} gibt es nicht"),
                            )
                        })?;
                        // GW-016/AK8: jedes startbare Preset, auch ohne Standard-Markierung
                        app.install(p.engine_id)?;
                        Ok(p)
                    })
                    .await?,
                )
            }
        };
        if start && chosen.is_none() {
            return Err(err(
                ErrorKind::BadRequest,
                "Ohne Ziel gibt es nichts zu starten.",
            ));
        }
        self.update_settings(|s| s.gateway_fixed_target = preset)
            .await?;
        self.gw_publish();
        if let (true, Some(p)) = (start, chosen) {
            self.gw_switch(p).await?;
        }
        Ok(self.gw_target().await)
    }

    /// Wechselt zu einem Preset nach den Regeln des Endpunkts (GW-004 bis GW-006, GW-011),
    /// als wäre eine Anfrage dafür eingetroffen; lauscht der Endpunkt nicht, direkt.
    async fn gw_switch(&self, preset: ServerPreset) -> Result<(), RemoteError> {
        let fixed = self.settings().gateway_fixed_name;
        if lock(&self.gw().bound).is_none() {
            let sup = self.supervisor();
            let snap = sup.snapshot();
            let running = matches!(snap.state, ServerState::Ready { .. })
                && snap.run.as_ref().and_then(|r| r.preset_id.as_deref())
                    == Some(preset.id.to_string().as_str());
            if running {
                return Ok(());
            }
            if sup.state().has_process() {
                sup.stop().await?;
            }
            let banner = format!(
                "\x1b[7m ── Ziel des festen Modellnamens „{fixed}“: „{}“ ── \x1b[0m",
                preset.name
            );
            return self
                .start_preset_with(preset, Some(banner))
                .await
                .map(|_| ());
        }
        let gw = self.gw();
        let id = gw.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        lock(&gw.waiting).insert(id, tx);
        // meldet die Anfrage beim Ende ab, wie bei einer echten
        let _guard = Guard {
            app: self.clone(),
            id,
        };
        lock(&gw.asked).insert(preset.id, format!("{fixed} (Ziel gesetzt)"));
        let acts = lock(&gw.sched).request(id, Some(preset.id), gw.now());
        self.gw_exec(acts);
        match rx.await {
            Ok(Decision::Forward) => Ok(()),
            Ok(Decision::Reject(why)) => {
                let (_, message, _) = self.rejection_text(why, Some(preset.id));
                Err(err(ErrorKind::NotAllowed, message))
            }
            Err(_) => Err(err(ErrorKind::Io, "Der Modell-Endpunkt wurde beendet.")),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// GW-010/AK3: Unit des Benutzerdienstes für den Start mit der Anmeldung.
    #[test]
    fn gw_010_ak3_unit_fuer_die_anmeldung() {
        let env = |k: &str| match k {
            "HOME" => Some("/home/anna".to_string()),
            _ => None,
        };
        assert_eq!(
            autostart_unit_path(&env).unwrap(),
            PathBuf::from("/home/anna/.config/systemd/user/infvr-daemon.service")
        );
        let env = |k: &str| match k {
            "XDG_CONFIG_HOME" => Some("/x".to_string()),
            "HOME" => Some("/home/anna".to_string()),
            _ => None,
        };
        assert_eq!(
            autostart_unit_path(&env).unwrap(),
            PathBuf::from("/x/systemd/user/infvr-daemon.service")
        );
        let unit = autostart_unit(Path::new("/usr/bin/infvr-daemon"));
        assert!(
            unit.contains("ExecStart=\"/usr/bin/infvr-daemon\"\n"),
            "{unit}"
        );
        assert!(unit.contains("WantedBy=default.target"));
        // Leerzeichen und Sonderzeichen von systemd bleiben wörtlich.
        let unit = autostart_unit(Path::new("/home/anna/Meine Daten/100%/$x/infvr-daemon"));
        assert!(
            unit.contains("ExecStart=\"/home/anna/Meine Daten/100%%/$$x/infvr-daemon\"\n"),
            "{unit}"
        );
    }

    /// GW-010/AK3: Aus einem AppImage heraus nennt die Unit den festen Verweis, nicht die
    /// Kopie der laufenden Version; sonst startet nach einem Update der alte Dienst.
    #[test]
    fn gw_010_ak3_unit_ueberlebt_ein_update() {
        let dir = std::env::temp_dir().join(format!("infvr-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let versioned = dir.join("infvr-daemon-0.4.0");
        std::fs::write(&versioned, b"").unwrap();
        // ohne Verweis: die Datei selbst
        assert_eq!(autostart_daemon(&versioned), versioned);
        std::fs::write(dir.join("infvr-daemon"), b"").unwrap();
        assert_eq!(autostart_daemon(&versioned), dir.join("infvr-daemon"));
        // .deb: das Programm selbst
        let deb = Path::new("/usr/bin/infvr-daemon");
        assert_eq!(autostart_daemon(deb), deb);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
