//! Eigentümer des Servers: Zustandsmaschine, Prozess, Ausgabepuffer, Wächter
//! (PROC-001, PROC-002, PROC-003, PROC-005, PROC-008, PROC-012/AK2).

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use infvr_adapters::guard::Guard;
use infvr_adapters::health::probe;
use infvr_adapters::process::{ExitInfo, group_members, spawn_in_pty, terminate_group};
use infvr_core::output::{DownloadProgress, LineRing, last_error_line, parse_download_progress};
use infvr_core::secrets::Masker;
use infvr_core::state::{ServerEvent, ServerState, StateKind, TransitionError};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, oneshot};

use crate::protocol::{
    ConfigFileSpec, ContainerControl, ErrorKind, Event, JobView, LaunchRequest, Precheck,
    RemoteError, RunInfo, SessionLogSpec, Snapshot, StopResult,
};

/// Standard des Terminalverlaufs (RES-001/AK1).
pub const DEFAULT_RING_LINES: usize = 5_000;
/// Höchstlänge einer gespeicherten Zeile; längere werden geteilt. 5 000 Zeilen ergeben so
/// höchstens etwa 5 MB (RES-001, Spec NFR-01).
pub const MAX_LINE_BYTES: usize = 1_024;
/// Ereignisse je Client; mit MAX_PENDING_BYTES höchstens etwa 4 MB je Dienst (RES-001).
const EVENT_QUEUE: usize = 128;
const HEALTH_INTERVAL: Duration = Duration::from_millis(200);
const HEALTH_TIMEOUT: Duration = Duration::from_secs(1);
const OUTPUT_DRAIN: Duration = Duration::from_millis(500);
/// Ausgabe geht gebündelt in diesem Takt hinaus, höchstens 50 ms verzögert (TERM-001/AK1).
const FLUSH_INTERVAL: Duration = Duration::from_millis(25);
/// Über dieser Menge wird sofort verschickt, damit der Puffer begrenzt bleibt.
const MAX_PENDING_BYTES: usize = 32 * 1024;
const CHECK_TIMEOUT: Duration = Duration::from_secs(60);

/// Wie der Wächterprozess gestartet wird: Programm und Argumente vor `--pgid …`.
#[derive(Debug, Clone)]
pub struct GuardSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SupervisorConfig {
    pub ring_lines: usize,
    pub guard: Option<GuardSpec>,
    /// Ablage des Absturzberichts, wenn der Dienst sich nach einem Absturz beendet
    pub crash_report: Option<PathBuf>,
}

impl Default for SupervisorConfig {
    fn default() -> Self {
        SupervisorConfig {
            ring_lines: DEFAULT_RING_LINES,
            guard: None,
            crash_report: None,
        }
    }
}

struct Inner {
    state: ServerState,
    ring: LineRing,
    run: Option<RunInfo>,
    utf8_tail: Vec<u8>,
    guard: Option<Guard>,
    generation: u64,
    log: Option<SessionLog>,
    out_pending: String,
    last_progress: Option<DownloadProgress>,
    masker: Option<Masker>,
    /// Bezug oder Aktualisierung einer Engine (ENG-014, ENG-008)
    job: Option<JobView>,
    job_ring: LineRing,
    job_tail: Vec<u8>,
    /// Grund, aus dem der letzte Start vor dem Prozess scheiterte (PROC-007, PROC-014)
    last_failure: Option<String>,
    /// Engine im Container (ENG-025)
    container: Option<ContainerControl>,
}

/// Zeilen der Ausgabe eines Auftrags im Speicher
const JOB_RING_LINES: usize = 2000;

struct Shared {
    inner: Mutex<Inner>,
    events: broadcast::Sender<Event>,
    config: SupervisorConfig,
    before_spawn: Mutex<Option<BeforeSpawn>>,
}

/// Schritt unmittelbar vor dem Start des Prozesses, im Zustand „prüft“, etwa das Warten auf
/// freien GPU-Speicher (PROC-014). `Err` verhindert den Start mit dieser Meldung.
pub type BeforeSpawn = Arc<
    dyn Fn() -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>>
        + Send
        + Sync,
>;

#[derive(Clone)]
pub struct Supervisor {
    shared: Arc<Shared>,
}

