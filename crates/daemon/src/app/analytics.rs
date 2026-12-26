//! Lokale Statistik-Ablage, Laufzeit-/GPU-Sammler und RPC-Befehle (`STAT-001` bis `STAT-003`).
//!
//! Speichert ausschließlich numerische und strukturelle Metadaten in
//! `<Datenverzeichnis>/analytics.jsonl` (Zugriffsrechte `0600`), niemals Gesprächsinhalte,
//! Antworten, Zugangsdaten, Client-IPs oder lokale Dateipfade (`GW-014`, `DIST-005`).
//!
//! Der GPU-/Energie-Sammler läuft ausschließlich, während ein Server im Zustand `Ready` ist,
//! und niemals im Leerlauf (`RES-003/AK7`).

use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use infvr_core::analytics::{
    AnalyticsExport, AnalyticsRange, AnalyticsRecord, AnalyticsSummary, ExportFormat,
    GuardEventRecord, HardwareAccumulator, MAX_FILE_BYTES, RequestRecord, RunEndReason, RunRecord,
    SwitchEventRecord, aggregate, export_csv, prune_records,
};
use infvr_core::state::ServerState;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

use super::{App, bad, io, params, to_value};
use crate::protocol::{Event, RemoteError, RunInfo};

/// Standard-Messabstand der aktiven GPU-Energieerfassung (`STAT-001/AK3`).
const DEFAULT_HW_INTERVAL_MS: u64 = 10_000;
/// Abstand für regelmäßige Verdichtung und Aufbewahrungs-Bereinigung (24 Stunden).
const COMPACT_INTERVAL_MS: u64 = 86_400_000;
/// Zielgröße nach Verdichtung, wenn `MAX_FILE_BYTES` überschritten wurde (45 MiB).
const COMPACT_TARGET_BYTES: u64 = 45 * 1024 * 1024;
/// Höchstzahl Einträge für `analytics.recent`.
const MAX_RECENT_LIMIT: usize = 200;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
struct ActiveRun {
    started_at_ms: u64,
    preset_id: Option<String>,
    preset_name: String,
    engine_kind: String,
    load_ms: Option<u64>,
}

#[derive(Debug, Clone)]
struct PendingStart {
    began_ms: u64,
}

pub(super) struct AnalyticsStore {
    records: VecDeque<AnalyticsRecord>,
    approx_bytes: u64,
    hw: HardwareAccumulator,
    active_run: Option<ActiveRun>,
    pending_start: Option<PendingStart>,
    hw_cancel: Option<watch::Sender<bool>>,
    last_compact_ms: u64,
    observer_started: bool,
    hw_interval_ms: u64,
}

impl AnalyticsStore {
    /// Lädt bestehende Einträge aus `<Datenverzeichnis>/analytics.jsonl` und bereinigt
    /// abgelaufene sowie beschädigte Zeilen (`STAT-002/AK1, AK2`).
    pub(super) fn load(path: &Path, retention_days: u64) -> Self {
        let now = now_ms();
        let mut records = VecDeque::new();
        let mut approx_bytes = 0u64;
        let mut dirty = false;

        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match serde_json::from_str::<AnalyticsRecord>(trimmed) {
                    Ok(rec) => {
                        approx_bytes = approx_bytes.saturating_add((trimmed.len() + 1) as u64);
                        records.push_back(rec);
                    }
                    Err(_) => {
                        // STAT-002/AK1: beschädigte Restzeile überspringen, ohne Start zu stören
                        dirty = true;
                    }
                }
            }
        }

        if prune_records(&mut records, retention_days, now) {
            dirty = true;
        }
        if trim_to_cap(&mut records, &mut approx_bytes, MAX_FILE_BYTES) {
            dirty = true;
        }
        if dirty && let Ok(written) = write_jsonl_atomic(path, &records) {
            approx_bytes = written;
        }

        AnalyticsStore {
            records,
            approx_bytes,
            hw: HardwareAccumulator::new(),
            active_run: None,
            pending_start: None,
            hw_cancel: None,
            last_compact_ms: now,
            observer_started: false,
            hw_interval_ms: hw_interval_ms(),
        }
    }
}

fn trim_to_cap(records: &mut VecDeque<AnalyticsRecord>, approx_bytes: &mut u64, cap: u64) -> bool {
    if *approx_bytes <= cap {
        return false;
    }
    let target = cap.min(COMPACT_TARGET_BYTES);
    let mut trimmed = false;
    while *approx_bytes > target && !records.is_empty() {
        if let Some(removed) = records.pop_front() {
            let est = serde_json::to_vec(&removed)
                .map(|b| (b.len() + 1) as u64)
                .unwrap_or(256);
            *approx_bytes = approx_bytes.saturating_sub(est);
            trimmed = true;
        }
    }
    trimmed
}

