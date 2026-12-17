//! Protokoll des Server-Modus im Terminal (DIST-021, E-031).
//!
//! Übersetzt den Ereignisstrom, den auch die Oberfläche liest (PROC-011), in einzelne
//! Zeilen `HH:MM:SS [bereich] Text`. Ändert nichts am Ablauf; läuft auf einem eigenen
//! Strang, sodass ein langsames Terminal weder Engine noch Dienst aufhält (AK8).

use std::collections::HashMap;
use std::io::Write;

use infvr_core::gateway::Stage;
use infvr_core::recommend::{DownloadJob, DownloadState};
use infvr_core::state::ServerState;
use infvr_daemon::protocol::{
    ControlEvent, Event, GatewayState, GatewayStatus, JobState, JobView, RunInfo, SwitchResult,
};
use tokio::sync::broadcast;

/// Bereich und Text einer Zeile (AK1).
pub type Zeile = (&'static str, String);

/// Längste unvollständige Zeile der gespiegelten Ausgabe, bevor sie trotzdem erscheint.
const MAX_TEIL: usize = 4096;
/// So viele Downloads merkt sich das Protokoll höchstens.
const MAX_DOWNLOADS: usize = 200;

/// Zustand des Protokolls: was zuletzt gemeldet wurde, damit nur Wechsel Zeilen ergeben.
#[derive(Debug, Default)]
pub struct Protokoll {
    ausgabe: bool,
    state: Option<String>,
    stage: Option<String>,
    listen: Option<String>,
    switch: Option<String>,
    switches: HashMap<String, &'static str>,
    job: Option<(String, String)>,
    downloads: HashMap<String, DownloadState>,
    out: String,
    job_out: String,
}

impl Protokoll {
    /// `ausgabe`: Ausgabe von Engine und Bezug spiegeln (AK7). `state`: Zustand beim Start,
    /// der keine eigene Zeile bekommt.
    pub fn new(ausgabe: bool, state: &ServerState) -> Protokoll {
        Protokoll {
            ausgabe,
            state: Some(state_key(state)),
            ..Protokoll::default()
        }
    }

    /// Zeilen zu einem Ereignis. `run`: Angaben des gestarteten Servers, wenn bekannt.
    pub fn event(&mut self, event: &Event, run: Option<&RunInfo>) -> Vec<Zeile> {
        match event {
            Event::State { state } => self.state(state, run),
            Event::Resync { snapshot } => self.state(&snapshot.state, snapshot.run.as_ref()),
            Event::Gateway { status } => self.gateway(status),
            Event::Job { job } => self.job(job.as_ref()),
            Event::Download { job } => self.download(job),
            Event::Notice { message, .. } => vec![("server", one_line(message))],
            Event::Control { event } => vec![("steuerung", control(event))],
            Event::Output { text } if self.ausgabe => mirror(&mut self.out, text, "engine-ausgabe"),
            Event::JobOutput { text } if self.ausgabe => {
                mirror(&mut self.job_out, text, "bezug-ausgabe")
            }
            _ => Vec::new(),
        }
    }

    /// AK3: Wechsel des Zustands des Engine-Servers.
    fn state(&mut self, s: &ServerState, run: Option<&RunInfo>) -> Vec<Zeile> {
        let key = state_key(s);
        let changed = self.state.as_deref() != Some(key.as_str());
        let mut lines = Vec::new();
        match s {
            ServerState::Starting { pid, stage, .. } => {
                if changed {
                    let label = run.map(|r| r.label.as_str()).filter(|l| !l.is_empty());
                    lines.push((
                        "engine",
                        match label {
                            Some(l) => format!("startet {l} (PID {pid})"),
                            None => format!("startet (PID {pid})"),
                        },
                    ));
                    if let Some(r) = run.filter(|r| !r.command_line.is_empty()) {
                        lines.push(("engine", format!("Befehl: {}", r.command_line)));
                    }
                    self.stage = None;
                }
                if !stage.is_empty() && self.stage.as_deref() != Some(stage.as_str()) {
                    lines.push(("engine", format!("Schritt: {}", one_line(stage))));
                    self.stage = Some(stage.clone());
                }
            }
            _ if !changed => {}
            ServerState::Idle => lines.push(("engine", "untätig".into())),
            ServerState::Inspecting => lines.push(("engine", "prüft vor dem Start".into())),
            ServerState::Downloading { current_file, .. } => lines.push((
                "engine",
                match current_file {
                    Some(f) => format!("lädt das Modell herunter: {f}"),
                    None => "lädt das Modell herunter".into(),
                },
            )),
            ServerState::Ready { endpoint_url, .. } => {
                lines.push(("engine", format!("bereit: {endpoint_url}")));
            }
            ServerState::Stopping { escalated, .. } => lines.push((
                "engine",
                if *escalated {
                    "wird beendet: reagiert nicht, wird hart beendet".into()
                } else {
                    "wird beendet".into()
                },
            )),
            ServerState::Crashed {
                exit_code,
                signal,
                last_error,
            } => {
                let how = match (exit_code, signal) {
                    (_, Some(sig)) => format!("Signal {sig}"),
                    (Some(code), None) => format!("Exit-Code {code}"),
                    (None, None) => "ohne Exit-Code".into(),
                };
                let mut text = format!("abgestürzt ({how})");
                if !last_error.trim().is_empty() {
                    text.push_str(": ");
                    text.push_str(&one_line(last_error));
                }
                lines.push(("engine", text));
            }
        }
        self.state = Some(key);
        lines
    }

    /// AK4: Lauschen des Modell-Endpunkts und Modellwechsel.
    fn gateway(&mut self, g: &GatewayStatus) -> Vec<Zeile> {
        let mut lines = Vec::new();
        let listen = match (&g.error, &g.address) {
            (Some(e), _) => format!("lauscht nicht: {}", one_line(e)),
            (None, Some(a)) if g.enabled => format!("lauscht auf {a}"),
            _ => "ausgeschaltet".into(),
        };
        if self.listen.as_deref() != Some(listen.as_str()) {
            lines.push(("endpunkt", listen.clone()));
            self.listen = Some(listen);
        }
        let mut seen = HashMap::new();
        for r in &g.history {
            let key = format!("{}|{}|{}", r.at, r.trigger, r.to);
            let tag = match &r.result {
                SwitchResult::Running => "läuft",
                SwitchResult::Ok => "ok",
                SwitchResult::Failed { .. } => "fehler",
            };
            let before = self.switches.get(&key).copied();
            if before != Some(tag) {
                if before.is_none() {
                    lines.push((
                        "endpunkt",
                        format!(
                            "Modellwechsel: Anfrage nach „{}“, {} → {}",
                            r.trigger,
                            r.from.as_deref().unwrap_or("kein Modell"),
                            r.to
                        ),
                    ));
                }
                let took = r.duration_ms.map_or_else(String::new, |ms| {
                    format!(" nach {}.{} s", ms / 1000, (ms % 1000) / 100)
                });
                match &r.result {
                    SwitchResult::Running => {}
                    SwitchResult::Ok => {
                        lines.push((
                            "endpunkt",
                            format!("Modellwechsel zu {} fertig{took}", r.to),
                        ));
                    }
                    SwitchResult::Failed { message } => lines.push((
                        "endpunkt",
                        format!(
                            "Modellwechsel zu {} gescheitert{took}: {}",
                            r.to,
                            one_line(message)
                        ),
                    )),
                }
            }
            seen.insert(key, tag);
        }
        self.switches = seen;
        if let GatewayState::Switching { to, stage } = &g.state {
            let key = format!("{to}|{stage:?}");
            if self.switch.as_deref() != Some(key.as_str()) {
                lines.push((
                    "endpunkt",
                    format!("Modellwechsel zu {to}: {}", stage_text(*stage)),
                ));
                self.switch = Some(key);
            }
        } else {
            self.switch = None;
        }
        lines
    }

    /// AK5: Bezug oder Aktualisierung einer Engine.
    fn job(&mut self, job: Option<&JobView>) -> Vec<Zeile> {
        let Some(j) = job else {
            return Vec::new();
        };
        let key = match &j.state {
            JobState::Running { step, .. } => step.to_string(),
            JobState::Succeeded { .. } => "ok".into(),
            JobState::Failed { .. } => "fehler".into(),
            JobState::Cancelled => "abgebrochen".into(),
        };
        let before = self
            .job
            .as_ref()
            .filter(|(id, _)| *id == j.id)
            .map(|(_, k)| k.clone());
        if before.as_deref() == Some(key.as_str()) {
            return Vec::new();
        }
        let mut lines = Vec::new();
        if before.is_none() {
            lines.push((
                "bezug",
                format!("beginnt: {} ({}, {})", j.title, j.engine, j.variant),
            ));
        }
        lines.push((
            "bezug",
            match &j.state {
                JobState::Running {
                    step,
                    step_count,
                    step_title,
                } => format!("Schritt {step}/{step_count}: {step_title}"),
                JobState::Succeeded { installation_id } => {
                    format!("fertig: {} (Installation {installation_id})", j.title)
                }
                JobState::Failed { message } => {
                    format!("gescheitert: {}: {}", j.title, one_line(message))
                }
                JobState::Cancelled => format!("abgebrochen: {}", j.title),
            },
        ));
        self.job = Some((j.id.clone(), key));
        lines
    }

    /// AK5: Download der Empfehlungsliste; nur Wechsel des Zustands, kein Fortschritt.
    fn download(&mut self, d: &DownloadJob) -> Vec<Zeile> {
        if self.downloads.get(&d.id) == Some(&d.state) {
            return Vec::new();
        }
        if self.downloads.len() >= MAX_DOWNLOADS {
            self.downloads
                .retain(|_, s| matches!(s, DownloadState::Queued | DownloadState::Running));
        }
        self.downloads.insert(d.id.clone(), d.state);
        let text = match d.state {
            DownloadState::Queued => format!("wartet: {}", d.title),
            DownloadState::Running => {
                let size = d
                    .bytes_total
                    .map_or_else(String::new, |b| format!(", {} MB", b / 1_000_000));
                format!("beginnt: {} → {}{size}", d.title, d.target)
            }
            DownloadState::Done => format!("fertig: {}", d.title),
            DownloadState::Failed => format!("gescheitert: {}: {}", d.title, one_line(&d.message)),
            DownloadState::Cancelled => format!("abgebrochen: {}", d.title),
        };
        vec![("download", text)]
    }
}

/// Schlüssel eines Zustands; ein eskalierendes Beenden zählt als eigener Wechsel.
fn state_key(s: &ServerState) -> String {
    match s {
        ServerState::Stopping {
            escalated: true, ..
        } => "stopping-escalated".into(),
        _ => format!("{:?}", s.kind()),
    }
}

fn stage_text(stage: Stage) -> &'static str {
    match stage {
        Stage::Draining => "laufende Anfragen antworten zu Ende",
        Stage::Stopping => "der bisherige Server endet",
        Stage::Starting => "das angefragte Modell lädt",
    }
}