/// Inhalt des Absturzberichts.
#[derive(Debug, Serialize, Deserialize)]
struct CrashReport {
    state: ServerState,
    run: Option<RunInfo>,
    lines: Vec<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Dekodiert einen Strom von Bytes als UTF-8; unvollständige Zeichen am Ende werden für
/// das nächste Stück zurückgehalten, ungültige Bytes ersetzt.
fn decode_stream(tail: &mut Vec<u8>, chunk: &[u8]) -> String {
    let mut buf = std::mem::take(tail);
    buf.extend_from_slice(chunk);
    let mut out = String::new();
    let mut rest: &[u8] = &buf;
    loop {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                break;
            }
            Err(e) => {
                let (valid, after) = rest.split_at(e.valid_up_to());
                out.push_str(&String::from_utf8_lossy(valid));
                match e.error_len() {
                    None => {
                        *tail = after.to_vec();
                        break;
                    }
                    Some(n) => {
                        out.push('\u{FFFD}');
                        rest = after.get(n..).unwrap_or_default();
                    }
                }
            }
        }
    }
    out
}

impl Inner {
    fn snapshot(&self) -> Snapshot {
        let snap = self.ring.snapshot();
        Snapshot {
            state: self.state.clone(),
            run: self.run.clone(),
            lines: snap
                .lines
                .iter()
                .map(|l| String::from_utf8_lossy(&l.bytes).into_owned())
                .collect(),
            partial: String::from_utf8_lossy(&snap.partial).into_owned(),
            dropped: snap.dropped,
            ring_capacity: self.ring.capacity(),
            job: self.job.clone(),
            job_lines: {
                let job = self.job_ring.snapshot();
                job.lines
                    .iter()
                    .map(|l| String::from_utf8_lossy(&l.bytes).into_owned())
                    .chain(
                        (!job.partial.is_empty())
                            .then(|| String::from_utf8_lossy(&job.partial).into_owned()),
                    )
                    .collect()
            },
        }
    }
}

