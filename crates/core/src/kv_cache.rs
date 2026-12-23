//! Höchstbelegung des KV-Caches des laufenden Servers (UI-013/AK7).
//!
//! Welche Kennzahlen die Belegung liefern, nennt der Adapter; diese Datei kennt
//! keine Engine. Gelesen wird das Textformat von Prometheus, wie es die Engines
//! unter `/metrics` ausgeben. Gemeldet wird die Höchstbelegung des Caches
//! (Radiance: „with every block it lends the experts taken back“), nicht der
//! laufende Beleg.

use serde::{Deserialize, Serialize};

use crate::throughput::counter_sum;

/// Höchstbelegung des KV-Caches für Oberfläche und Steuerschnittstelle (UI-013/AK7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct KvCache {
    /// Höchstbelegung des KV-Caches in Bytes; `None`, wenn nicht verfügbar
    pub kv_bytes: Option<u64>,
    /// Token, die der Cache bei Höchstbelegung fasst; `None`, wenn nicht verfügbar
    pub kv_tokens: Option<u64>,
    /// Endpunkt, aus dem die Werte stammen, etwa `/metrics`
    pub source: Option<String>,
    /// warum kein Wert vorliegt; `None` mit Wert
    pub note: Option<String>,
    /// `false`, wenn die Engine keine KV-Cache-Belegung meldet oder kein Server bereit ist
    pub available: bool,
}

impl KvCache {
    /// Keine KV-Cache-Belegung verfügbar, mit Grund.
    pub fn unavailable(note: impl Into<String>) -> KvCache {
        KvCache {
            kv_bytes: None,
            kv_tokens: None,
            source: None,
            note: Some(note.into()),
            available: false,
        }
    }
}

/// Höchstbelegung aus dem Textformat von Prometheus: die Summe aller Werte der
/// Kennzahl `bytes` (je Modell eine Reihe; mit einem geladenen Modell ist die
/// Summe der eine Wert) und die der Kennzahl `tokens`. `None`-Bytes bedeuten
/// keine Meldung; eine fehlende Tokenzahl lässt die Belegung bestehen.
pub fn parse_kv_cache(text: &str, bytes: &str, tokens: &str, source: &str) -> KvCache {
    let kv_bytes = counter_sum(text, bytes)
        .filter(|v| v.is_finite() && *v > 0.0)
        .and_then(|v| u64::try_from(v.round() as i64).ok())
        .filter(|n| *n > 0);
    let Some(kv_bytes) = kv_bytes else {
        return KvCache::unavailable("unter /metrics keine KV-Cache-Belegung gemeldet");
    };
    let kv_tokens = counter_sum(text, tokens)
        .filter(|v| v.is_finite() && *v > 0.0)
        .and_then(|v| u64::try_from(v.round() as i64).ok())
        .filter(|n| *n > 0);
    KvCache {
        kv_bytes: Some(kv_bytes),
        kv_tokens,
        source: Some(source.to_string()),
        note: None,
        available: true,
    }
}