/// AK6: Ereignis der Steuerungsebene, ohne Inhalte von Nachrichten (GW-014).
fn control(event: &ControlEvent) -> String {
    match event {
        ControlEvent::Guard {
            preset,
            rule_set,
            effect,
            ..
        } => {
            let kind = serde_json::to_value(effect.kind)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default();
            let values = match (&effect.old, &effect.new) {
                (Some(old), Some(new)) => format!(" {old} → {new}"),
                (None, Some(new)) => format!(" → {new}"),
                (Some(old), None) => format!(" ({old})"),
                (None, None) => String::new(),
            };
            let note = effect
                .note
                .as_ref()
                .map_or_else(String::new, |n| format!("; {}", one_line(n)));
            format!(
                "Leitplanke {rule_set} an „{preset}“: {} {kind}{values} (Regel {}){note}",
                effect.field, effect.rule
            )
        }
        ControlEvent::Stall {
            preset,
            open,
            silent_ms,
            gpu_busy_pct,
            note,
            restart,
            ..
        } => {
            let gpu =
                gpu_busy_pct.map_or_else(String::new, |p| format!(", GPU höchstens {p:.0} %"));
            let note = note
                .as_ref()
                .map_or_else(String::new, |n| format!("; {}", one_line(n)));
            let restart = if *restart {
                "; Neustart ausgelöst"
            } else {
                ""
            };
            format!(
                "Stillstand bei „{preset}“: {open} offene Anfragen, seit {} s keine Antwort{gpu}{note}{restart}",
                silent_ms / 1000
            )
        }
    }
}

