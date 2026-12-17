//! Preset: benannte Starteinstellungen einer Engine-Installation (CMD-001, CMD-005).
//!
//! Gespeichert als menschenlesbare TOML-Datei mit stabiler Reihenfolge der Schlüssel.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::settings::LaunchSettings;

pub const PRESET_FORMAT: u64 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ServerPreset {
    pub id: Uuid,
    pub name: String,
    pub engine_id: Uuid,
    pub settings: LaunchSettings,
    /// Stand des Schemas beim Speichern (Engine-Version)
    pub schema_version_snapshot: String,
    /// Änderungszeitpunkt nach RFC 3339; gesetzt von der Ablage
    pub updated_at: String,
    /// Standard-Preset seines Modells (CMD-008): startet, wenn kein Preset gewählt ist, und
    /// ist über den Modell-Endpunkt erreichbar (GW-002).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub default_for_model: bool,
    /// weitere Modellnamen am Modell-Endpunkt (GW-003/AK1)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub aliases: Vec<String>,
    /// „Nur ein Modell gleichzeitig“ bei Engines mit eigenem Modellwechsel (GW-013/AK2)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub single_model: bool,
    /// Regelsatz der Leitplanken (GW-018); in der Vorgabe keiner (AK1)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guard: Option<crate::guardrail::GuardRef>,
    /// vorläufige Werte aus einer Vorlage, bis der Benutzer sie bestätigt oder ändert
    /// (CMD-009/AK4, DEV-007/AK2)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub provisional: Vec<crate::settings::ParamPath>,
    /// Vorlage, aus der das Preset entstand; nur ein Vermerk (CMD-009/AK6)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub template: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PresetFileError {
    #[error("Template-Datei ist ungültig: {0}")]
    Parse(String),
    #[error("Template-Datei hat Format {found}, unterstützt wird {expected}")]
    UnsupportedFormat { found: u64, expected: u64 },
    #[error("Template lässt sich nicht als TOML schreiben: {0}")]
    Serialize(String),
}

/// Dateiform; Felder in der Reihenfolge, in der sie in der Datei stehen.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetFile {
    format: u64,
    id: Uuid,
    name: String,
    engine_id: Uuid,
    schema_version_snapshot: String,
    updated_at: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    default_for_model: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    single_model: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    guard: Option<crate::guardrail::GuardRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    provisional: Vec<crate::settings::ParamPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    template: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_entry: Option<Uuid>,
    #[serde(default)]
    raw_extra: Vec<String>,
    #[serde(default)]
    values: std::collections::BTreeMap<crate::settings::ParamPath, serde_json::Value>,
    #[serde(default)]
    env: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    secret_env: std::collections::BTreeMap<String, String>,
}

impl ServerPreset {
    pub fn new(id: Uuid, name: impl Into<String>, engine_id: Uuid) -> Self {
        ServerPreset {
            id,
            name: name.into(),
            engine_id,
            settings: LaunchSettings::default(),
            schema_version_snapshot: String::new(),
            updated_at: String::new(),
            default_for_model: false,
            aliases: Vec::new(),
            single_model: false,
            guard: None,
            provisional: Vec::new(),
            template: None,
        }
    }

    pub fn to_toml(&self) -> Result<String, PresetFileError> {
        let file = PresetFile {
            format: PRESET_FORMAT,
            id: self.id,
            name: self.name.clone(),
            engine_id: self.engine_id,
            schema_version_snapshot: self.schema_version_snapshot.clone(),
            updated_at: self.updated_at.clone(),
            default_for_model: self.default_for_model,
            aliases: self.aliases.clone(),
            single_model: self.single_model,
            guard: self.guard.clone(),
            provisional: self.provisional.clone(),
            template: self.template.clone(),
            model_ref: self.settings.model_ref.clone(),
            model_entry: self.settings.model_entry,
            raw_extra: self.settings.raw_extra.clone(),
            values: self.settings.values.clone(),
            env: self.settings.env.clone(),
            secret_env: self.settings.secret_env.clone(),
        };
        toml::to_string(&file).map_err(|e| PresetFileError::Serialize(e.to_string()))
    }

    pub fn from_toml(text: &str) -> Result<ServerPreset, PresetFileError> {
        let file: PresetFile =
            toml::from_str(text).map_err(|e| PresetFileError::Parse(e.to_string()))?;
        if file.format != PRESET_FORMAT {
            return Err(PresetFileError::UnsupportedFormat {
                found: file.format,
                expected: PRESET_FORMAT,
            });
        }
        Ok(ServerPreset {
            id: file.id,
            name: file.name,
            engine_id: file.engine_id,
            schema_version_snapshot: file.schema_version_snapshot,
            updated_at: file.updated_at,
            default_for_model: file.default_for_model,
            aliases: file.aliases,
            single_model: file.single_model,
            guard: file.guard,
            provisional: file.provisional,
            template: file.template,
            settings: LaunchSettings {
                model_ref: file.model_ref,
                model_entry: file.model_entry,
                values: file.values,
                env: file.env,
                secret_env: file.secret_env,
                raw_extra: file.raw_extra,
            },
        })
    }
}

impl ServerPreset {
    /// Kopie mit neuer Kennung und neuem Namen; unabhängig vom Original (CMD-004/AK2).
    pub fn duplicate(&self, id: Uuid, name: impl Into<String>) -> ServerPreset {
        ServerPreset {
            id,
            name: name.into(),
            ..self.clone()
        }
    }

    /// Wahr, wenn sich Inhalt oder Name unterscheiden; der Zeitstempel zählt nicht
    /// (CMD-004/AK1, CMD-005/AK2).
    pub fn differs_from(&self, other: &ServerPreset) -> bool {
        self.id != other.id
            || self.name != other.name
            || self.engine_id != other.engine_id
            || self.settings != other.settings
            || self.schema_version_snapshot != other.schema_version_snapshot
            || self.default_for_model != other.default_for_model
            || self.aliases != other.aliases
            || self.single_model != other.single_model
            || self.guard != other.guard
            || self.provisional != other.provisional
            || self.template != other.template
    }

    /// Vermerk „vorläufig“ entfällt für Werte, die der Benutzer gegenüber `before` geändert
    /// hat (CMD-009/AK4).
    pub fn settle_provisional(&mut self, before: &ServerPreset) {
        let settings = &self.settings;
        self.provisional
            .retain(|p| settings.values.get(p) == before.settings.values.get(p));
    }
}

/// Bezeichnung der Gruppe für Presets ohne gesonderte Modellangabe.
pub const NO_MODEL: &str = "(ohne Modellangabe)";

/// Presets nach Modell gruppiert, Gruppen und Presets nach Namen sortiert (CMD-002/AK1).
pub fn group_by_model(presets: &[ServerPreset]) -> Vec<(String, Vec<&ServerPreset>)> {
    let mut groups: std::collections::BTreeMap<String, Vec<&ServerPreset>> = Default::default();
    for p in presets {
        let key = p
            .settings
            .model_ref
            .clone()
            .unwrap_or_else(|| NO_MODEL.to_string());
        groups.entry(key).or_default().push(p);
    }
    groups
        .into_iter()
        .map(|(model, mut list)| {
            list.sort_by(|a, b| a.name.cmp(&b.name));
            (model, list)
        })
        .collect()
}
