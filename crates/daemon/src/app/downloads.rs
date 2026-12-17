//! Empfehlungsliste, Downloads und Preset-Vorlagen im Dienst (DL-001 bis DL-009, CMD-009,
//! ENG-028; Spec v1.10 §6 bis §8).
//!
//! Höchstens ein Auftrag lädt; weitere warten in der Reihenfolge ihres Eingangs. Das Werkzeug
//! läuft in einem eigenen Pseudo-Terminal und damit in eigener Sitzung: Endet der Dienst,
//! schließt sich das Terminal und das Werkzeug erhält SIGHUP (DL-006/AK4). Netz braucht nur
//! das Werkzeug eines vom Benutzer ausgelösten Auftrags (DL-008/AK1).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use infvr_adapters::assets::{RECOMMENDATIONS, TEMPLATES};
use infvr_adapters::container::CliRuntime;
use infvr_adapters::files::write_atomic;
use infvr_adapters::process::{signal_group, spawn_in_pty};
use infvr_adapters::syscheck::{displays, free_bytes};
use infvr_core::cmdline::CommandSpec;
use infvr_core::container::{ContainerRuntime, DEFAULT_PROGRAM};
use infvr_core::output::strip_ansi;
use infvr_core::preset::ServerPreset;
use infvr_core::recommend::{
    ActionKind, DownloadJob, DownloadState as JobState, Entry, EntryView, LayerProgress,
    RateWindow, RecommendationList, Recommendations, Recorded, SpaceVerdict, command, entry_state,
    gb, local_path, space_check, target,
};
use infvr_core::template::{PresetTemplate, TemplateFacts, instantiate};
use nix::sys::signal::Signal;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use uuid::Uuid;

use super::container::ImageParams;
use super::{App, RemoteError, bad, blocking, err, io, params, to_value};
use crate::protocol::{
    DownloadConfirm, ErrorKind, Event, TemplateInfo, TemplateList, TemplatePresetResult,
};

/// Zeilen der Ausgabe je Auftrag (DL-003/AK7, RES-001)
const LINES_KEPT: usize = 200;
const LINE_MAX: usize = 1024;
/// beendete Aufträge, die die Abfrage noch zeigt
const JOBS_KEPT: usize = 50;
/// nach dem Beenden-Signal bis zum harten Ende; zusammen unter 10 s (DL-006/AK1)
const CANCEL_GRACE: Duration = Duration::from_secs(5);
/// höchstens ein Ereignis je Sekunde (DL-005/AK3)
const TICK: Duration = Duration::from_secs(1);

/// Warteschlange und Stand der Aufträge; gehört dem Dienst (DL-003/AK4).
#[derive(Default)]
pub(super) struct DownloadQueue {
    queue: VecDeque<Task>,
    running: Option<(String, watch::Sender<bool>)>,
    jobs: Vec<DownloadJob>,
    lines: BTreeMap<String, VecDeque<String>>,
    worker: bool,
}

/// Was nach einem erfolgreichen Bezug geschieht.
pub(super) enum After {
    Nothing,
    /// ENG-028/AK1: die Installation eintragen
    Register(ImageParams),
    /// ENG-028/AK3: die Installation auf das neue Image umstellen
    Upgrade {
        id: Uuid,
        image: String,
    },
}

pub(super) struct Task {
    pub job: DownloadJob,
    pub kind: ActionKind,
    pub program: String,
    pub args: Vec<String>,
    /// mit Geheimnissen; erscheint nie in Befehl, Ausgabe oder Ereignissen (DL-008/AK2)
    pub env: BTreeMap<String, String>,
    pub secrets: Vec<String>,
    /// Ziel von Dateien und Repositories; daran wird der Fortschritt gemessen (DL-005/AK1)
    pub target: Option<PathBuf>,
    /// Modellordner, unter dem das Ziel liegt (MDL-018/AK4)
    pub dir: Option<String>,
    /// Verzeichnis, dessen freier Platz zählt; `None`: nicht ermittelbar (DL-004/AK3)
    pub space_dir: Option<PathBuf>,
    pub disk_bytes: u64,
    pub after: After,
}

enum Outcome {
    Exit(Option<infvr_adapters::process::ExitInfo>),
    Cancelled,
}

/// Programm im Suchpfad oder als Pfad (DL-003/AK2).
fn find_program(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        let p = PathBuf::from(program);
        return p.is_file().then_some(p);
    }
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|d| d.join(program))
            .find(|p| p.is_file())
    })
}

/// Summe der Dateigrößen unter einem Pfad, Teildateien des Werkzeugs eingeschlossen.
fn dir_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| dir_size(&e.path()))
        .sum()
}

