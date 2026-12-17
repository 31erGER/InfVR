//! Preset-Vorlagen (CMD-009; Spec v1.10 §6): Werte für eine Engine und ein Modell als
//! Datendatei, aus denen mit einem Handgriff ein gewöhnliches Preset entsteht.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::guardrail::GuardRef;
use crate::migration::{Deviation, check_settings};
use crate::schema::ParamSchema;
use crate::settings::{LaunchSettings, ParamPath};

/// Platzhalter für den Pfad der geladenen Modelldatei.
pub const MODEL_PATH: &str = "{model_path}";

/// Bedingung einer Fassung (CMD-009/AK3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Condition {
    /// an der gewählten GPU hängt ein Bildschirm
    DisplayOnGpu,
    /// an der gewählten GPU hängt kein Bildschirm
    GpuHeadless,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TemplateVariant {
    pub when: Condition,
    #[ts(type = "Record<string, unknown>")]
    pub values: BTreeMap<String, Value>,
}

/// Eine Vorlage (CMD-009/AK1, AK8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PresetTemplate {
    pub id: String,
    pub title: String,
    /// Art der Engine (Adapter)
    pub engine: String,
    /// Eintrag der Empfehlungsliste, dessen Datei das Modell ist
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub entry: Option<String>,
    /// Regelsatz der Leitplanken; wird eingetragen, aber nicht angewandt (CMD-009/AK5)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guard: Option<String>,
    /// Name des Modells, wo die Engine Werte je Modell in Abschnitten führt (ENG-013);
    /// ohne Angabe die Kennung der Vorlage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub model_name: Option<String>,
    /// Ein Preset aus dieser Vorlage wird Ziel des festen Modellnamens, solange er keins hat
    /// (CMD-009/AK9)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub default_target: Option<bool>,
    pub checked: bool,
    pub source: String,
    /// Schlüssel, deren Werte vorläufig sind (CMD-009/AK4, DEV-007/AK2)
    #[serde(default)]
    pub provisional: Vec<String>,
    #[serde(default)]
    #[ts(type = "Record<string, unknown>")]
    pub values: BTreeMap<String, Value>,
    #[serde(default)]
    pub variants: Vec<TemplateVariant>,
}

impl PresetTemplate {
    pub fn from_toml(text: &str, file: &str) -> Result<PresetTemplate, String> {
        let t: PresetTemplate = toml::from_str(text).map_err(|e| format!("{file}: {e}"))?;
        let fail = |reason: &str| Err(format!("{file}: Template „{}“: {reason}", t.id));
        if t.id.is_empty()
            || !t
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
        {
            return fail("Kennung nur aus a–z, 0–9, - und _");
        }
        if t.title.trim().is_empty() || t.engine.trim().is_empty() {
            return fail("title und engine sind Pflicht");
        }
        if t.source.trim().is_empty() {
            return fail("source ist Pflicht");
        }
        let known = |k: &String| {
            t.values.contains_key(k) || t.variants.iter().any(|v| v.values.contains_key(k))
        };
        if let Some(k) = t.provisional.iter().find(|k| !known(k)) {
            return fail(&format!("provisional nennt „{k}“, das keinen Wert hat"));
        }
        Ok(t)
    }
}

/// Tatsachen für die Wahl der Fassung und den Modellpfad.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateFacts {
    /// Bildschirm an der gewählten GPU; `None`, wenn nicht ermittelbar
    pub display_on_gpu: Option<bool>,
    /// Beschreibung der Tatsache, etwa „Bildschirm an card1 (DP-1)“
    pub display_detail: String,
    /// Pfad der Modelldatei aus dem Katalog
    pub model_path: Option<String>,
}

/// Ergebnis des Anlegens (CMD-009/AK2 bis AK5).
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateResult {
    pub settings: LaunchSettings,
    pub provisional: Vec<ParamPath>,
    /// Tatsache, die die Fassung entschied (CMD-009/AK3)
    pub decided_by: Option<String>,
    /// Werte, die mangels Tatsache ungesetzt bleiben
    pub unset: Vec<String>,
    /// unbekannte Parameter und unzulässige Werte, gekennzeichnet, nicht verworfen
    pub deviations: Vec<Deviation>,
    pub guard: Option<GuardRef>,
    pub notes: Vec<String>,
}

/// Ordnet einen Schlüssel der Vorlage einem Parameter des Schemas zu: oberste Ebene (auch
/// mit `--`), sonst der Abschnitt des Modells in einem wiederholbaren Abschnitt, sonst ein
/// anderer Abschnitt. Unbekanntes bleibt auf oberster Ebene und wird gekennzeichnet.
pub fn map_key(schema: &ParamSchema, key: &str, model_name: &str) -> (ParamPath, bool) {
    let dashed = format!("--{key}");
    for name in [key, dashed.as_str()] {
        if schema.find("", name).is_some() {
            return (ParamPath::top(name), true);
        }
    }
    if let Some(s) = schema
        .sections
        .iter()
        .find(|s| s.repeatable && s.params.iter().any(|p| p.name == key))
    {
        return (ParamPath::instance(s.key.clone(), model_name, key), true);
    }
    if let Some(s) = schema
        .sections
        .iter()
        .find(|s| !s.key.is_empty() && s.params.iter().any(|p| p.name == key))
    {
        return (ParamPath::section(s.key.clone(), key), true);
    }
    (ParamPath::top(key), false)
}

/// Bildet die Werte eines Presets aus einer Vorlage (CMD-009). Geprüft wird gegen das Schema
/// der gewählten Installation (FLAG-009); nichts wird stillschweigend verworfen.
pub fn instantiate(
    t: &PresetTemplate,
    facts: &TemplateFacts,
    schema: &ParamSchema,
) -> TemplateResult {
    let model_name = t.model_name.clone().unwrap_or_else(|| t.id.clone());
    let wanted = match facts.display_on_gpu {
        Some(true) => Some(Condition::DisplayOnGpu),
        Some(false) => Some(Condition::GpuHeadless),
        None => None,
    };
    let mut values = t.values.clone();
    let mut unset = Vec::new();
    let decided_by = match wanted {
        Some(c) => {
            for v in t.variants.iter().filter(|v| v.when == c) {
                values.extend(v.values.clone());
            }
            (!t.variants.is_empty()).then(|| facts.display_detail.clone())
        }
        None => {
            // nicht ermittelbar: Fassung ohne Bedingung, betroffene Werte bleiben ungesetzt
            for v in &t.variants {
                for k in v.values.keys() {
                    values.remove(k);
                    unset.push(k.clone());
                }
            }
            unset.sort();
            unset.dedup();
            None
        }
    };
    let mut settings = LaunchSettings::default();
    let mut provisional = Vec::new();
    let mut notes = Vec::new();
    for (key, value) in values {
        let value = match value {
            Value::String(s) if s.contains(MODEL_PATH) => match &facts.model_path {
                Some(p) => Value::String(s.replace(MODEL_PATH, p)),
                None => {
                    notes.push(format!(
                        "{key}: Modelldatei nicht im Katalog, Wert ungesetzt"
                    ));
                    continue;
                }
            },
            v => v,
        };
        let (path, _) = map_key(schema, &key, &model_name);
        if t.provisional.contains(&key) {
            provisional.push(path.clone());
        }
        settings.set(path, value);
    }
    let deviations = check_settings(&settings, schema);
    TemplateResult {
        settings,
        provisional,
        decided_by,
        unset,
        deviations,
        guard: t.guard.as_ref().map(|id| GuardRef {
            id: id.clone(),
            enabled: false,
        }),
        notes,
    }
}
