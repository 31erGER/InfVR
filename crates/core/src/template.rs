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
/// Platzhalter für den Ordner der geladenen Modelldatei (z. B. für Begleitdateien wie
/// Chat-Templates; DL-011/AK4).
pub const MODEL_DIR: &str = "{model_dir}";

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

/// Weitere Fassung einer Vorlage für dasselbe Modell (CMD-009/AK12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateAlternative {
    /// wird an die Kennung der Vorlage gehängt
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub purpose: Option<String>,
    /// ohne Angabe der Modellname der Vorlage
    #[serde(default)]
    pub model_name: Option<String>,
    /// gehen den Werten der Vorlage und ihrer `variants` vor
    pub values: BTreeMap<String, Value>,
}

/// Eine Vorlage (CMD-009/AK1, AK8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PresetTemplate {
    pub id: String,
    pub title: String,
    /// wofür die Werte gedacht sind, in einem Satz (CMD-009/AK12)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub purpose: Option<String>,
    /// Art der Engine (Adapter)
    pub engine: String,
    /// Eintrag der Empfehlungsliste, dessen Datei das Modell ist; ohne ihn gilt die Vorlage
    /// für jedes Modell, das die Engine lesen kann (CMD-009/AK11)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub entry: Option<String>,
    /// Regelsatz der Leitplanken; wird eingetragen, aber nicht angewandt (CMD-009/AK5)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guard: Option<String>,
    /// Name des Modells, wo die Engine Werte je Modell in Abschnitten führt (ENG-013);
    /// ohne Angabe der Name aus der Modellangabe, sonst die Kennung der Vorlage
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
    /// nur in der Datei; nach dem Lesen je eine eigene Vorlage
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub alternatives: Vec<TemplateAlternative>,
}

/// Zulässige Kennung einer Vorlage oder Fassung
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

impl PresetTemplate {
    pub fn from_toml(text: &str, file: &str) -> Result<PresetTemplate, String> {
        let t: PresetTemplate = toml::from_str(text).map_err(|e| format!("{file}: {e}"))?;
        let fail = |reason: &str| Err(format!("{file}: Template „{}“: {reason}", t.id));
        if !valid_id(&t.id) {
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
        let mut seen = std::collections::BTreeSet::new();
        for a in &t.alternatives {
            if !valid_id(&a.id) {
                return fail("Kennung einer Fassung nur aus a–z, 0–9, - und _");
            }
            if !seen.insert(&a.id) {
                return fail(&format!("Fassung „{}“ doppelt", a.id));
            }
            if a.title.trim().is_empty() {
                return fail(&format!("Fassung „{}“: title ist Pflicht", a.id));
            }
            if a.values.is_empty() {
                return fail(&format!("Fassung „{}“ nennt keine Werte", a.id));
            }
        }
        Ok(t)
    }

    /// Liest eine Datei mit allen Fassungen (CMD-009/AK12).
    pub fn all_from_toml(text: &str, file: &str) -> Result<Vec<PresetTemplate>, String> {
        PresetTemplate::from_toml(text, file).map(PresetTemplate::expand)
    }

    /// Die Vorlage und je Fassung eine weitere.
    fn expand(mut self) -> Vec<PresetTemplate> {
        let alternatives = std::mem::take(&mut self.alternatives);
        let mut all = vec![self.clone()];
        for a in alternatives {
            let mut t = self.clone();
            t.id = format!("{}-{}", self.id, a.id);
            t.title = a.title;
            t.purpose = a.purpose;
            t.model_name = a.model_name.or(t.model_name);
            for v in &mut t.variants {
                v.values.retain(|k, _| !a.values.contains_key(k));
            }
            t.variants.retain(|v| !v.values.is_empty());
            t.values.extend(a.values);
            all.push(t);
        }
        all
    }

    /// Modellname: der eigene, sonst der aus der Modellangabe (CMD-009/AK11).
    pub fn name_for(&self, model: Option<&str>) -> Option<String> {
        self.model_name.clone().or_else(|| {
            model
                .map(crate::gateway::model_slug)
                .filter(|n| !n.is_empty())
        })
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
    let model_name = t
        .name_for(facts.model_path.as_deref())
        .unwrap_or_else(|| t.id.clone());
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
            Value::String(s) if s.contains(MODEL_PATH) || s.contains(MODEL_DIR) => {
                match &facts.model_path {
                    Some(p) => {
                        let dir = std::path::Path::new(p)
                            .parent()
                            .map(|d| d.to_string_lossy().into_owned())
                            .filter(|d| !d.is_empty())
                            .unwrap_or_else(|| ".".to_string());
                        Value::String(s.replace(MODEL_PATH, p).replace(MODEL_DIR, &dir))
                    }
                    None => {
                        notes.push(format!(
                            "{key}: Modelldatei nicht im Katalog, Wert ungesetzt"
                        ));
                        continue;
                    }
                }
            }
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