#[cfg(unix)]
fn set_mode_0600(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn set_mode_0600(_path: &Path) {}

fn write_jsonl_atomic(path: &Path, records: &VecDeque<AnalyticsRecord>) -> std::io::Result<u64> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut buf = Vec::new();
    for rec in records {
        if let Ok(line) = serde_json::to_vec(rec) {
            buf.extend_from_slice(&line);
            buf.push(b'\n');
        }
    }
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "analytics.jsonl".into());
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(&buf)?;
        f.sync_all()?;
    }
    set_mode_0600(&tmp);
    std::fs::rename(&tmp, path)?;
    set_mode_0600(path);
    Ok(buf.len() as u64)
}

fn append_jsonl_line(path: &Path, line: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let existed = path.exists();
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    if !existed {
        set_mode_0600(path);
    }
    f.write_all(line)?;
    f.write_all(b"\n")?;
    f.flush()?;
    Ok(())
}

fn hw_interval_ms() -> u64 {
    std::env::var("INFVR_ANALYTICS_HW_INTERVAL_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(|v| v.clamp(50, 60_000))
        .unwrap_or(DEFAULT_HW_INTERVAL_MS)
}

impl App {
    pub(super) fn analytics_path(&self) -> PathBuf {
        self.inner.dirs.data.join("analytics.jsonl")
    }

    /// Aktuelle Größe der Statistikdatei auf dem Datenträger in Bytes (STAT-004/AK3);
    /// 0, wenn noch keine Datei vorhanden ist.
    pub(super) fn analytics_storage_bytes(&self) -> u64 {
        std::fs::metadata(self.analytics_path())
            .map(|m| m.len())
            .unwrap_or(0)
    }

    /// Überschreibt das Messintervall der aktiven GPU-Energieerfassung (für Tests).
    pub fn set_analytics_hw_interval(&self, ms: u64) {
        lock(&self.inner.analytics).hw_interval_ms = ms.clamp(25, 60_000);
    }

    /// Startet einmalig den Zustandsbeobachter für Serverläufe und den aktiven GPU-Sammler.
    /// Im Leerlauf fragt dieser Beobachter niemals Telemetrie ab (`RES-003/AK7`).
    pub(super) fn analytics_start_observer(&self) {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        {
            let mut store = lock(&self.inner.analytics);
            if store.observer_started {
                return;
            }
            store.observer_started = true;
        }
        let weak = Arc::downgrade(&self.inner);
        handle.spawn(async move {
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let (snap, mut rx) = inner.supervisor.attach();
            App {
                inner: inner.clone(),
            }
            .analytics_observe_state(&snap.state, snap.run.as_ref());
            drop(inner);

            loop {
                match rx.recv().await {
                    Ok(Event::State { state }) => {
                        let Some(inner) = weak.upgrade() else {
                            break;
                        };
                        let run = inner.supervisor.snapshot().run;
                        App { inner }.analytics_observe_state(&state, run.as_ref());
                    }
                    Ok(_) => {}
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let Some(inner) = weak.upgrade() else {
                            break;
                        };
                        let snap = inner.supervisor.snapshot();
                        App { inner }.analytics_observe_state(&snap.state, snap.run.as_ref());
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            if let Some(inner) = weak.upgrade() {
                App { inner }.analytics_shutdown();
            }
        });
    }

    fn analytics_observe_state(&self, state: &ServerState, run: Option<&RunInfo>) {
        let now = now_ms();
        match state {
            ServerState::Inspecting
            | ServerState::Downloading { .. }
            | ServerState::Starting { .. } => {
                let mut store = lock(&self.inner.analytics);
                if store.pending_start.is_none() {
                    store.pending_start = Some(PendingStart { began_ms: now });
                }
            }
            ServerState::Ready { .. } => {
                let (preset_id, preset_name, engine_kind) = self.resolve_run_meta(run);
                let (tx, rx) = watch::channel(false);
                let cancel_old = {
                    let mut store = lock(&self.inner.analytics);
                    if store.active_run.is_some() {
                        return;
                    }
                    let load_ms = store
                        .pending_start
                        .take()
                        .map(|p| now.saturating_sub(p.began_ms));
                    store.active_run = Some(ActiveRun {
                        started_at_ms: now,
                        preset_id,
                        preset_name: preset_name.clone(),
                        engine_kind,
                        load_ms,
                    });
                    store.hw_cancel.replace(tx)
                };
                if let Some(old) = cancel_old {
                    let _ = old.send(true);
                }
                self.spawn_hw_sampler(preset_name, rx);
            }
            ServerState::Stopping { .. } => {
                self.finish_active_run(RunEndReason::Stopped);
            }
            ServerState::Idle => {
                self.finish_active_run(RunEndReason::Stopped);
                lock(&self.inner.analytics).pending_start = None;
            }
            ServerState::Crashed { .. } => {
                self.finish_active_run(RunEndReason::Crashed);
                lock(&self.inner.analytics).pending_start = None;
            }
        }
    }

    pub(super) fn analytics_shutdown(&self) {
        self.finish_active_run(RunEndReason::Shutdown);
    }

    fn finish_active_run(&self, default_reason: RunEndReason) {
        let (finished_run, flushed_hw, cancel) = {
            let mut store = lock(&self.inner.analytics);
            let cancel = store.hw_cancel.take();
            let flushed_hw = store.hw.flush();
            let run = store.active_run.take();
            (run, flushed_hw, cancel)
        };
        if let Some(tx) = cancel {
            let _ = tx.send(true);
        }
        if let Some(hw) = flushed_hw {
            self.analytics_append(AnalyticsRecord::Hardware(hw));
        }
        if let Some(run) = finished_run {
            let reason = if default_reason == RunEndReason::Stopped && self.gw_is_switching() {
                RunEndReason::Switched
            } else {
                default_reason
            };
            self.analytics_append(AnalyticsRecord::Run(RunRecord {
                started_at_ms: run.started_at_ms,
                ended_at_ms: now_ms().max(run.started_at_ms),
                preset_id: run.preset_id,
                preset_name: run.preset_name,
                engine_kind: run.engine_kind,
                load_ms: run.load_ms,
                end_reason: reason,
            }));
        }
    }

    fn spawn_hw_sampler(&self, preset_name: String, mut cancel_rx: watch::Receiver<bool>) {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let weak = Arc::downgrade(&self.inner);
        let interval_ms = lock(&self.inner.analytics).hw_interval_ms;
        handle.spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(interval_ms));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            // Erstes Intervall abwarten, damit ein kurzer Lauf ohne Pause keinen unnötigen
            // Leerlauf-Poll erzeugt; beim Beenden wird der Rest trotzdem weggeschrieben.
            ticker.tick().await;
            let mut prev = Instant::now();
            loop {
                tokio::select! {
                    changed = cancel_rx.changed() => {
                        if changed.is_err() || *cancel_rx.borrow() {
                            break;
                        }
                    }
                    _ = ticker.tick() => {
                        let Some(inner) = weak.upgrade() else {
                            break;
                        };
                        let app = App { inner };
                        if !matches!(app.inner.supervisor.state(), ServerState::Ready { .. }) {
                            break;
                        }
                        if app.settings().analytics_retention_days == 0 {
                            prev = Instant::now();
                            continue;
                        }
                        let app_bg = app.clone();
                        let Ok(tele) = super::blocking(move || Ok(app_bg.telemetry())).await else {
                            prev = Instant::now();
                            continue;
                        };
                        let dt_s = prev.elapsed().as_secs_f64();
                        prev = Instant::now();
                        let flushed = {
                            let mut store = lock(&app.inner.analytics);
                            store.hw.push(now_ms(), dt_s, &preset_name, &tele.gpus)
                        };
                        if let Some(hw) = flushed {
                            app.analytics_append(AnalyticsRecord::Hardware(hw));
                        }
                    }
                }
            }
        });
    }

    fn resolve_run_meta(&self, run: Option<&RunInfo>) -> (Option<String>, String, String) {
        let preset_id = run.and_then(|r| r.preset_id.clone());
        let mut preset_name = run.map(|r| r.label.clone()).unwrap_or_default();
        let mut engine_kind = String::new();

        if let Some(last) = lock(&self.inner.last_preset).clone() {
            let same = preset_id
                .as_deref()
                .is_none_or(|id| id == last.id.to_string());
            if same {
                if preset_name.is_empty() {
                    preset_name = last.name.clone();
                }
                if let Ok((inst, _)) = self.install(last.engine_id) {
                    engine_kind = inst.kind;
                }
            }
        }
        if engine_kind.is_empty()
            && let Some(pid) = preset_id.as_deref().and_then(|s| s.parse::<Uuid>().ok())
            && let Some(p) = self.find_preset(pid)
        {
            if preset_name.is_empty() {
                preset_name = p.name;
            }
            if let Ok((inst, _)) = self.install(p.engine_id) {
                engine_kind = inst.kind;
            }
        }
        (preset_id, preset_name, engine_kind)
    }

    pub(super) fn analytics_record_request(&self, rec: RequestRecord) {
        self.analytics_append(AnalyticsRecord::Request(rec));
    }

    pub(super) fn analytics_record_switch(&self, rec: SwitchEventRecord) {
        self.analytics_append(AnalyticsRecord::Switch(rec));
    }

    pub(super) fn analytics_record_guard(&self, preset_name: String, event_kind: &'static str) {
        self.analytics_append(AnalyticsRecord::Guard(GuardEventRecord {
            at_ms: now_ms(),
            preset_name,
            event_kind: event_kind.into(),
        }));
    }

    fn analytics_append(&self, record: AnalyticsRecord) {
        let retention_days = self.settings().analytics_retention_days;
        if retention_days == 0 {
            return;
        }
        let Ok(line) = serde_json::to_vec(&record) else {
            return;
        };
        let path = self.analytics_path();
        let now = now_ms();

        let mut store = lock(&self.inner.analytics);
        store.records.push_back(record);
        store.approx_bytes = store.approx_bytes.saturating_add((line.len() + 1) as u64);

        let needs_compact = store.approx_bytes > MAX_FILE_BYTES
            || now.saturating_sub(store.last_compact_ms) >= COMPACT_INTERVAL_MS;
        if needs_compact {
            let s = &mut *store;
            prune_records(&mut s.records, retention_days, now);
            trim_to_cap(&mut s.records, &mut s.approx_bytes, MAX_FILE_BYTES);
            if let Ok(written) = write_jsonl_atomic(&path, &s.records) {
                s.approx_bytes = written;
                s.last_compact_ms = now;
            }
        } else {
            let _ = append_jsonl_line(&path, &line);
        }
    }

    /// Bereinigt sofort nach Änderung von `analytics_retention_days` (`STAT-002/AK2`).
    pub(super) fn analytics_apply_retention(&self, retention_days: u64) {
        if retention_days == 0 {
            return;
        }
        let path = self.analytics_path();
        let now = now_ms();
        let mut store = lock(&self.inner.analytics);
        if prune_records(&mut store.records, retention_days, now)
            && let Ok(written) = write_jsonl_atomic(&path, &store.records)
        {
            store.approx_bytes = written;
            store.last_compact_ms = now;
        }
    }

    /// Snapshot aller gespeicherten Datensätze plus laufendem Serverlauf und offenem GPU-Eimer.
    fn analytics_snapshot_records(&self, now: u64) -> Vec<AnalyticsRecord> {
        let store = lock(&self.inner.analytics);
        let mut out: Vec<AnalyticsRecord> = store.records.iter().cloned().collect();
        if let Some(active) = &store.active_run {
            out.push(AnalyticsRecord::Run(RunRecord {
                started_at_ms: active.started_at_ms,
                ended_at_ms: now.max(active.started_at_ms),
                preset_id: active.preset_id.clone(),
                preset_name: active.preset_name.clone(),
                engine_kind: active.engine_kind.clone(),
                load_ms: active.load_ms,
                end_reason: RunEndReason::Stopped,
            }));
        }
        if !store.hw.is_empty() {
            let mut preview = store.hw.clone();
            if let Some(hw) = preview.flush() {
                out.push(AnalyticsRecord::Hardware(hw));
            }
        }
        out
    }

    pub(super) fn analytics_summary(
        &self,
        range: AnalyticsRange,
        model: Option<&str>,
        day: Option<u64>,
    ) -> AnalyticsSummary {
        let now = now_ms();
        let records = self.analytics_snapshot_records(now);
        aggregate(&records, range, now, model, day)
    }

    fn analytics_recent(&self, limit: usize, model: Option<&str>) -> Vec<RequestRecord> {
        let filter = model.map(str::trim).filter(|s| !s.is_empty());
        let cap = limit.clamp(1, MAX_RECENT_LIMIT);
        let store = lock(&self.inner.analytics);
        store
            .records
            .iter()
            .rev()
            .filter_map(|r| match r {
                AnalyticsRecord::Request(req) => {
                    if let Some(f) = filter
                        && !r.matches_model(f)
                    {
                        return None;
                    }
                    Some(req.clone())
                }
                _ => None,
            })
            .take(cap)
            .collect()
    }

    fn analytics_export(
        &self,
        format: ExportFormat,
        range: AnalyticsRange,
        model: Option<&str>,
    ) -> Result<AnalyticsExport, RemoteError> {
        let now = now_ms();
        let records = self.analytics_snapshot_records(now);
        let filter = model.map(str::trim).filter(|s| !s.is_empty());
        let suffix = range.as_str();
        match format {
            ExportFormat::Csv => Ok(AnalyticsExport {
                filename: format!("infvr-statistik-{suffix}.csv"),
                mime: "text/csv;charset=utf-8".into(),
                content: export_csv(&records, range, now, filter),
            }),
            ExportFormat::Json => {
                let summary = aggregate(&records, range, now, filter, None);
                let since_ms = range.window_ms().map_or(0, |w| now.saturating_sub(w));
                let requests: Vec<&RequestRecord> = records
                    .iter()
                    .filter_map(|r| match r {
                        AnalyticsRecord::Request(req)
                            if req.at_ms >= since_ms
                                && filter.is_none_or(|f| r.matches_model(f)) =>
                        {
                            Some(req)
                        }
                        _ => None,
                    })
                    .collect();
                let payload = serde_json::json!({
                    "exported_at_ms": now,
                    "range": range,
                    "model_filter": filter,
                    "summary": summary,
                    "requests": requests,
                });
                let content = serde_json::to_string_pretty(&payload).map_err(io)?;
                Ok(AnalyticsExport {
                    filename: format!("infvr-statistik-{suffix}.json"),
                    mime: "application/json;charset=utf-8".into(),
                    content,
                })
            }
        }
    }

    fn analytics_reset(&self) -> Result<bool, RemoteError> {
        let path = self.analytics_path();
        let mut store = lock(&self.inner.analytics);
        store.records.clear();
        store.approx_bytes = 0;
        store.hw = HardwareAccumulator::new();
        store.last_compact_ms = now_ms();
        write_jsonl_atomic(&path, &store.records).map_err(io)?;
        Ok(true)
    }

    pub(super) async fn analytics_command(
        &self,
        method: &str,
        p: Value,
    ) -> Result<Value, RemoteError> {
        match method {
            "analytics.summary" => {
                #[derive(Deserialize, Default)]
                struct P {
                    #[serde(default)]
                    range: AnalyticsRange,
                    #[serde(default)]
                    model: Option<String>,
                    /// Tagesansicht: Start des gewählten Kalendertags in Millisekunden.
                    #[serde(default)]
                    day: Option<u64>,
                }
                let P { range, model, day } = if p.is_null() {
                    P::default()
                } else {
                    params(p)?
                };
                let app = self.clone();
                super::blocking(move || {
                    to_value(app.analytics_summary(range, model.as_deref(), day))
                })
                .await
            }
            "analytics.recent" => {
                #[derive(Deserialize, Default)]
                struct P {
                    #[serde(default)]
                    limit: Option<usize>,
                    #[serde(default)]
                    model: Option<String>,
                }
                let P { limit, model } = if p.is_null() {
                    P::default()
                } else {
                    params(p)?
                };
                let app = self.clone();
                super::blocking(move || {
                    to_value(app.analytics_recent(limit.unwrap_or(50), model.as_deref()))
                })
                .await
            }
            "analytics.export" => {
                #[derive(Deserialize, Default)]
                struct P {
                    #[serde(default)]
                    format: ExportFormat,
                    #[serde(default)]
                    range: Option<AnalyticsRange>,
                    #[serde(default)]
                    model: Option<String>,
                }
                let P {
                    format,
                    range,
                    model,
                } = if p.is_null() {
                    P::default()
                } else {
                    params(p)?
                };
                let app = self.clone();
                super::blocking(move || {
                    app.analytics_export(
                        format,
                        range.unwrap_or(AnalyticsRange::All),
                        model.as_deref(),
                    )
                    .and_then(to_value)
                })
                .await
            }
            "analytics.reset" => {
                #[derive(Deserialize, Default)]
                struct P {
                    #[serde(default)]
                    confirm: bool,
                }
                let P { confirm } = if p.is_null() {
                    P::default()
                } else {
                    params(p)?
                };
                if !confirm {
                    return Err(bad("Zurücksetzen der Statistik erfordert confirm: true"));
                }
                let app = self.clone();
                super::blocking(move || app.analytics_reset().and_then(to_value)).await
            }
            other => Err(bad(format!("unbekannte Methode {other:?}"))),
        }
    }
}
