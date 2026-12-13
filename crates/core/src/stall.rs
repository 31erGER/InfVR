//! Stillstandswächter (GW-022, Spec v1.9 §5). Ohne Ein- und Ausgabe: Der Endpunkt gibt
//! einmal je Sekunde die Zeitpunkte der letzten Bytes der offenen Anfragen herein; nur wenn eine
//! Anfrage länger als die halbe Frist schweigt, verlangt der Wächter einen Messwert der
//! Auslastung (AK7).

use std::collections::VecDeque;

use crate::app_settings::AppSettings;
use crate::guardrail::StallOverride;

/// Messwerte müssen mindestens so lange zurückreichen (Spec v1.9 §5, Bedingung 3).
pub const MIN_COVER_MS: u64 = 15_000;

/// Vermerk, wenn die Auslastung nicht ermittelbar ist (GW-022/AK6).
pub const UNAVAILABLE: &str = "Auslastung nicht verfügbar";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StallConfig {
    /// Frist ohne Daten
    pub after_ms: u64,
    /// höchste Auslastung, die als unbeschäftigt gilt
    pub idle_percent: f32,
    pub restart: bool,
    /// höchstens ein selbsttätiger Neustart in diesem Zeitraum (AK5)
    pub window_ms: u64,
}

impl StallConfig {
    /// Einstellungen des Dienstes, überschrieben vom Abschnitt `[stall]` eines Regelsatzes.
    pub fn new(settings: &AppSettings, over: Option<&StallOverride>) -> StallConfig {
        let over = over.copied().unwrap_or_default();
        let after_s = over.after_s.unwrap_or(settings.stall_after_s);
        let idle = over
            .gpu_idle_percent
            .unwrap_or(settings.stall_gpu_idle_percent);
        StallConfig {
            after_ms: after_s.saturating_mul(1_000),
            idle_percent: idle as f32,
            restart: over.restart.unwrap_or(settings.stall_restart),
            window_ms: settings.stall_restart_window_s.saturating_mul(1_000),
        }
    }

    /// Zeitraum der Messwerte, die zählen: die Frist, mindestens [`MIN_COVER_MS`].
    fn window(&self) -> u64 {
        self.after_ms.max(MIN_COVER_MS)
    }
}

/// Was der Endpunkt als Nächstes tun soll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// nichts abfragen
    Nothing,
    /// einen Messwert der Auslastung holen und mit [`StallWatch::sample`] hereingeben
    Sample,
}

/// Ein erkannter Stillstand (AK1).
#[derive(Debug, Clone, PartialEq)]
pub struct StallReport {
    pub open: u32,
    /// kürzeste Dauer des Schweigens unter den offenen Anfragen
    pub silent_ms: u64,
    /// höchste Auslastung im Messfenster; `None`: nicht verfügbar
    pub busy_pct: Option<f32>,
    pub note: Option<String>,
    /// selbsttätig neu starten (AK4)
    pub restart: bool,
}

#[derive(Debug, Clone, Default)]
pub struct StallWatch {
    /// Beginn der laufenden Abfrage
    sampling_since: Option<u64>,
    /// Messwerte der laufenden Abfrage: Zeitpunkt und Auslastung
    samples: VecDeque<(u64, f32)>,
    /// in der laufenden Abfrage war die Auslastung nicht ermittelbar
    unavailable: Option<String>,
    /// der laufende Stillstand ist gemeldet
    reported: bool,
    last_restart: Option<u64>,
}

fn silences(now: u64, last_bytes: &[u64]) -> Vec<u64> {
    last_bytes.iter().map(|t| now.saturating_sub(*t)).collect()
}

impl StallWatch {
    pub fn new() -> StallWatch {
        StallWatch::default()
    }

