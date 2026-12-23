//! Effektive Kontextlänge des laufenden Servers (UI-008/AK6).
//!
//! Die im Preset eingetragene Länge ist nicht die verwendete: Ungesetzt passt
//! llama.cpp `--ctx-size` über `--fit` an den freien GPU-Speicher an. Die
//! verwendete Länge meldet die Engine erst nach dem Laden, je Slot als `n_ctx`
//! unter `GET /slots` (tools/server/README.md, gelesen 21.12.2026). Welche
//! Adresse sie nennt, entscheidet der Adapter; diese Datei kennt keine Engine.

use serde::{Deserialize, Serialize};

/// Effektive Kontextlänge für Oberfläche und Steuerschnittstelle (UI-008/AK6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EffectiveContext {
    /// kleinste gemeldete Länge je Slot in Token; `None`, wenn nicht verfügbar
    pub min_tokens: Option<u64>,
    /// größte gemeldete Länge je Slot in Token; gleich `min_tokens`, wenn alle Slots gleich sind
    pub max_tokens: Option<u64>,
    /// Zahl der gemeldeten Slots; `None`, wenn nicht verfügbar
    pub slots: Option<u64>,
    /// Endpunkt, aus dem die Werte stammen, etwa `/slots`
    pub source: Option<String>,
    /// warum kein Wert vorliegt; `None` mit Wert
    pub note: Option<String>,
    /// `false`, wenn die Engine keine effektive Kontextlänge meldet oder kein Server bereit ist
    pub available: bool,
}

impl EffectiveContext {
    /// Keine effektive Kontextlänge verfügbar, mit Grund.
    pub fn unavailable(note: impl Into<String>) -> EffectiveContext {
        EffectiveContext {
            min_tokens: None,
            max_tokens: None,
            slots: None,
            source: None,
            note: Some(note.into()),
            available: false,
        }
    }
}

/// Kontextlängen aus den Meldungen einer Engine, je Slot oder je Modell.
pub fn from_values(values: Vec<u64>, source: &str) -> EffectiveContext {
    let Some((min_tokens, max_tokens)) = values.iter().min().zip(values.iter().max()) else {
        return EffectiveContext::unavailable("keine Slots gemeldet");
    };
    EffectiveContext {
        min_tokens: Some(*min_tokens),
        max_tokens: Some(*max_tokens),
        slots: Some(values.len() as u64),
        source: Some(source.to_string()),
        note: None,
        available: true,
    }
}

/// `n_ctx` je Slot aus einer JSON-Antwort der Form `[{ "id": 0, "n_ctx": 65536 }, …]`.
/// `None`, wenn die Antwort keine vollständige Liste positiver Längen ist.
pub fn parse_slots_context(text: &str) -> Option<Vec<u64>> {
    let slots: Vec<serde_json::Value> = serde_json::from_str(text).ok()?;
    if slots.is_empty() {
        return None;
    }
    slots
        .iter()
        .map(|slot| slot.get("n_ctx").and_then(serde_json::Value::as_u64))
        .collect::<Option<Vec<u64>>>()
        .filter(|values| values.iter().all(|n| *n > 0))
}

/// `max_model_len` je Modell aus einer JSON-Antwort der Form
/// `{ "data": [{ "id": "…", "max_model_len": 4096 }, …] }`, wie Radiance sie unter
/// `GET /v1/models` meldet (am Image 2.10.0 erhoben, 23.12.2026).
/// `None`, wenn die Antwort keine vollständige Liste positiver Längen ist.
pub fn parse_models_context(text: &str) -> Option<Vec<u64>> {
    let root: serde_json::Value = serde_json::from_str(text).ok()?;
    let models = root.get("data").and_then(serde_json::Value::as_array)?;
    if models.is_empty() {
        return None;
    }
    models
        .iter()
        .map(|model| {
            model
                .get("max_model_len")
                .and_then(serde_json::Value::as_u64)
        })
        .collect::<Option<Vec<u64>>>()
        .filter(|values| values.iter().all(|n| *n > 0))
}