fn shell_line(program: &str, args: &[String]) -> String {
    std::iter::once(program)
        .chain(args.iter().map(String::as_str))
        .map(infvr_core::shell::quote)
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate(line: &str) -> String {
    if line.len() <= LINE_MAX {
        return line.to_string();
    }
    let mut end = LINE_MAX;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", line.get(..end).unwrap_or_default())
}

fn empty_list() -> RecommendationList {
    RecommendationList {
        version: 0,
        actions: BTreeMap::new(),
        entries: Vec::new(),
    }
}

impl App {
    fn queue(&self) -> std::sync::MutexGuard<'_, DownloadQueue> {
        self.inner
            .downloads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    // --- Liste ---------------------------------------------------------------------------

    fn own_list_path(&self) -> PathBuf {
        self.inner.dirs.data.join("empfehlungen.toml")
    }

    /// Eigene Fassung vor der mitgelieferten (DL-009/AK1); eine fehlerhafte eigene wird
    /// gemeldet, die übrigen Funktionen bleiben nutzbar (DL-001/AK3).
    pub(super) fn recommendation_list(&self) -> (RecommendationList, &'static str, Vec<String>) {
        let mut notes = Vec::new();
        let shipped = match RecommendationList::from_toml(
            RECOMMENDATIONS,
            "empfehlungen.toml (mitgeliefert)",
        ) {
            Ok(l) => Some(l),
            Err(e) => {
                notes.push(e.to_string());
                None
            }
        };
        let path = self.own_list_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            match RecommendationList::from_toml(&text, &path.display().to_string()) {
                Ok(own) => {
                    // DL-009/AK3
                    if let Some(s) = shipped.as_ref().filter(|s| s.version > own.version) {
                        notes.push(format!(
                            "Die mitgelieferte Fassung {} ist neuer als die eigene ({}); recommendations.reset übernimmt sie.",
                            s.version, own.version
                        ));
                    }
                    return (own, "own", notes);
                }
                Err(e) => notes.push(format!("{e} – es gilt die mitgelieferte Fassung")),
            }
        }
        (shipped.unwrap_or_else(empty_list), "shipped", notes)
    }

    /// Programm der Container-Laufzeit: das einer Container-Installation, sonst das der
    /// Systemprüfung, sonst `docker`.
    pub(super) fn container_program(&self) -> String {
        self.installations()
            .list()
            .unwrap_or_default()
            .into_iter()
            .find_map(|i| i.container.map(|c| c.program))
            .or_else(|| self.system_env().container_programs.first().cloned())
            .unwrap_or_else(|| DEFAULT_PROGRAM.into())
    }

    /// Pfade geladener Modelle → Eintrag der Liste (DL-007/AK2)
    pub(super) fn loaded_models(&self) -> BTreeMap<String, String> {
        let (list, _, _) = self.recommendation_list();
        let records = self.records();
        list.entries
            .iter()
            .filter_map(|e| {
                let rec = records.get(&e.id).filter(|r| r.owned)?;
                let dir = self.entry_dir(e, Some(rec)).display().to_string();
                Some((local_path(e, &dir)?, e.id.clone()))
            })
            .collect()
    }

    fn records_path(&self) -> PathBuf {
        self.inner.dirs.data.join("downloads.json")
    }

    pub(super) fn records(&self) -> BTreeMap<String, Recorded> {
        std::fs::read_to_string(self.records_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Vermerk je Eintrag; überlebt einen Neustart (DL-002/AK5).
    fn record(&self, entry: &str, change: impl FnOnce(&mut Recorded)) {
        let mut all = self.records();
        let r = all.entry(entry.to_string()).or_default();
        change(r);
        if *r == Recorded::default() {
            all.remove(entry);
        }
        if let Ok(text) = serde_json::to_string_pretty(&all) {
            let _ = std::fs::create_dir_all(&self.inner.dirs.data);
            let _ = write_atomic(&self.records_path(), text.as_bytes());
        }
    }

    /// Liste mit Zustand, Pfad und freiem Platz, ermittelt ohne Netz (DL-002).
    fn recommendations(&self) -> Recommendations {
        let (list, origin, notes) = self.recommendation_list();
        let records = self.records();
        let active: BTreeSet<String> = {
            let q = self.queue();
            q.queue
                .iter()
                .map(|t| t.job.entry.clone())
                .chain(q.running.as_ref().and_then(|(id, _)| {
                    q.jobs.iter().find(|j| &j.id == id).map(|j| j.entry.clone())
                }))
                .collect()
        };
        let rt = CliRuntime::new(&self.container_program());
        let mut runtime_root: Option<Option<String>> = None;
        let entries = list
            .entries
            .iter()
            .map(|e| {
                let (present, path, free) = match e.action {
                    ActionKind::HfDownload | ActionKind::GitClone => {
                        let dir = self.entry_dir(e, records.get(&e.id));
                        let dir_s = dir.display().to_string();
                        let path = local_path(e, &dir_s);
                        let present = path.as_deref().is_some_and(|p| {
                            let p = Path::new(p);
                            if e.action == ActionKind::HfDownload {
                                p.is_file()
                            } else {
                                p.is_dir()
                            }
                        });
                        let free =
                            free_bytes(Path::new(&target(e, &dir_s).unwrap_or(dir_s.clone())));
                        (present, path.filter(|_| present), free)
                    }
                    ActionKind::DockerPull => {
                        let image = e.image.clone().unwrap_or_default();
                        let present = rt.image(&image).ok().flatten().is_some();
                        let root = runtime_root.get_or_insert_with(|| rt.root_dir()).clone();
                        let free = root.and_then(|r| free_bytes(Path::new(&r)));
                        (present, present.then_some(image), free)
                    }
                    ActionKind::ManualOnly => (false, None, None),
                };
                EntryView {
                    state: entry_state(e, active.contains(&e.id), records.get(&e.id), present),
                    owned: records
                        .get(&e.id)
                        .is_some_and(|r| r.owned && present)
                        .then_some(true),
                    entry: e.clone(),
                    path,
                    free_bytes: free,
                }
            })
            .collect();
        Recommendations {
            entries,
            origin: origin.into(),
            version: list.version,
            notes,
        }
    }

    // --- Aufträge -------------------------------------------------------------------------

    fn publish(&self, job: &DownloadJob) {
        {
            let mut q = self.queue();
            match q.jobs.iter_mut().find(|j| j.id == job.id) {
                Some(j) => *j = job.clone(),
                None => q.jobs.push(job.clone()),
            }
            let excess = q.jobs.len().saturating_sub(JOBS_KEPT);
            if excess > 0 {
                let gone: Vec<String> = q.jobs.drain(..excess).map(|j| j.id).collect();
                for id in gone {
                    q.lines.remove(&id);
                }
            }
        }
        self.inner.supervisor.emit(Event::Download {
            job: Box::new(job.clone()),
        });
    }

    fn push_line(&self, id: &str, line: &str) {
        let mut q = self.queue();
        let lines = q.lines.entry(id.to_string()).or_default();
        lines.push_back(truncate(line));
        while lines.len() > LINES_KEPT {
            lines.pop_front();
        }
    }

    fn last_lines(&self, id: &str, n: usize) -> Vec<String> {
        let q = self.queue();
        q.lines
            .get(id)
            .map(|l| l.iter().rev().take(n).rev().cloned().collect())
            .unwrap_or_default()
    }

    /// Reiht einen Auftrag ein und startet, falls keiner läuft (DL-003/AK5).
    pub(super) fn enqueue(&self, task: Task) -> Result<DownloadJob, RemoteError> {
        let job = task.job.clone();
        {
            let mut q = self.queue();
            let busy = q.queue.iter().any(|t| t.job.entry == job.entry)
                || q.running.as_ref().is_some_and(|(id, _)| {
                    q.jobs.iter().any(|j| &j.id == id && j.entry == job.entry)
                });
            if busy {
                return Err(err(
                    ErrorKind::NotAllowed,
                    format!("für „{}“ läuft oder wartet schon ein Auftrag", job.title),
                ));
            }
            q.queue.push_back(task);
        }
        self.publish(&job);
        let start = {
            let mut q = self.queue();
            !std::mem::replace(&mut q.worker, true)
        };
        if start {
            tokio::spawn(self.clone().download_worker());
        }
        Ok(job)
    }

    async fn download_worker(self) {
        loop {
            let next = {
                let mut q = self.queue();
                match q.queue.pop_front() {
                    Some(t) => {
                        let (tx, rx) = watch::channel(false);
                        q.running = Some((t.job.id.clone(), tx));
                        Some((t, rx))
                    }
                    None => {
                        q.worker = false;
                        q.running = None;
                        None
                    }
                }
            };
            let Some((task, rx)) = next else {
                return;
            };
            self.run_task(task, rx).await;
            self.queue().running = None;
        }
    }

    fn take_output(
        &self,
        task: &mut Task,
        bytes: &[u8],
        tail: &mut String,
        layers: &mut LayerProgress,
    ) {
        tail.push_str(&String::from_utf8_lossy(bytes));
        while let Some(i) = tail.find(['\n', '\r']) {
            let line: String = tail.drain(..=i).collect();
            self.take_line(task, &line, layers);
        }
        if tail.len() > 4 * LINE_MAX {
            let line = std::mem::take(tail);
            self.take_line(task, &line, layers);
        }
    }

    fn take_line(&self, task: &mut Task, line: &str, layers: &mut LayerProgress) {
        let mut clean = strip_ansi(line).trim().to_string();
        // DL-008/AK2: kein Geheimnis in Ausgabe und Ereignissen
        for s in &task.secrets {
            clean = clean.replace(s.as_str(), "***");
        }
        if clean.is_empty() {
            return;
        }
        if task.kind == ActionKind::DockerPull {
            layers.feed(&clean);
        }
        task.job.message = truncate(&clean);
        self.push_line(&task.job.id, &clean);
    }

    /// Fortschritt (DL-005): Dateien und Repositories nach der Größe am Ziel, Images nach
    /// Schichten.
    fn progress(
        &self,
        task: &mut Task,
        started: Instant,
        rate: &mut RateWindow,
        layers: &LayerProgress,
    ) {
        match &task.target {
            Some(t) => {
                let done = dir_size(t);
                let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                rate.push(ms, done);
                task.job.bytes_done = Some(done);
                task.job.bytes_total = Some(task.disk_bytes);
                task.job.speed_bps = rate.speed();
                task.job.eta_s = rate.eta(done, Some(task.disk_bytes));
            }
            None => {
                let l = layers.layers();
                task.job.layers_done = l.map(|(d, _)| d);
                task.job.layers_total = l.map(|(_, t)| t);
            }
        }
        self.publish(&task.job);
    }

    async fn run_task(&self, mut task: Task, mut cancel: watch::Receiver<bool>) {
        let entry = task.job.entry.clone();
        task.job.state = JobState::Running;
        task.job.message = "beginnt".into();
        self.record(&entry, |r| {
            r.running = true;
            r.error = None;
            r.partial = false;
            r.dir = task.dir.clone();
        });
        self.publish(&task.job);

        // DL-004/AK4: Platz beim Beginn des Auftrags
        let existing = task.target.as_deref().map_or(0, dir_size);
        let free = task.space_dir.as_deref().and_then(free_bytes);
        let reserve = self.settings().download_reserve_gb;
        match space_check(free, task.disk_bytes, existing, reserve, &task.job.target) {
            SpaceVerdict::Block(m) => return self.finish(task, JobState::Failed, m, None).await,
            SpaceVerdict::Hint(m) => {
                self.push_line(&task.job.id, &format!("Hinweis: {m}"));
                task.job.message = m;
            }
            SpaceVerdict::Ok => {}
        }
        if let Some(t) = &task.target {
            let dir = if task.kind == ActionKind::GitClone {
                t.parent().map(Path::to_path_buf)
            } else {
                Some(t.clone())
            };
            if let Some(d) = dir
                && let Err(e) = std::fs::create_dir_all(&d)
            {
                let m = format!("Ziel {} nicht anlegbar: {e}", d.display());
                return self.finish(task, JobState::Failed, m, None).await;
            }
        }
        self.push_line(&task.job.id, &format!("$ {}", task.job.command));
        let spec = CommandSpec {
            env: task.env.clone(),
            program: task.program.clone(),
            args: task.args.clone(),
            segments: Vec::new(),
        };
        let mut process = match spawn_in_pty(&spec) {
            Ok(p) => p,
            Err(e) => {
                let m = format!("{} ließ sich nicht starten: {e}", task.program);
                return self.finish(task, JobState::Failed, m, None).await;
            }
        };
        let pgid = process.pid;
        let started = Instant::now();
        let mut rate = RateWindow::default();
        let mut layers = LayerProgress::default();
        let mut tail = String::new();
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        tick.tick().await;
        let mut cancel_open = true;
        let outcome = loop {
            tokio::select! {
                chunk = process.output.recv() => match chunk {
                    Some(bytes) => self.take_output(&mut task, &bytes, &mut tail, &mut layers),
                    None => break Outcome::Exit((&mut process.exit).await.ok()),
                },
                exit = &mut process.exit => {
                    while let Ok(bytes) = process.output.try_recv() {
                        self.take_output(&mut task, &bytes, &mut tail, &mut layers);
                    }
                    break Outcome::Exit(exit.ok());
                }
                _ = tick.tick() => self.progress(&mut task, started, &mut rate, &layers),
                changed = cancel.changed(), if cancel_open => {
                    if changed.is_err() {
                        cancel_open = false;
                    } else if *cancel.borrow() {
                        let _ = signal_group(pgid, Signal::SIGTERM);
                        if tokio::time::timeout(CANCEL_GRACE, &mut process.exit).await.is_err() {
                            let _ = signal_group(pgid, Signal::SIGKILL);
                            let _ = tokio::time::timeout(CANCEL_GRACE, &mut process.exit).await;
                        }
                        break Outcome::Cancelled;
                    }
                }
            }
        };
        let rest = std::mem::take(&mut tail);
        self.take_line(&mut task, &rest, &mut layers);
        self.progress(&mut task, started, &mut rate, &layers);
        match outcome {
            Outcome::Cancelled => {
                let m = "abgebrochen; vorhandene Teile bleiben bis downloads.remove_partial"
                    .to_string();
                self.finish(task, JobState::Cancelled, m, None).await;
            }
            Outcome::Exit(Some(info)) if info.code == Some(0) => {
                let digest = layers.digest.clone();
                self.finish(task, JobState::Done, String::new(), digest)
                    .await;
            }
            Outcome::Exit(info) => {
                let cause = match info {
                    Some(i) => match (i.code, i.signal) {
                        (Some(c), _) => format!("Exit-Code {c}"),
                        (None, Some(s)) => format!("Signal {s}"),
                        _ => "unbekanntem Ende".into(),
                    },
                    None => "unbekanntem Ende".into(),
                };
                let last = self.last_lines(&task.job.id, 3).join(" | ");
                let m = format!("{} endete mit {cause}: {last}", task.program);
                self.finish(task, JobState::Failed, m, None).await;
            }
        }
    }

    async fn finish(
        &self,
        mut task: Task,
        state: JobState,
        message: String,
        digest: Option<String>,
    ) {
        let entry = task.job.entry.clone();
        let mut state = state;
        let mut message = message;
        if state == JobState::Done {
            let after = std::mem::replace(&mut task.after, After::Nothing);
            let app = self.clone();
            let done = blocking(move || app.after_download(after)).await;
            match done {
                Ok(m) => message = m.unwrap_or_else(|| "fertig".into()),
                Err(e) => {
                    state = JobState::Failed;
                    message = format!("geladen, aber nicht eingetragen: {}", e.message);
                }
            }
            if state == JobState::Done {
                // DL-007/AK5: die Vorlagen zum Eintrag anbieten
                task.job.templates = self.templates_for_entry(&entry);
                if task.kind == ActionKind::HfDownload {
                    self.inner.supervisor.emit(Event::CatalogChanged);
                }
            }
        }
        self.record(&entry, |r| {
            r.running = false;
            match state {
                JobState::Done => {
                    r.partial = false;
                    r.error = None;
                    r.owned = true;
                    if digest.is_some() {
                        r.digest = digest.clone();
                    }
                }
                JobState::Cancelled => r.partial = true,
                JobState::Failed => r.error = Some(message.clone()),
                JobState::Queued | JobState::Running => {}
            }
        });
        if !message.is_empty() {
            self.push_line(&task.job.id, &message);
            task.job.message = message;
        }
        task.job.state = state;
        task.job.speed_bps = None;
        task.job.eta_s = None;
        self.publish(&task.job);
    }

    /// Nach dem Bezug: Installation eintragen oder umstellen (ENG-028/AK1, AK3).
    fn after_download(&self, after: After) -> Result<Option<String>, RemoteError> {
        match after {
            After::Nothing => Ok(None),
            After::Register(p) => {
                let v = self.register_image(p)?;
                let name = v
                    .pointer("/installation/name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                Ok(Some(format!("geladen und als „{name}“ eingetragen")))
            }
            After::Upgrade { id, image } => self.container_upgrade_finish(id, &image).map(Some),
        }
    }

    /// Auftrag für einen Eintrag der Liste (DL-003). Ohne `confirm` nennt die Antwort Quelle,
    /// Größe und Ziel und lädt nichts (DL-003/AK3).
    fn download_start(&self, entry_id: &str, confirm: bool) -> Result<Value, RemoteError> {
        let (list, _, _) = self.recommendation_list();
        // DL-001/AK6: nur, was in der Liste steht
        let entry = list.entry(entry_id).ok_or_else(|| {
            bad(format!(
                "„{entry_id}“ steht nicht in der Empfehlungsliste; geladen wird nur, was dort steht"
            ))
        })?;
        if entry.action == ActionKind::ManualOnly {
            return Err(err(
                ErrorKind::NotAllowed,
                format!(
                    "„{}“ lässt sich nicht laden, es gibt nur die Quelle {}",
                    entry.title, entry.source_url
                ),
            ));
        }
        let records = self.records();
        let rec = records.get(entry_id);
        let dir = self.entry_dir(entry, rec);
        let dir_s = dir.display().to_string();
        // DL-007/AK3: eigene Dateien des Benutzers im Modellordner bleiben seine
        if !rec.is_some_and(Recorded::begun)
            && let Some(path) = local_path(entry, &dir_s).filter(|p| Path::new(p).exists())
        {
            return Err(err(
                ErrorKind::NotAllowed,
                format!("„{}“ liegt schon unter {path}", entry.title),
            ));
        }
        let program = self.container_program();
        let cmd =
            command(&list, entry, &dir_s, &program).map_err(|e| err(ErrorKind::NotAllowed, e))?;
        let target_path = target(entry, &dir_s).map(PathBuf::from);
        let line = shell_line(&cmd.program, &cmd.args);
        let rt = CliRuntime::new(&program);
        let root = (entry.action == ActionKind::DockerPull)
            .then(|| rt.root_dir())
            .flatten();
        let target_text = match &target_path {
            Some(t) => t.display().to_string(),
            None => match &root {
                Some(r) => format!("Ablage von {program} ({r})"),
                None => format!("Ablage von {program}"),
            },
        };
        let size = entry.disk_bytes.unwrap_or(0);
        if !confirm {
            // UI-007/AK2: freier Platz dort, wo die Daten landen
            let free = target_path
                .as_deref()
                .map(|t| t.parent().unwrap_or(t).to_path_buf())
                .or_else(|| root.clone().map(PathBuf::from))
                .and_then(|p| free_bytes(&p).or_else(|| free_bytes(&dir)));
            let confirm = DownloadConfirm {
                entry: entry.id.clone(),
                title: entry.title.clone(),
                source: entry.source_url.clone(),
                size_bytes: size,
                size: gb(size),
                target: target_text,
                command: line,
                free_bytes: free,
            };
            return Ok(json!({ "confirm": confirm }));
        }
        // DL-003/AK2: Werkzeug vorhanden?
        if find_program(&cmd.program).is_none() {
            return Err(err(
                ErrorKind::NotAllowed,
                format!("Werkzeug {} nicht gefunden – {}", cmd.program, cmd.hint),
            ));
        }
        // DL-008/AK2: Zugangstoken aus dem Schlüsselbund über die Umgebung
        let mut env = BTreeMap::new();
        let mut secrets = Vec::new();
        for (var, name) in &cmd.secret_env {
            if let Ok(Some(value)) = self.inner.secrets.get(name)
                && !value.is_empty()
            {
                env.insert(var.clone(), value.clone());
                secrets.push(value);
            }
        }
        let task = Task {
            job: new_job(&entry.id, &entry.title, &line, &target_text),
            kind: entry.action,
            program: cmd.program,
            args: cmd.args,
            env,
            secrets,
            space_dir: target_path.clone().or(root.map(PathBuf::from)),
            dir: target_path.is_some().then(|| dir_s.clone()),
            target: target_path,
            disk_bytes: size,
            // ENG-028/AK1: ein Image gleich als Installation eintragen
            after: entry
                .image
                .as_deref()
                .filter(|_| entry.action == ActionKind::DockerPull)
                .and_then(|image| self.register_after_pull(&entry.engine, image))
                .map_or(After::Nothing, After::Register),
        };
        to_value(self.enqueue(task)?)
    }

    fn download_cancel(&self, id: &str) -> Result<Value, RemoteError> {
        let queued = {
            let mut q = self.queue();
            if let Some(i) = q.queue.iter().position(|t| t.job.id == id) {
                q.queue.remove(i).map(|t| t.job)
            } else if let Some((running, tx)) = &q.running
                && running == id
            {
                let _ = tx.send(true);
                return Ok(json!({ "cancelling": id }));
            } else {
                None
            }
        };
        let mut job = queued.ok_or_else(|| {
            err(
                ErrorKind::NotAllowed,
                format!("kein laufender oder wartender Auftrag {id}"),
            )
        })?;
        job.state = JobState::Cancelled;
        job.message = "abgebrochen, bevor er begann".into();
        self.publish(&job);
        to_value(job)
    }

    fn entry_of(&self, entry_id: &str) -> Result<Entry, RemoteError> {
        let (list, _, _) = self.recommendation_list();
        list.entry(entry_id)
            .cloned()
            .ok_or_else(|| bad(format!("„{entry_id}“ steht nicht in der Empfehlungsliste")))
    }

    fn entry_active(&self, entry_id: &str) -> bool {
        let q = self.queue();
        q.queue.iter().any(|t| t.job.entry == entry_id)
            || q.running
                .as_ref()
                .is_some_and(|(id, _)| q.jobs.iter().any(|j| &j.id == id && j.entry == entry_id))
    }

    /// Unvollständige Teile entfernen; nennt den frei werdenden Platz (DL-006/AK3).
    fn download_remove_partial(&self, entry_id: &str) -> Result<Value, RemoteError> {
        let entry = self.entry_of(entry_id)?;
        if self.entry_active(entry_id) {
            return Err(err(
                ErrorKind::NotAllowed,
                "ein Auftrag für den Eintrag läuft oder wartet",
            ));
        }
        let rec = self.records().get(entry_id).cloned().unwrap_or_default();
        if !(rec.partial || rec.running || rec.error.is_some()) {
            return Err(err(
                ErrorKind::NotAllowed,
                format!("„{}“ ist nicht unvollständig", entry.title),
            ));
        }
        let dir_s = self.own_dir(&entry, &rec);
        let (freed, message) = match entry.action {
            ActionKind::HfDownload => {
                let t = PathBuf::from(target(&entry, &dir_s).unwrap_or_default());
                let file = PathBuf::from(local_path(&entry, &dir_s).unwrap_or_default());
                let cache = t.join(".cache");
                let freed = dir_size(&file) + dir_size(&cache);
                let _ = std::fs::remove_file(&file);
                let _ = std::fs::remove_dir_all(&cache);
                (freed, format!("Teile unter {} entfernt", t.display()))
            }
            ActionKind::GitClone => {
                let t = PathBuf::from(target(&entry, &dir_s).unwrap_or_default());
                let freed = dir_size(&t);
                let _ = std::fs::remove_dir_all(&t);
                (freed, format!("{} entfernt", t.display()))
            }
            ActionKind::DockerPull | ActionKind::ManualOnly => (
                0,
                "Teile eines Images verwaltet die Container-Laufzeit selbst".to_string(),
            ),
        };
        self.record(entry_id, |r| {
            r.partial = false;
            r.running = false;
            r.error = None;
        });
        Ok(json!({ "freed_bytes": freed, "freed": gb(freed), "message": message }))
    }

    /// Ein geladenes Modell löschen: nur Eigenes, nur mit Rückfrage, nicht solange das
    /// laufende Preset es nutzt (DL-007/AK3, AK4).
    fn download_delete(&self, entry_id: &str, confirm: bool) -> Result<Value, RemoteError> {
        let entry = self.entry_of(entry_id)?;
        let rec = self.records().get(entry_id).cloned().unwrap_or_default();
        if !rec.owned {
            return Err(err(
                ErrorKind::NotAllowed,
                format!(
                    "„{}“ hat InfVR nicht selbst geladen; gelöscht wird nur Eigenes",
                    entry.title
                ),
            ));
        }
        let dir_s = self.own_dir(&entry, &rec);
        let path = match entry.action {
            ActionKind::HfDownload | ActionKind::GitClone => local_path(&entry, &dir_s),
            ActionKind::DockerPull | ActionKind::ManualOnly => None,
        }
        .ok_or_else(|| {
            err(
                ErrorKind::NotAllowed,
                "Images entfernt die Aktion an der Installation (engines.previous.remove)",
            )
        })?;
        if let Some(run) = self.inner.supervisor.snapshot().run {
            let settings = run
                .settings
                .as_ref()
                .and_then(|s| serde_json::to_string(s).ok())
                .unwrap_or_default();
            let active = !matches!(
                self.inner.supervisor.state().kind(),
                infvr_core::state::StateKind::Idle | infvr_core::state::StateKind::Crashed
            );
            if active && (run.command_line.contains(&path) || settings.contains(&path)) {
                return Err(err(
                    ErrorKind::NotAllowed,
                    format!("{path} nutzt der laufende Server; erst beenden"),
                ));
            }
        }
        let size = dir_size(Path::new(&path));
        if !confirm {
            return Ok(
                json!({ "confirm": { "path": path, "size_bytes": size, "size": gb(size) } }),
            );
        }
        let p = Path::new(&path);
        let removed = if p.is_dir() {
            std::fs::remove_dir_all(p)
        } else {
            std::fs::remove_file(p)
        };
        removed.map_err(io)?;
        self.record(entry_id, |r| *r = Recorded::default());
        self.inner.supervisor.emit(Event::CatalogChanged);
        Ok(json!({ "freed_bytes": size, "freed": gb(size), "path": path }))
    }

    /// Ein Auftrag läuft oder wartet: Der Dienst bleibt, auch ohne Oberfläche (DL-003/AK4).
    pub(crate) fn downloads_busy(&self) -> bool {
        let q = self.queue();
        q.running.is_some() || !q.queue.is_empty()
    }

    fn downloads(&self) -> Vec<DownloadJob> {
        let q = self.queue();
        q.jobs
            .iter()
            .map(|j| {
                let mut j = j.clone();
                j.lines = q
                    .lines
                    .get(&j.id)
                    .map(|l| l.iter().cloned().collect())
                    .unwrap_or_default();
                j
            })
            .collect()
    }

    // --- Vorlagen --------------------------------------------------------------------------

    fn own_templates_dir(&self) -> PathBuf {
        self.inner.dirs.data.join("vorlagen")
    }

    /// Mitgelieferte und eigene Vorlagen; eine eigene mit gleicher Kennung geht vor
    /// (CMD-009/AK1).
    pub(super) fn templates(&self) -> TemplateList {
        let mut by_id: BTreeMap<String, TemplateInfo> = BTreeMap::new();
        let mut errors = Vec::new();
        for (file, text) in TEMPLATES {
            match PresetTemplate::from_toml(text, file) {
                Ok(t) => {
                    by_id.insert(
                        t.id.clone(),
                        TemplateInfo {
                            template: t,
                            origin: "shipped".into(),
                            file: file.into(),
                        },
                    );
                }
                Err(e) => errors.push(e),
            }
        }
        let mut own: Vec<PathBuf> = std::fs::read_dir(self.own_templates_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        own.sort();
        for path in own {
            let file = path.display().to_string();
            match std::fs::read_to_string(&path)
                .map_err(|e| format!("{file}: {e}"))
                .and_then(|t| PresetTemplate::from_toml(&t, &file))
            {
                Ok(t) => {
                    by_id.insert(
                        t.id.clone(),
                        TemplateInfo {
                            template: t,
                            origin: "own".into(),
                            file,
                        },
                    );
                }
                Err(e) => errors.push(e),
            }
        }
        TemplateList {
            templates: by_id.into_values().collect(),
            errors,
        }
    }

    fn templates_for_entry(&self, entry: &str) -> Vec<String> {
        self.templates()
            .templates
            .into_iter()
            .filter(|t| t.template.entry.as_deref() == Some(entry))
            .map(|t| t.template.id)
            .collect()
    }

    /// Bildschirm an der gewählten GPU (CMD-009/AK3): die genannte Karte, sonst die einzige
    /// mit Anschlüssen; sonst nicht ermittelbar.
    fn display_fact(&self, card: Option<&str>) -> (Option<bool>, String) {
        let env = self.system_env();
        let all = displays(&env);
        let mut cards: Vec<&str> = all.iter().map(|d| d.card.as_str()).collect();
        cards.dedup();
        // bei mehreren GPUs ohne Angabe: die Karte der GPU mit dem ersten Render-Gerät, auf
        // der der Server rechnet (wie `{render}`), über /dev/dri/by-path
        let mut via = String::new();
        let card = match card {
            Some(c) => c.to_string(),
            None if cards.len() == 1 => cards.first().map(|c| c.to_string()).unwrap_or_default(),
            None if cards.is_empty() => {
                return (None, "keine Anschlüsse im sysfs gefunden".into());
            }
            None => match infvr_adapters::syscheck::card_of_render(&env, 0) {
                Some((c, render)) if cards.contains(&c.as_str()) => {
                    via = format!("; Karte der GPU mit {render}");
                    c
                }
                _ => {
                    return (
                        None,
                        format!("mehrere GPUs ({}); Karte angeben", cards.join(", ")),
                    );
                }
            },
        };
        let own: Vec<_> = all.iter().filter(|d| d.card == card).collect();
        if own.is_empty() {
            return (None, format!("keine Anschlüsse von {card} gefunden"));
        }
        let connected: Vec<&str> = own
            .iter()
            .filter(|d| d.connected)
            .map(|d| d.connector.as_str())
            .collect();
        if connected.is_empty() {
            (Some(false), format!("kein Bildschirm an {card}{via}"))
        } else {
            (
                Some(true),
                format!("Bildschirm an {card} ({}){via}", connected.join(", ")),
            )
        }
    }

    /// Preset aus einer Vorlage anlegen (CMD-009/AK2 bis AK6).
    /// Legt ein Preset aus einer Vorlage an; dazu, ob die Vorlage Standard-Ziel ist (CMD-009/AK9).
    fn preset_from_template(
        &self,
        p: TemplatePresetParams,
    ) -> Result<(TemplatePresetResult, bool), RemoteError> {
        let info = self
            .templates()
            .templates
            .into_iter()
            .find(|t| t.template.id == p.template)
            .ok_or_else(|| {
                bad(format!(
                    "das mitgelieferte Template „{}“ gibt es nicht",
                    p.template
                ))
            })?;
        let t = info.template;
        let inst = self
            .installations()
            .get(p.installation)
            .map_err(io)?
            .ok_or_else(|| bad("Installation nicht gefunden"))?;
        if inst.kind != t.engine {
            return Err(bad(format!(
                "das Template ist für {} gedacht, die Installation ist {}",
                t.engine, inst.kind
            )));
        }
        let adapter = infvr_adapters::engines::by_kind(&inst.kind)
            .ok_or_else(|| bad(format!("kein Adapter für {}", inst.kind)))?;
        let schema = self.schema_of(&inst, adapter.as_ref())?;
        let entry_id = p.entry.clone().or_else(|| t.entry.clone());
        let model_path = entry_id.as_deref().and_then(|id| {
            let entry = self.entry_of(id).ok()?;
            let dir = self.entry_dir(&entry, self.records().get(id));
            let path = local_path(&entry, &dir.display().to_string())?;
            Path::new(&path).is_file().then_some(path)
        });
        // ein vorhandenes Modell des Benutzers geht dem Eintrag der Liste vor (START-003/AK1)
        let model_path = p.model_path.clone().or(model_path);
        let (display_on_gpu, display_detail) = self.display_fact(p.card.as_deref());
        let facts = TemplateFacts {
            display_on_gpu,
            display_detail,
            model_path: model_path.clone(),
        };
        let r = instantiate(&t, &facts, &schema);
        let mut preset = ServerPreset::new(
            Uuid::new_v4(),
            p.name.clone().unwrap_or_else(|| t.title.clone()),
            inst.id,
        );
        preset.settings = r.settings;
        // MDL-012: dem Katalogeintrag zuordnen, wo die Engine das Modell als Eintrag führt; die
        // Modellauswahl zeigt es dann
        if matches!(
            adapter.profile().model_names,
            infvr_core::gateway::ModelNames::Instances { model: Some(_), .. }
        ) {
            preset.settings.model_ref = model_path;
            self.associate(&mut preset.settings);
        }
        preset.schema_version_snapshot = inst.detected_version.clone();
        preset.provisional = r.provisional;
        preset.template = Some(t.id.clone());
        preset.guard = r.guard;
        // CMD-009/AK10: der Modellname der Vorlage, sofern frei, sonst nach GW-003/AK6
        let others = self.presets().list().presets;
        if let Some(name) = &t.model_name {
            self.give_this_name(&mut preset, name, &others);
        }
        self.give_name(&mut preset, &others);
        self.presets().save(&preset).map_err(io)?;
        let mut notes = r.notes;
        if !t.checked {
            notes.push(format!(
                "Werte auf diesem Rechner ungeprüft; Quelle: {}",
                t.source
            ));
        }
        Ok((
            TemplatePresetResult {
                preset,
                decided_by: r.decided_by,
                unset: r.unset,
                deviations: r.deviations,
                notes,
            },
            t.default_target == Some(true),
        ))
    }

    // --- Befehle ---------------------------------------------------------------------------

    pub(super) async fn downloads_command(
        &self,
        method: &str,
        p: Value,
    ) -> Result<Value, RemoteError> {
        let app = self.clone();
        match method {
            "recommendations.list" => blocking(move || to_value(app.recommendations())).await,
            "recommendations.get" => blocking(move || {
                let (list, origin, notes) = app.recommendation_list();
                let text = match origin {
                    "own" => std::fs::read_to_string(app.own_list_path()).map_err(io)?,
                    _ => RECOMMENDATIONS.to_string(),
                };
                Ok(json!({ "text": text, "origin": origin, "version": list.version, "notes": notes }))
            })
            .await,
            // DL-009/AK2: gespeichert wird nur eine gültige Fassung
            "recommendations.save" => {
                #[derive(Deserialize)]
                struct P {
                    text: String,
                }
                let P { text } = params(p)?;
                blocking(move || {
                    let path = app.own_list_path();
                    RecommendationList::from_toml(&text, &path.display().to_string()).map_err(bad)?;
                    std::fs::create_dir_all(&app.inner.dirs.data).map_err(io)?;
                    write_atomic(&path, text.as_bytes()).map_err(io)?;
                    to_value(app.recommendations())
                })
                .await
            }
            "recommendations.reset" => blocking(move || {
                let path = app.own_list_path();
                if path.exists() {
                    std::fs::remove_file(&path).map_err(io)?;
                }
                to_value(app.recommendations())
            })
            .await,
            "downloads.start" => {
                #[derive(Deserialize)]
                struct P {
                    entry: String,
                    #[serde(default)]
                    confirm: bool,
                }
                let P { entry, confirm } = params(p)?;
                // prüft Werkzeug und Laufzeit: außerhalb der Ereignisschleife
                let handle = tokio::runtime::Handle::current();
                blocking(move || {
                    let _guard = handle.enter();
                    app.download_start(&entry, confirm)
                })
                .await
            }
            "downloads.cancel" => {
                #[derive(Deserialize)]
                struct P {
                    id: String,
                }
                let P { id } = params(p)?;
                self.download_cancel(&id)
            }
            "downloads.remove_partial" => {
                #[derive(Deserialize)]
                struct P {
                    entry: String,
                }
                let P { entry } = params(p)?;
                blocking(move || app.download_remove_partial(&entry)).await
            }
            "downloads.delete" => {
                #[derive(Deserialize)]
                struct P {
                    entry: String,
                    #[serde(default)]
                    confirm: bool,
                }
                let P { entry, confirm } = params(p)?;
                blocking(move || app.download_delete(&entry, confirm)).await
            }
            "downloads.list" => to_value(self.downloads()),
            "templates.list" => blocking(move || to_value(app.templates())).await,
            "templates.preset" => {
                let p: TemplatePresetParams = params(p)?;
                let made = blocking(move || app.preset_from_template(p)).await;
                self.gw_invalidate();
                let (mut r, default_target) = made?;
                // CMD-009/AK9: Standard-Ziel nur, solange der feste Modellname keins hat
                let target = self.gw_target().await;
                if default_target && target.target.is_none() && target.target_missing.is_none() {
                    self.gw_set_target(Some(r.preset.id), false).await?;
                    r.notes.push(format!(
                        "Ziel des festen Modellnamens „{}“ ist jetzt dieses Template",
                        target.fixed_name
                    ));
                }
                to_value(r)
            }
            other => Err(bad(format!("unbekannter Befehl {other}"))),
        }
    }
}

/// Parameter von `templates.preset`.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct TemplatePresetParams {
    pub template: String,
    pub installation: Uuid,
    /// Eintrag der Liste mit der Modelldatei; ohne Angabe der der Vorlage
    #[serde(default)]
    pub entry: Option<String>,
    /// gewählte GPU als Karte des sysfs, etwa `card1` (CMD-009/AK3)
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    /// vorhandene Modelldatei, etwa aus dem Katalog
    #[serde(default)]
    pub model_path: Option<String>,
}

/// Neuer Auftrag im Zustand „wartet“.
pub(super) fn new_job(entry: &str, title: &str, command: &str, target: &str) -> DownloadJob {
    DownloadJob {
        id: Uuid::new_v4().simple().to_string(),
        entry: entry.into(),
        title: title.into(),
        state: JobState::Queued,
        bytes_done: None,
        bytes_total: None,
        layers_done: None,
        layers_total: None,
        speed_bps: None,
        eta_s: None,
        message: "wartet".into(),
        command: command.into(),
        target: target.into(),
        templates: Vec::new(),
        lines: Vec::new(),
    }
}
