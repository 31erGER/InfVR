//! Durchsatz des laufenden Servers aus einem Zähler der Engine (UI-008/AK4).
//!
//! Welche Kennzahl den Durchsatz liefert, nennt der Adapter; diese Datei kennt keine Engine.
//! Gelesen wird das Textformat von Prometheus, wie es die Engines unter `/metrics` ausgeben.

use serde::{Deserialize, Serialize};

/// Kürzester Abstand zweier Messpunkte; fragen mehrere Clients schneller, gilt die letzte Rate.
pub const MIN_INTERVAL_MS: u64 = 1000;
/// Ist der vorige Messpunkt älter, beginnt die Messung neu, statt über die Pause zu mitteln.
pub const MAX_INTERVAL_MS: u64 = 30_000;

/// Durchsatz für Oberfläche und Steuerschnittstelle (UI-008/AK4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Throughput {
    /// erzeugte Tokens je Sekunde; `None`, wenn nicht verfügbar oder noch nicht gemessen
    pub tokens_per_s: Option<f64>,
    /// Zähler, aus dem der Wert stammt, etwa `vllm:generation_tokens_total`
    pub metric: Option<String>,
    /// warum kein Wert vorliegt; `None` mit Wert
    pub note: Option<String>,
    /// `false`, wenn die Engine keinen Durchsatz meldet oder kein Server bereit ist
    pub available: bool,
}

impl Throughput {
    /// Kein Durchsatz verfügbar, mit Grund.
    pub fn unavailable(note: impl Into<String>) -> Throughput {
        Throughput {
            tokens_per_s: None,
            metric: None,
            note: Some(note.into()),
            available: false,
        }
    }
}

/// Summe aller Werte des Zählers `name` (über alle Labels); `None`, wenn er fehlt.
pub fn counter_sum(text: &str, name: &str) -> Option<f64> {
    let mut sum = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(rest) = line.strip_prefix(name) else {
            continue;
        };
        // genau dieser Name: danach Labels oder Leerraum
        let rest = if let Some(labels) = rest.strip_prefix('{') {
            match after_labels(labels) {
                Some(r) => r,
                None => continue,
            }
        } else if rest.starts_with([' ', '\t']) {
            rest
        } else {
            continue;
        };
        let Some(value) = rest
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
        else {
            continue;
        };
        sum = Some(sum.unwrap_or(0.0) + value);
    }
    sum
}

/// Text nach der schließenden Klammer der Labels; Werte in Anführungszeichen dürfen `}` und
/// maskierte Anführungszeichen enthalten.
fn after_labels(s: &str) -> Option<&str> {
    let mut quoted = false;
    let mut escaped = false;
    for (i, ch) in s.char_indices() {
        match ch {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '}' if !quoted => return s.get(i + 1..),
            _ => {}
        }
    }
    None
}

/// Rate eines Zählers aus aufeinanderfolgenden Ständen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Meter {
    last: Option<(u64, f64)>,
    rate: Option<f64>,
}

impl Meter {
    /// Nimmt den Stand `total` zur Zeit `at_ms` und liefert Tokens je Sekunde seit dem vorigen
    /// Messpunkt; `None` beim ersten Stand, nach einer Pause oder wenn der Zähler zurückging
    /// (neu gestartete Engine).
    pub fn sample(&mut self, at_ms: u64, total: f64) -> Option<f64> {
        if let Some((t0, v0)) = self.last {
            let dt = at_ms.saturating_sub(t0);
            if total < v0 || dt > MAX_INTERVAL_MS {
                self.rate = None;
            } else if dt < MIN_INTERVAL_MS {
                return self.rate;
            } else {
                // dt ≥ 1000 ms, als f64 exakt genug
                self.rate = Some((total - v0) * 1000.0 / dt as f64);
            }
        }
        self.last = Some((at_ms, total));
        self.rate
    }
}