impl Supervisor {
    pub fn new(config: SupervisorConfig) -> Supervisor {
        let (events, _) = broadcast::channel(EVENT_QUEUE);
        let mut inner = Inner {
            state: ServerState::Idle,
            ring: LineRing::new(config.ring_lines, MAX_LINE_BYTES),
            run: None,
            utf8_tail: Vec::new(),
            guard: None,
            generation: 0,
            log: None,
            out_pending: String::new(),
            last_progress: None,
            masker: None,
            job: None,
            job_ring: LineRing::new(JOB_RING_LINES, MAX_LINE_BYTES),
            job_tail: Vec::new(),
            last_failure: None,
            container: None,
        };
        if let Some(report) = config.crash_report.as_ref().and_then(load_crash_report) {
            inner.state = report.state;
            inner.run = report.run;
            for line in report.lines {
                inner.ring.push(line.as_bytes());
                inner.ring.push(b"\n");
            }
        }
        Supervisor {
            shared: Arc::new(Shared {
                inner: Mutex::new(inner),
                events,
                config,
                before_spawn: Mutex::new(None),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.shared
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Wendet ein Ereignis an und meldet den neuen Zustand. Wird unter der Sperre
    /// aufgerufen, damit Momentaufnahme und Ereignisse eine feste Reihenfolge haben.
    fn apply(&self, inner: &mut Inner, event: ServerEvent) -> Result<(), TransitionError> {
        inner.state = inner.state.apply(&event)?;
        let _ = self.shared.events.send(Event::State {
            state: inner.state.clone(),
        });
        Ok(())
    }

    fn notice(&self, inner: &mut Inner, message: String) {
        self.note(inner, message, false);
    }

    fn note(&self, inner: &mut Inner, message: String, routine: bool) {
        inner.ring.push(format!("[infvr] {message}\n").as_bytes());
        let _ = self.shared.events.send(Event::Notice { message, routine });
    }

    /// Hinweis im Terminal und an alle Clients, z. B. vom Modell-Endpunkt (GW-012/AK4).
    pub fn announce(&self, message: String) {
        let mut inner = self.lock();
        self.flush(&mut inner);
        self.notice(&mut inner, message);
    }

    /// Wie [`Self::announce`], für Schritte des gewöhnlichen Ablaufs (UI-009/AK7).
    pub fn announce_routine(&self, message: String) {
        let mut inner = self.lock();
        self.flush(&mut inner);
        self.note(&mut inner, message, true);
    }

    /// Setzt den Schritt vor dem Start des Prozesses (PROC-014).
    pub fn set_before_spawn(&self, hook: BeforeSpawn) {
        if let Ok(mut h) = self.shared.before_spawn.lock() {
            *h = Some(hook);
        }
    }

    /// Verschickt ein Ereignis an alle Clients, z. B. vom Modellkatalog.
    pub fn emit(&self, event: Event) {
        let _ = self.shared.events.send(event);
    }

    pub fn state(&self) -> ServerState {
        self.lock().state.clone()
    }

    /// Grund, aus dem der letzte Start vor dem Prozess scheiterte; für die Antwort des
    /// Modell-Endpunkts an Wartende (GW-008/AK3, PROC-014/AK3).
    pub fn last_failure(&self) -> Option<String> {
        self.lock().last_failure.clone()
    }

    pub fn has_process(&self) -> bool {
        let state = self.lock().state.clone();
        state.has_process() || state.kind() == StateKind::Inspecting
    }

    pub fn snapshot(&self) -> Snapshot {
        self.lock().snapshot()
    }

    /// Angaben des laufenden oder zuletzt gestarteten Servers, ohne die Ausgabe zu kopieren
    /// (für das Protokoll im Terminal, DIST-021/AK3).
    pub fn run_info(&self) -> Option<RunInfo> {
        self.lock().run.clone()
    }

    /// Läuft ein Bezug oder eine Aktualisierung? Solange bleibt der Dienst (PROC-012/AK3).
    pub fn job_running(&self) -> bool {
        self.lock().job.as_ref().is_some_and(JobView::running)
    }

    /// Beginnt einen Auftrag; läuft schon einer, wird abgelehnt (höchstens einer zugleich).
    pub fn job_begin(&self, view: JobView) -> Result<(), RemoteError> {
        let mut inner = self.lock();
        if inner.job.as_ref().is_some_and(JobView::running) {
            return Err(RemoteError::new(
                ErrorKind::NotAllowed,
                "Es läuft bereits eine Installation oder Aktualisierung",
            ));
        }
        inner.job_ring = LineRing::new(JOB_RING_LINES, MAX_LINE_BYTES);
        inner.job_tail.clear();
        inner.job = Some(view.clone());
        let _ = self.shared.events.send(Event::Job { job: Some(view) });
        Ok(())
    }

    /// Neuer Stand des Auftrags.
    pub fn job_update(&self, view: JobView) {
        let mut inner = self.lock();
        inner.job = Some(view.clone());
        let _ = self.shared.events.send(Event::Job { job: Some(view) });
    }

    /// Ausgabe des laufenden Schritts.
    pub fn job_output(&self, chunk: &[u8]) {
        let mut inner = self.lock();
        inner.job_ring.push(chunk);
        let text = decode_stream(&mut inner.job_tail, chunk);
        if !text.is_empty() {
            let _ = self.shared.events.send(Event::JobOutput { text });
        }
    }

    pub fn job(&self) -> Option<JobView> {
        self.lock().job.clone()
    }

    /// Verwirft einen beendeten Auftrag aus der Anzeige.
    pub fn job_dismiss(&self) -> Result<(), RemoteError> {
        let mut inner = self.lock();
        if inner.job.as_ref().is_some_and(JobView::running) {
            return Err(RemoteError::new(
                ErrorKind::NotAllowed,
                "Ein laufender Auftrag lässt sich nur abbrechen",
            ));
        }
        inner.job = None;
        inner.job_ring = LineRing::new(JOB_RING_LINES, MAX_LINE_BYTES);
        let _ = self.shared.events.send(Event::Job { job: None });
        Ok(())
    }

    /// Momentaufnahme und Abonnement ohne Lücke dazwischen (PROC-011/AK3).
    pub fn attach(&self) -> (Snapshot, broadcast::Receiver<Event>) {
        let mut inner = self.lock();
        // Noch nicht verschickte Ausgabe geht an die bisherigen Clients; der neue erhält
        // sie mit der Momentaufnahme, nicht doppelt.
        self.flush(&mut inner);
        (inner.snapshot(), self.shared.events.subscribe())
    }

    /// Verschickt gesammelte Ausgabe als ein Ereignis (TERM-001/AK1).
    fn flush(&self, inner: &mut Inner) {
        if !inner.out_pending.is_empty() {
            let text = std::mem::take(&mut inner.out_pending);
            let _ = self.shared.events.send(Event::Output { text });
        }
    }

    /// Bündelt die Ausgabe in festen Abständen, solange der Lauf besteht.
    async fn flush_loop(&self, generation: u64) {
        loop {
            tokio::time::sleep(FLUSH_INTERVAL).await;
            let mut inner = self.lock();
            self.flush(&mut inner);
            if inner.generation != generation || !inner.state.has_process() {
                return;
            }
        }
    }

    /// Prüfungen im Zustand „prüft" (PROC-007). `None`, wenn alles passt.
    async fn precheck(&self, pre: Option<Precheck>) -> Option<String> {
        let pre = pre?;
        if !pre.blockers.is_empty() {
            return Some(pre.blockers.join("; "));
        }
        #[cfg(target_os = "linux")]
        if let Some(port) = pre.port {
            if let Some(owner) = infvr_adapters::ports::port_owner(port) {
                let who = match (owner.pid, owner.command) {
                    (Some(pid), Some(cmd)) => format!(" von {cmd} (PID {pid})"),
                    (Some(pid), None) => format!(" von PID {pid}"),
                    _ => String::new(),
                };
                return Some(format!("Port {port} ist bereits belegt{who}"));
            }
        }
        let cmd = pre.command?;
        let result = tokio::task::spawn_blocking(move || {
            let args: Vec<&str> = cmd.args.iter().map(String::as_str).collect();
            infvr_adapters::run::run_capture(
                std::path::Path::new(&cmd.program),
                &args,
                &cmd.env,
                CHECK_TIMEOUT,
            )
        })
        .await;
        match result {
            Ok(Ok(out)) if out.success() => {
                let mut inner = self.lock();
                self.notice(
                    &mut inner,
                    format!("Prüfung der Engine bestanden: {}", out.last_line()),
                );
                None
            }
            Ok(Ok(out)) => {
                // PROC-007/AK4: vollständige Ausgabe von `--check` im Verlauf festhalten und
                // die aussagekräftige Ursache herausziehen.
                let mut combined = String::new();
                if !out.stdout.is_empty() {
                    combined.push_str(&out.stdout);
                    if !combined.ends_with('\n') {
                        combined.push('\n');
                    }
                }
                if !out.stderr.is_empty() {
                    combined.push_str(&out.stderr);
                    if !combined.ends_with('\n') {
                        combined.push('\n');
                    }
                }
                let detail = if !combined.is_empty() {
                    let mut inner = self.lock();
                    let masked = match inner.masker.as_mut() {
                        Some(m) => {
                            let mut buf = m.feed(combined.as_bytes());
                            buf.extend(m.finish());
                            buf
                        }
                        None => combined.as_bytes().to_vec(),
                    };
                    inner.ring.push(&masked);
                    if let Some(log) = inner.log.as_mut() {
                        log.write(&masked);
                    }
                    let text = String::from_utf8_lossy(&masked).replace('\n', "\r\n");
                    let _ = self.shared.events.send(Event::Output { text });
                    last_error_line(inner.ring.lines_with_partial())
                        .unwrap_or_else(|| out.last_line())
                } else {
                    out.last_line()
                };
                Some(format!(
                    "Prüfung der Engine meldet einen Fehler (Exit-Code {:?}): {detail}",
                    out.code
                ))
            }
            Ok(Err(e)) => Some(format!("Prüfung der Engine nicht ausführbar: {e}")),
            Err(e) => Some(format!("Prüfung der Engine abgebrochen: {e}")),
        }
    }

    pub fn set_ring_capacity(&self, lines: usize) {
        self.lock().ring.set_capacity(lines);
    }

    /// Startet die Engine (PROC-001). Höchstens ein Server (PROC-003/AK5).
    pub async fn start(&self, req: LaunchRequest) -> Result<ServerState, RemoteError> {
        let generation = {
            let mut inner = self.lock();
            self.apply(&mut inner, ServerEvent::StartRequested)
                .map_err(|_| {
                    RemoteError::new(
                        ErrorKind::NotAllowed,
                        format!(
                            "Es läuft bereits ein Server (Zustand {:?}); höchstens ein Server ist möglich",
                            inner.state.kind()
                        ),
                    )
                })?;
            inner.ring = LineRing::new(inner.ring.capacity(), MAX_LINE_BYTES);
            inner.last_failure = None;
            inner.container = req.container.clone();
            inner.utf8_tail.clear();
            inner.out_pending.clear();
            inner.masker = (!req.mask.is_empty()).then(|| Masker::new(req.mask.clone()));
            inner.last_progress = None;
            inner.log = req.session_log.as_ref().and_then(open_session_log);
            inner.run = Some(RunInfo {
                label: req.label.clone(),
                command_line: req.display.as_ref().unwrap_or(&req.command).to_shell_line(),
                segments: req
                    .display
                    .as_ref()
                    .unwrap_or(&req.command)
                    .segments
                    .clone(),
                endpoint_url: req.endpoint_url.clone(),
                stop_grace_ms: req.stop_grace_ms,
                // Anzeige ohne geheime Werte (FLAG-011/AK1); die Datei selbst enthält sie.
                config_file: req.config_file.as_ref().map(|c| {
                    let mut m = Masker::new(req.mask.clone());
                    let mut out = m.feed(c.content.as_bytes());
                    out.extend(m.finish());
                    String::from_utf8_lossy(&out).into_owned()
                }),
                settings: req.settings.clone(),
                preset_id: req.preset_id.clone(),
                session_log: inner.log.as_ref().map(|l| l.path.display().to_string()),
            });
            // GW-012/AK4: abgesetzte Zeile vor der Ausgabe des neuen Servers
            if let Some(banner) = &req.banner {
                inner.ring.push(format!("{banner}\n").as_bytes());
                let text = format!("{banner}\r\n");
                let _ = self.shared.events.send(Event::Output { text });
            }
            inner.generation += 1;
            inner.generation
        };

        // PROC-007: Prüfungen laufen sichtbar im Zustand „prüft"; die Konfigurationsdatei
        // muss dafür schon geschrieben sein (eigene Prüfung der Engine, AK4).
        let written = write_config_file(req.config_file.as_ref());
        if written.is_ok() {
            if let Some(reason) = self.precheck(req.precheck.clone()).await {
                let mut inner = self.lock();
                self.notice(&mut inner, reason.clone());
                inner.last_failure = Some(reason.clone());
                let _ = self.apply(
                    &mut inner,
                    ServerEvent::InspectionFailed {
                        reason: reason.clone(),
                    },
                );
                return Err(RemoteError::new(ErrorKind::NotAllowed, reason));
            }
            // PROC-014: vor dem Prozess, weiter im Zustand „prüft“
            let hook = self.shared.before_spawn.lock().ok().and_then(|h| h.clone());
            if let Some(hook) = hook {
                let outcome = hook().await;
                let mut inner = self.lock();
                if inner.generation != generation || inner.state.kind() != StateKind::Inspecting {
                    // während des Wartens beendet
                    return Err(RemoteError::new(
                        ErrorKind::NotAllowed,
                        "Der Start wurde während der Prüfung abgebrochen.",
                    ));
                }
                if let Err(reason) = outcome {
                    self.notice(&mut inner, reason.clone());
                    inner.last_failure = Some(reason.clone());
                    let _ = self.apply(
                        &mut inner,
                        ServerEvent::InspectionFailed {
                            reason: reason.clone(),
                        },
                    );
                    return Err(RemoteError::new(ErrorKind::NotAllowed, reason));
                }
            }
        }
        // ENG-025/AK6: ein Container gleichen Namens aus einem früheren Lauf geht vorher
        if let Some(c) = req.container.clone() {
            let _ = tokio::task::spawn_blocking(move || remove_container(&c)).await;
        }
        let spawned = written.and_then(|()| spawn_in_pty(&req.command).map_err(|e| e.to_string()));
        let proc = match spawned {
            Ok(p) => p,
            Err(message) => {
                let mut inner = self.lock();
                self.notice(&mut inner, message.clone());
                let _ = self.apply(
                    &mut inner,
                    ServerEvent::SpawnFailed {
                        error: message.clone(),
                    },
                );
                return Err(RemoteError::new(ErrorKind::Spawn, message));
            }
        };
        let pid = proc.pid;
        let grace = Duration::from_millis(req.stop_grace_ms);

        let guard = self.shared.config.guard.as_ref().map(|spec| {
            let mut args = spec.args.clone();
            args.extend([
                "--pgid".into(),
                pid.to_string(),
                "--grace-ms".into(),
                req.stop_grace_ms.to_string(),
            ]);
            // ENG-025/AK4: der Wächter entfernt danach auch den Container
            if let Some(c) = &req.container {
                args.extend([
                    "--container-program".into(),
                    c.program.clone(),
                    "--container-name".into(),
                    c.name.clone(),
                ]);
            }
            Guard::spawn(&spec.program, &args)
        });

        let (aborted, unused_guard) = {
            let mut inner = self.lock();
            let aborted = self
                .apply(
                    &mut inner,
                    ServerEvent::Spawned {
                        pid,
                        now_ms: now_ms(),
                    },
                )
                .is_err();
            let mut unused = None;
            match guard {
                Some(Ok(g)) if !aborted => inner.guard = Some(g),
                Some(Ok(g)) => unused = Some(g),
                Some(Err(e)) => self.notice(
                    &mut inner,
                    format!("Wächterprozess konnte nicht gestartet werden: {e}"),
                ),
                None => {}
            }
            (aborted, unused)
        };
        if aborted {
            // Während des Startens wurde abgebrochen.
            let _ = terminate_group(pid, grace, || {}).await;
            if let Some(g) = unused_guard {
                let _ = tokio::task::spawn_blocking(move || g.disarm()).await;
            }
            return Err(RemoteError::new(ErrorKind::NotAllowed, "Start abgebrochen"));
        }

        let sup = self.clone();
        tokio::spawn(async move {
            sup.flush_loop(generation).await;
        });

        let (drained_tx, drained_rx) = oneshot::channel::<()>();
        let mut output = proc.output;
        let sup = self.clone();
        tokio::spawn(async move {
            while let Some(chunk) = output.recv().await {
                sup.on_output(&chunk);
            }
            let _ = drained_tx.send(());
        });

        let sup = self.clone();
        let health_url = req.health_url.clone();
        let endpoint_url = req.endpoint_url.clone();
        tokio::spawn(async move {
            sup.watch_health(generation, health_url, endpoint_url).await;
        });

        let sup = self.clone();
        let exit = proc.exit;
        tokio::spawn(async move {
            let info = exit.await.unwrap_or(ExitInfo {
                code: None,
                signal: None,
            });
            let _ = tokio::time::timeout(OUTPUT_DRAIN, drained_rx).await;
            sup.on_exit(pid, grace, info).await;
        });

        Ok(self.state())
    }

    fn on_output(&self, raw: &[u8]) {
        let mut inner = self.lock();
        // FLAG-011/AK3: geheime Werte erscheinen weder im Verlauf noch im Protokoll.
        let masked = inner.masker.as_mut().map(|m| m.feed(raw));
        let chunk: &[u8] = masked.as_deref().unwrap_or(raw);
        if chunk.is_empty() {
            return;
        }
        inner.ring.push(chunk);
        if let Some(log) = inner.log.as_mut() {
            log.write(chunk);
        }
        let text = decode_stream(&mut inner.utf8_tail, chunk);
        inner.out_pending.push_str(&text);
        if inner.out_pending.len() > MAX_PENDING_BYTES {
            self.flush(&mut inner);
        }
        // PROC-010: erkennbarer Download-Fortschritt schaltet auf „lädt herunter".
        if chunk.contains(&b'%')
            && matches!(
                inner.state.kind(),
                StateKind::Starting | StateKind::Downloading
            )
        {
            let current = inner
                .ring
                .lines_with_partial()
                .last()
                .map(|l| String::from_utf8_lossy(l).into_owned());
            if let Some(p) = current.as_deref().and_then(parse_download_progress) {
                if inner.last_progress.as_ref() != Some(&p) {
                    self.flush(&mut inner);
                    let _ = self.apply(
                        &mut inner,
                        ServerEvent::DownloadProgress {
                            progress_pct: p.progress_pct,
                            current_file: p.current_file.clone(),
                        },
                    );
                    inner.last_progress = Some(p);
                }
            }
        }
    }

    /// „bereit" ausschließlich nach HTTP 200 des Bereitschafts-Endpunkts (PROC-003/AK2).
    async fn watch_health(&self, generation: u64, health_url: String, endpoint_url: String) {
        loop {
            tokio::time::sleep(HEALTH_INTERVAL).await;
            {
                let inner = self.lock();
                if inner.generation != generation || inner.state.is_terminal_for_readiness() {
                    return;
                }
            }
            if let Ok(200) = probe(&health_url, HEALTH_TIMEOUT).await {
                let mut inner = self.lock();
                if inner.generation == generation {
                    let _ = self.apply(
                        &mut inner,
                        ServerEvent::HealthOk {
                            endpoint_url: endpoint_url.clone(),
                        },
                    );
                }
                return;
            }
        }
    }

    async fn on_exit(&self, pid: u32, grace: Duration, info: ExitInfo) {
        let stopping = self.lock().state.kind() == StateKind::Stopping;
        if stopping {
            // Das Beenden läuft bereits (stop); auf die leere Gruppe warten.
            let deadline = Instant::now() + grace + Duration::from_secs(6);
            while !group_members(pid).is_empty() && Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        } else if !group_members(pid).is_empty() {
            // Hauptprozess unerwartet beendet: übrige Prozesse der Gruppe nicht verwaisen
            // lassen (PROC-008).
            let _ = terminate_group(pid, grace, || {}).await;
        }
        // ENG-025/AK3: nach jedem Ende ist der Container entfernt
        let container = self.lock().container.clone();
        if let Some(c) = container {
            let _ = tokio::task::spawn_blocking(move || remove_container(&c)).await;
        }

        let guard = {
            let mut inner = self.lock();
            self.flush(&mut inner);
            if let Some(rest) = inner.masker.as_mut().map(Masker::finish) {
                inner.ring.push(&rest);
                if let Some(log) = inner.log.as_mut() {
                    log.write(&rest);
                }
                inner.out_pending.push_str(&String::from_utf8_lossy(&rest));
                self.flush(&mut inner);
            }
            let last_error =
                last_error_line(inner.ring.lines_with_partial()).unwrap_or_else(|| {
                    match (info.code, info.signal) {
                        (_, Some(sig)) => format!("durch Signal {sig} beendet"),
                        (Some(code), _) => format!("mit Exit-Code {code} beendet"),
                        _ => "beendet".into(),
                    }
                });
            let _ = self.apply(
                &mut inner,
                ServerEvent::ProcessExited {
                    exit_code: info.code,
                    signal: info.signal,
                    last_error,
                },
            );
            if let Some(mut log) = inner.log.take() {
                log.finish();
            }
            inner.guard.take()
        };
        if let Some(guard) = guard {
            let _ = tokio::task::spawn_blocking(move || guard.disarm()).await;
        }
    }

    /// Beendet den Server (PROC-002). Kehrt zurück, wenn kein Prozess der Gruppe mehr lebt.
    pub async fn stop(&self) -> Result<StopResult, RemoteError> {
        let (pid, grace) = {
            let mut inner = self.lock();
            let grace =
                Duration::from_millis(inner.run.as_ref().map_or(10_000, |r| r.stop_grace_ms));
            let pid = inner.state.pid();
            self.apply(&mut inner, ServerEvent::StopRequested)
                .map_err(|e| RemoteError::new(ErrorKind::NotAllowed, e.to_string()))?;
            match pid {
                Some(pid) => (pid, grace),
                None => return Ok(StopResult { escalated: false }),
            }
        };
        // ENG-025/AK3: Container über die Laufzeit stoppen; sie sendet das Beenden-Signal und
        // nach der Frist das harte Ende. Danach endet der `run`-Prozess.
        let container = self.lock().container.clone();
        let mut container_escalated = false;
        if let Some(c) = container {
            let secs = u64::try_from(grace.as_millis().div_ceil(1000)).unwrap_or(u64::MAX);
            let started = Instant::now();
            let stopped = tokio::task::spawn_blocking(move || {
                use infvr_core::container::ContainerRuntime;
                infvr_adapters::container::CliRuntime::new(&c.program).stop_in(
                    c.context.as_deref(),
                    &c.name,
                    secs,
                )
            })
            .await;
            if let Ok(Err(e)) = stopped {
                let mut inner = self.lock();
                self.notice(
                    &mut inner,
                    format!("Stopp über die Container-Laufzeit: {e}"),
                );
            }
            if started.elapsed() >= grace {
                container_escalated = true;
                let mut inner = self.lock();
                let _ = self.apply(&mut inner, ServerEvent::StopEscalated);
            }
        }
        let sup = self.clone();
        let outcome = terminate_group(pid, grace, move || {
            let mut inner = sup.lock();
            let _ = sup.apply(&mut inner, ServerEvent::StopEscalated);
            sup.notice(
                &mut inner,
                format!(
                    "Frist von {} ms abgelaufen, SIGKILL an die Prozessgruppe",
                    grace.as_millis()
                ),
            );
        })
        .await
        .map_err(|e| RemoteError::new(ErrorKind::Io, e.to_string()))?;

        let deadline = Instant::now() + Duration::from_secs(5);
        while self.lock().state.kind() == StateKind::Stopping && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        Ok(StopResult {
            escalated: outcome.escalated || container_escalated,
        })
    }

    /// Absturz zur Kenntnis genommen: zurück nach „untätig".
    pub fn acknowledge(&self) -> Result<ServerState, RemoteError> {
        let mut inner = self.lock();
        self.apply(&mut inner, ServerEvent::Acknowledged)
            .map_err(|e| RemoteError::new(ErrorKind::NotAllowed, e.to_string()))?;
        if let Some(path) = &self.shared.config.crash_report {
            let _ = std::fs::remove_file(path);
        }
        Ok(inner.state.clone())
    }

    /// Sichert einen Absturz, bevor sich der Dienst ohne Oberfläche beendet, damit eine
    /// später geöffnete Oberfläche ihn zeigen kann (PROC-011/AK5, PROC-012/AK7).
    pub fn persist_crash_report(&self) -> std::io::Result<()> {
        let Some(path) = &self.shared.config.crash_report else {
            return Ok(());
        };
        let inner = self.lock();
        if inner.state.kind() != StateKind::Crashed {
            return Ok(());
        }
        let snap = inner.snapshot();
        let report = CrashReport {
            state: snap.state,
            run: snap.run,
            lines: snap.lines,
        };
        if let Some(dir) = path.parent() {
            crate::paths::ensure_private_dir(dir)?;
        }
        let json = serde_json::to_string(&report).map_err(std::io::Error::other)?;
        std::fs::write(path, json)
    }
}

fn load_crash_report(path: &PathBuf) -> Option<CrashReport> {
    let text = std::fs::read_to_string(path).ok()?;
    let _ = std::fs::remove_file(path);
    let report: CrashReport = serde_json::from_str(&text).ok()?;
    (report.state.kind() == StateKind::Crashed).then_some(report)
}

/// Schreibt die erzeugte Konfigurationsdatei in das verwaltete Verzeichnis (ENG-012/AK3).
/// Entfernt den Engine-Container, falls es ihn noch gibt (ENG-025/AK3, AK6, ENG-033/AK5).
fn remove_container(c: &ContainerControl) {
    use infvr_core::container::ContainerRuntime;
    let _ = infvr_adapters::container::CliRuntime::new(&c.program)
        .remove_in(c.context.as_deref(), &c.name);
}

fn write_config_file(spec: Option<&ConfigFileSpec>) -> Result<(), String> {
    let Some(spec) = spec else { return Ok(()) };
    let path = std::path::Path::new(&spec.path);
    if let Some(dir) = path.parent() {
        crate::paths::ensure_private_dir(dir)
            .map_err(|e| format!("Verzeichnis {}: {e}", dir.display()))?;
    }
    std::fs::write(path, &spec.content)
        .map_err(|e| format!("Konfigurationsdatei {}: {e}", path.display()))
}

/// Sitzungsprotokoll mit der vollständigen Ausgabe einer Sitzung (TERM-005).
struct SessionLog {
    path: PathBuf,
    file: std::io::BufWriter<std::fs::File>,
}

impl SessionLog {
    fn write(&mut self, chunk: &[u8]) {
        use std::io::Write as _;
        let _ = self.file.write_all(chunk);
    }

    fn finish(&mut self) {
        use std::io::Write as _;
        let _ = self.file.flush();
    }
}

/// Öffnet ein neues Protokoll und entfernt die ältesten über der Grenze (TERM-005/AK2).
fn open_session_log(spec: &SessionLogSpec) -> Option<SessionLog> {
    let dir = PathBuf::from(&spec.dir);
    crate::paths::ensure_private_dir(&dir).ok()?;
    let path = dir.join(format!("sitzung-{}.log", now_ms()));
    let file = std::fs::File::create(&path).ok()?;
    let mut logs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("sitzung-"))
        })
        .collect();
    logs.sort();
    let keep = usize::try_from(spec.keep.max(1)).unwrap_or(usize::MAX);
    let excess = logs.len().saturating_sub(keep);
    for old in logs.iter().take(excess) {
        let _ = std::fs::remove_file(old);
    }
    Some(SessionLog {
        path,
        file: std::io::BufWriter::new(file),
    })
}

#[cfg(test)]
mod tests {
    use super::decode_stream;

    #[test]
    fn utf8_ueber_stueckgrenzen() {
        let text = "ä€😀";
        let bytes = text.as_bytes();
        let mut tail = Vec::new();
        let mut out = String::new();
        for b in bytes {
            out.push_str(&decode_stream(&mut tail, std::slice::from_ref(b)));
        }
        assert_eq!(out, text);
        assert!(tail.is_empty());
        assert_eq!(decode_stream(&mut tail, &[b'a', 0xff, b'b']), "a\u{FFFD}b");
    }
}