/// Mehrzeiliger Text als eine Zeile.
fn one_line(text: &str) -> String {
    text.trim()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// AK7: gespiegelte Ausgabe zeilenweise, ohne Farbcodes; bei Fortschrittsbalken (`\r`)
/// zählt der letzte Stand der Zeile.
fn mirror(buf: &mut String, text: &str, area: &'static str) -> Vec<Zeile> {
    buf.push_str(&strip_ansi(text));
    let mut lines = Vec::new();
    while let Some(i) = buf.find('\n') {
        let line: String = buf.drain(..=i).collect();
        let line = line.trim_end_matches(['\n', '\r']);
        let last = line.rsplit('\r').next().unwrap_or_default();
        if !last.trim().is_empty() {
            lines.push((area, last.to_string()));
        }
    }
    if buf.len() > MAX_TEIL {
        lines.push((area, std::mem::take(buf)));
    }
    lines
}

/// Entfernt Steuerfolgen des Terminals (CSI, OSC und einzelne ESC-Folgen).
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for c in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\u{7}' {
                        break;
                    }
                    if c == '\u{1b}' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// AK1: fertige Zeile.
pub fn zeile(clock: &str, (area, text): &Zeile) -> String {
    format!("{clock} [{area}] {text}")
}

/// Schreibt eine Zeile auf die Standardfehlerausgabe; ein geschlossenes Terminal bricht
/// nichts ab.
pub fn schreibe(z: &Zeile) {
    let _ = writeln!(std::io::stderr().lock(), "{}", zeile(&uhr(), z));
}