    /// Takt (einmal je Sekunde) mit dem Zeitpunkt des letzten Bytes je offener Anfrage, bei
    /// einer Anfrage ohne Antwort dem des Weiterreichens.
    pub fn observe(&mut self, now: u64, last_bytes: &[u64], cfg: &StallConfig) -> Need {
        let s = silences(now, last_bytes);
        // ein Stillstand endet, wenn ein Byte ankommt oder keine Anfrage mehr offen ist
        if s.iter().min().is_none_or(|m| *m < cfg.after_ms) {
            self.reported = false;
        }
        // AK7: nur abfragen, solange eine Anfrage länger als die halbe Frist schweigt
        if s.iter().max().is_none_or(|m| *m <= cfg.after_ms / 2) {
            self.sampling_since = None;
            self.samples.clear();
            self.unavailable = None;
            return Need::Nothing;
        }
        if self.sampling_since.is_none() {
            self.sampling_since = Some(now);
        }
        Need::Sample
    }

    /// Ein Messwert der Auslastung (höchster Wert über alle GPUs) oder der Grund, warum es
    /// keinen gibt. `Some`, wenn damit ein Stillstand vorliegt; je Stillstand einmal.
    pub fn sample(
        &mut self,
        now: u64,
        last_bytes: &[u64],
        busy: Result<f32, String>,
        cfg: &StallConfig,
    ) -> Option<StallReport> {
        let since = self.sampling_since?;
        match busy {
            Ok(b) => self.samples.push_back((now, b)),
            Err(note) => self.unavailable = Some(note),
        }
        // nur die Messwerte im Fenster zählen; frühere Arbeit der GPU verjährt
        let start = now.saturating_sub(cfg.window());
        while self.samples.front().is_some_and(|(t, _)| *t < start) {
            self.samples.pop_front();
        }
        let s = silences(now, last_bytes);
        // Bedingungen 1 und 2: offene Anfragen, alle seit der Frist ohne Byte
        let silent_ms = *s.iter().min()?;
        if self.reported || silent_ms < cfg.after_ms {
            return None;
        }
        let open = u32::try_from(s.len()).unwrap_or(u32::MAX);
        let report = match &self.unavailable {
            // AK6: ohne Messwert nach Bedingung 1 und 2, nie mit Neustart
            Some(why) => StallReport {
                open,
                silent_ms,
                busy_pct: None,
                note: Some(if why.is_empty() {
                    UNAVAILABLE.to_string()
                } else {
                    format!("{UNAVAILABLE}: {why}")
                }),
                restart: false,
            },
            None => {
                // Bedingung 3: alle Messwerte im Fenster unbeschäftigt, mindestens 15 s
                let covered = now.saturating_sub(since.max(start));
                if covered < MIN_COVER_MS {
                    return None;
                }
                let busiest = self
                    .samples
                    .iter()
                    .map(|(_, b)| *b)
                    .fold(None::<f32>, |m, b| Some(m.map_or(b, |m| m.max(b))))?;
                if busiest > cfg.idle_percent {
                    return None;
                }
                let allowed = self
                    .last_restart
                    .is_none_or(|t| now.saturating_sub(t) >= cfg.window_ms);
                let restart = cfg.restart && allowed;
                if restart {
                    self.last_restart = Some(now);
                }
                StallReport {
                    open,
                    silent_ms,
                    busy_pct: Some(busiest),
                    note: (cfg.restart && !allowed).then(|| {
                        "kein selbsttätiger Neustart: der letzte liegt innerhalb des Zeitraums"
                            .to_string()
                    }),
                    restart,
                }
            }
        };
        self.reported = true;
        Some(report)
    }
}

/// Höchste Auslastung über alle GPUs; `Err` mit Grund, wenn keine ermittelbar ist.
pub fn busiest(utilization: &[Option<f32>], notes: &[String]) -> Result<f32, String> {
    utilization
        .iter()
        .flatten()
        .copied()
        .fold(None::<f32>, |m, b| Some(m.map_or(b, |m| m.max(b))))
        .ok_or_else(|| notes.join("; "))
}