/// Ortszeit `HH:MM:SS` (AK1).
#[allow(unsafe_code)]
pub fn uhr() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let t = libc::time_t::try_from(secs).unwrap_or_default();
    // SAFETY: `tm` ist ein reiner Datensatz aus Zahlen und einem Zeiger, für den Nullen
    // zulässig sind; `localtime_r` schreibt nur hinein und liest `t`.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: beide Zeiger zeigen auf gültige, für die Dauer des Aufrufs lebende Werte.
    let ok = unsafe { !libc::localtime_r(&raw const t, &raw mut tm).is_null() };
    if ok {
        format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
    } else {
        let s = secs % 86_400;
        format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    }
}

/// Liest Ereignisse bis zum Ende des Stroms. Läuft auf einem eigenen Strang: Ein langsames
/// Terminal lässt den Empfänger zurückfallen, statt die Absender aufzuhalten; die Zahl
/// verlorener Ereignisse erscheint als Zeile (AK8).
pub fn lauschen(
    mut rx: broadcast::Receiver<Event>,
    mut protokoll: Protokoll,
    run: impl Fn() -> Option<RunInfo>,
    mut ausgeben: impl FnMut(&Zeile),
) {
    loop {
        match rx.blocking_recv() {
            Ok(event) => {
                let info = matches!(
                    &event,
                    Event::State {
                        state: ServerState::Starting { .. }
                    }
                )
                .then(&run)
                .flatten();
                for z in protokoll.event(&event, info.as_ref()) {
                    ausgeben(&z);
                }
            }
            Err(broadcast::error::RecvError::Lagged(n)) => ausgeben(&(
                "server",
                format!("{n} Ereignisse übersprungen: Terminal zu langsam"),
            )),
            Err(broadcast::error::RecvError::Closed) => break,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::unreachable)]
mod tests {
    use super::*;
    use infvr_core::guardrail::{Effect, EffectKind};
    use infvr_daemon::protocol::{JobKind, SwitchRecord};

    fn texts(lines: &[Zeile]) -> Vec<String> {
        lines.iter().map(|(a, t)| format!("[{a}] {t}")).collect()
    }

    fn run_info() -> RunInfo {
        RunInfo {
            label: "Radiance Qwen4".into(),
            command_line: "radiance serve --api-key <geheim:api>".into(),
            segments: Vec::new(),
            endpoint_url: "http://127.0.0.1:8000".into(),
            stop_grace_ms: 5000,
            config_file: None,
            settings: None,
            preset_id: None,
            session_log: None,
        }
    }

    /// DIST-021/AK1: Uhrzeit, Bereich, eine Zeile je Ereignis.
    #[test]
    fn dist_021_ak1_zeilenform() {
        let z = ("engine", "bereit: http://127.0.0.1:8000".to_string());
        assert_eq!(
            zeile("07:12:03", &z),
            "07:12:03 [engine] bereit: http://127.0.0.1:8000"
        );
        let clock = uhr();
        let parts: Vec<&str> = clock.split(':').collect();
        assert_eq!(parts.len(), 3, "{clock}");
        assert!(
            parts
                .iter()
                .all(|p| p.len() == 2 && p.parse::<u8>().is_ok()),
            "{clock}"
        );
        // mehrzeilige Meldungen werden eine Zeile
        let mut p = Protokoll::new(false, &ServerState::Idle);
        let lines = p.event(
            &Event::Notice {
                message: "erste\nzweite\n".into(),
                routine: false,
            },
            None,
        );
        assert_eq!(texts(&lines), ["[server] erste | zweite"]);
    }

    /// DIST-021/AK3: jeder Zustandswechsel eine Zeile, Fortschritt ohne weitere Zeilen.
    #[test]
    fn dist_021_ak3_zustaende_der_engine() {
        let mut p = Protokoll::new(false, &ServerState::Idle);
        let mut all = Vec::new();
        let mut feed = |p: &mut Protokoll, s: ServerState, run: Option<&RunInfo>| {
            all.extend(texts(&p.event(&Event::State { state: s }, run)));
        };
        let info = run_info();
        feed(&mut p, ServerState::Idle, None);
        feed(&mut p, ServerState::Inspecting, None);
        let starting = |stage: &str| ServerState::Starting {
            pid: 42,
            started_at_ms: 1,
            stage: stage.into(),
        };
        feed(&mut p, starting("lädt Gewichte"), Some(&info));
        feed(&mut p, starting("lädt Gewichte"), Some(&info));
        feed(&mut p, starting("Graphen"), Some(&info));
        let downloading = |pct: f32| ServerState::Downloading {
            pid: 42,
            started_at_ms: 1,
            progress_pct: Some(pct),
            current_file: Some("model.safetensors".into()),
        };
        feed(&mut p, downloading(10.0), None);
        feed(&mut p, downloading(55.0), None);
        feed(
            &mut p,
            ServerState::Ready {
                pid: 42,
                started_at_ms: 1,
                endpoint_url: "http://127.0.0.1:8000".into(),
            },
            None,
        );
        feed(
            &mut p,
            ServerState::Stopping {
                pid: 42,
                escalated: false,
            },
            None,
        );
        feed(
            &mut p,
            ServerState::Stopping {
                pid: 42,
                escalated: true,
            },
            None,
        );
        feed(&mut p, ServerState::Idle, None);
        feed(
            &mut p,
            ServerState::Crashed {
                exit_code: Some(1),
                signal: None,
                last_error: "HIP error\nout of memory".into(),
            },
            None,
        );
        assert_eq!(
            all,
            [
                "[engine] prüft vor dem Start",
                "[engine] startet Radiance Qwen4 (PID 42)",
                "[engine] Befehl: radiance serve --api-key <geheim:api>",
                "[engine] Schritt: lädt Gewichte",
                "[engine] Schritt: Graphen",
                "[engine] lädt das Modell herunter: model.safetensors",
                "[engine] bereit: http://127.0.0.1:8000",
                "[engine] wird beendet",
                "[engine] wird beendet: reagiert nicht, wird hart beendet",
                "[engine] untätig",
                "[engine] abgestürzt (Exit-Code 1): HIP error | out of memory",
            ]
        );
    }

    fn gateway(state: GatewayState, history: Vec<SwitchRecord>) -> Event {
        Event::Gateway {
            status: Box::new(GatewayStatus {
                enabled: true,
                address: Some("http://127.0.0.1:8788/v1".into()),
                error: None,
                state,
                locked: false,
                running: 0,
                waiting: 0,
                models: Vec::new(),
                history,
            }),
        }
    }

    fn record(result: SwitchResult, duration_ms: Option<u64>) -> SwitchRecord {
        SwitchRecord {
            at: "2026-12-14T07:00:00Z".into(),
            trigger: "local-default".into(),
            from: Some("vllm-a".into()),
            to: "radiance-b".into(),
            duration_ms,
            result,
        }
    }

    /// DIST-021/AK4: Lauschen des Modell-Endpunkts und Modellwechsel.
    #[test]
    fn dist_021_ak4_endpunkt_und_wechsel() {
        let mut p = Protokoll::new(false, &ServerState::Idle);
        let mut all = Vec::new();
        let switching = |stage| GatewayState::Switching {
            to: "radiance-b".into(),
            stage,
        };
        for e in [
            gateway(GatewayState::Idle, Vec::new()),
            gateway(GatewayState::Idle, Vec::new()),
            gateway(
                switching(Stage::Draining),
                vec![record(SwitchResult::Running, None)],
            ),
            gateway(
                switching(Stage::Stopping),
                vec![record(SwitchResult::Running, None)],
            ),
            gateway(
                switching(Stage::Starting),
                vec![record(SwitchResult::Running, None)],
            ),
            gateway(
                GatewayState::Ready {
                    preset: "radiance-b".into(),
                },
                vec![record(SwitchResult::Ok, Some(12_345))],
            ),
            gateway(
                GatewayState::Ready {
                    preset: "radiance-b".into(),
                },
                vec![record(SwitchResult::Ok, Some(12_345))],
            ),
        ] {
            all.extend(texts(&p.event(&e, None)));
        }
        let Event::Gateway { mut status } = gateway(GatewayState::Off, Vec::new()) else {
            unreachable!()
        };
        status.enabled = false;
        status.address = None;
        status.error = Some("Port 8788 belegt".into());
        all.extend(texts(&p.event(&Event::Gateway { status }, None)));
        assert_eq!(
            all,
            [
                "[endpunkt] lauscht auf http://127.0.0.1:8788/v1",
                "[endpunkt] Modellwechsel: Anfrage nach „local-default“, vllm-a → radiance-b",
                "[endpunkt] Modellwechsel zu radiance-b: laufende Anfragen antworten zu Ende",
                "[endpunkt] Modellwechsel zu radiance-b: der bisherige Server endet",
                "[endpunkt] Modellwechsel zu radiance-b: das angefragte Modell lädt",
                "[endpunkt] Modellwechsel zu radiance-b fertig nach 12.3 s",
                "[endpunkt] lauscht nicht: Port 8788 belegt",
            ]
        );
        // gescheiterter Wechsel, ohne den Beginn gesehen zu haben
        let mut p = Protokoll::new(false, &ServerState::Idle);
        let lines = p.event(
            &gateway(
                GatewayState::Idle,
                vec![record(
                    SwitchResult::Failed {
                        message: "Zeitlimit".into(),
                    },
                    Some(600_000),
                )],
            ),
            None,
        );
        assert_eq!(
            texts(&lines)[2],
            "[endpunkt] Modellwechsel zu radiance-b gescheitert nach 600.0 s: Zeitlimit"
        );
    }

    fn job(state: JobState) -> Event {
        Event::Job {
            job: Some(JobView {
                id: "j1".into(),
                kind: JobKind::Install,
                engine: "radiance".into(),
                variant: "vorgebaut".into(),
                title: "Radiance 2.7.0".into(),
                state,
            }),
        }
    }

    fn download(state: DownloadState, message: &str) -> Event {
        Event::Download {
            job: Box::new(DownloadJob {
                id: "d1".into(),
                entry: "qwen4".into(),
                title: "Qwen4 IQ4".into(),
                state,
                bytes_done: Some(1),
                bytes_total: Some(20_000_000_000),
                layers_done: None,
                layers_total: None,
                speed_bps: Some(5),
                eta_s: None,
                message: message.into(),
                command: String::new(),
                target: "/modelle/qwen4".into(),
                templates: Vec::new(),
                lines: Vec::new(),
            }),
        }
    }

    /// DIST-021/AK5: Bezüge und Downloads ohne laufenden Fortschritt.
    #[test]
    fn dist_021_ak5_bezug_und_download() {
        let mut p = Protokoll::new(false, &ServerState::Idle);
        let mut all = Vec::new();
        let running = |step| JobState::Running {
            step,
            step_count: 2,
            step_title: format!("Schritt {step}"),
        };
        for e in [
            job(running(1)),
            job(running(1)),
            job(running(2)),
            job(JobState::Succeeded {
                installation_id: "i-7".into(),
            }),
            Event::Job { job: None },
            download(DownloadState::Queued, ""),
            download(DownloadState::Running, ""),
            download(DownloadState::Running, ""),
            download(DownloadState::Failed, "Netz weg\n"),
        ] {
            all.extend(texts(&p.event(&e, None)));
        }
        assert_eq!(
            all,
            [
                "[bezug] beginnt: Radiance 2.7.0 (radiance, vorgebaut)",
                "[bezug] Schritt 1/2: Schritt 1",
                "[bezug] Schritt 2/2: Schritt 2",
                "[bezug] fertig: Radiance 2.7.0 (Installation i-7)",
                "[download] wartet: Qwen4 IQ4",
                "[download] beginnt: Qwen4 IQ4 → /modelle/qwen4, 20000 MB",
                "[download] gescheitert: Qwen4 IQ4: Netz weg",
            ]
        );
    }

    /// DIST-021/AK6: Hinweise und Ereignisse der Steuerungsebene.
    #[test]
    fn dist_021_ak6_hinweise_und_steuerung() {
        let mut p = Protokoll::new(false, &ServerState::Idle);
        let guard = Event::Control {
            event: Box::new(ControlEvent::Guard {
                at: "2026-12-14T07:00:00Z".into(),
                preset: "Radiance Qwen4".into(),
                rule_set: "qwen4-denken".into(),
                effect: Effect {
                    rule: "temperatur".into(),
                    field: "temperature".into(),
                    kind: EffectKind::Clamped,
                    old: Some(serde_json::json!(1.5)),
                    new: Some(serde_json::json!(1.0)),
                    note: None,
                },
                counts: None,
            }),
        };
        let stall = Event::Control {
            event: Box::new(ControlEvent::Stall {
                at: "2026-12-14T07:00:00Z".into(),
                preset: "Paiton".into(),
                open: 2,
                silent_ms: 61_000,
                gpu_busy_pct: Some(99.0),
                note: None,
                restart: true,
            }),
        };
        let mut all = Vec::new();
        for e in [
            guard,
            stall,
            Event::Notice {
                message: "GPU-Speicher frei nach 1200 ms".into(),
                routine: true,
            },
        ] {
            all.extend(texts(&p.event(&e, None)));
        }
        assert_eq!(
            all,
            [
                "[steuerung] Leitplanke qwen4-denken an „Radiance Qwen4“: temperature begrenzt 1.5 → 1.0 (Regel temperatur)",
                "[steuerung] Stillstand bei „Paiton“: 2 offene Anfragen, seit 61 s keine Antwort, GPU höchstens 99 %; Neustart ausgelöst",
                "[server] GPU-Speicher frei nach 1200 ms",
            ]
        );
    }

    /// DIST-021/AK7: Ausgabe von Engine und Bezug nur mit `--ausgabe`.
    #[test]
    fn dist_021_ak7_ausgabe_nur_auf_wunsch() {
        let out = Event::Output {
            text: "\u{1b}[32mINFO\u{1b}[0m lade\r 10%\r100%\nzwei".into(),
        };
        let mut still = Protokoll::new(false, &ServerState::Idle);
        assert!(still.event(&out, None).is_empty());
        assert!(
            still
                .event(&Event::JobOutput { text: "x\n".into() }, None)
                .is_empty()
        );

        let mut p = Protokoll::new(true, &ServerState::Idle);
        assert_eq!(texts(&p.event(&out, None)), ["[engine-ausgabe] 100%"]);
        let rest = p.event(
            &Event::Output {
                text: "te\n".into(),
            },
            None,
        );
        assert_eq!(texts(&rest), ["[engine-ausgabe] zweite"]);
        let job = p.event(
            &Event::JobOutput {
                text: "Pulling fs layer\n".into(),
            },
            None,
        );
        assert_eq!(texts(&job), ["[bezug-ausgabe] Pulling fs layer"]);
    }

    /// DIST-021/AK8: verlorene Ereignisse erscheinen als Zahl.
    #[test]
    fn dist_021_ak8_langsames_terminal() {
        let (tx, rx) = broadcast::channel(4);
        for i in 0..10 {
            tx.send(Event::Notice {
                message: format!("n{i}"),
                routine: false,
            })
            .unwrap();
        }
        drop(tx);
        let mut lines = Vec::new();
        lauschen(
            rx,
            Protokoll::new(false, &ServerState::Idle),
            || None,
            |z| lines.push(z.1.clone()),
        );
        assert_eq!(
            lines,
            [
                "6 Ereignisse übersprungen: Terminal zu langsam",
                "n6",
                "n7",
                "n8",
                "n9"
            ]
        );
    }
}
