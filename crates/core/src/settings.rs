//! Starteinstellungen: gesetzte Parameterwerte, Umgebungsvariablen und Freitext-Argumente.
//!
//! Es werden nur vom Benutzer gesetzte Werte geführt; für alle anderen gilt der Standard der
//! Engine (FLAG-005).

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::schema::ParamSchema;

/// Ort eines Parameters im gegliederten Schema.
///
/// Textform: `name` (oberste Ebene, z. B. `--port`), `abschnitt.name` oder
/// `abschnitt[exemplar].name` für wiederholbare Abschnitte.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamPath {
    pub section: String,
    pub instance: Option<String>,
    pub name: String,
}

impl ParamPath {
    pub fn top(name: impl Into<String>) -> Self {
        ParamPath {
            section: String::new(),
            instance: None,
            name: name.into(),
        }
    }

    pub fn section(section: impl Into<String>, name: impl Into<String>) -> Self {
        ParamPath {
            section: section.into(),
            instance: None,
            name: name.into(),
        }
    }

    pub fn instance(
        section: impl Into<String>,
        instance: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        ParamPath {
            section: section.into(),
            instance: Some(instance.into()),
            name: name.into(),
        }
    }

    /// Schlüssel ohne Exemplar, z. B. für die Zuordnungsdatei: `models.path`.
    pub fn schema_key(&self) -> String {
        if self.section.is_empty() {
            self.name.clone()
        } else {
            format!("{}.{}", self.section, self.name)
        }
    }
}

impl fmt::Display for ParamPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.section, &self.instance) {
            (s, _) if s.is_empty() => f.write_str(&self.name),
            (s, Some(i)) => write!(f, "{s}[{i}].{}", self.name),
            (s, None) => write!(f, "{s}.{}", self.name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("ungültiger Parameterpfad {0:?}")]
pub struct ParamPathError(pub String);

impl FromStr for ParamPath {
    type Err = ParamPathError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || ParamPathError(text.to_string());
        if text.is_empty() || text.chars().any(char::is_whitespace) {
            return Err(bad());
        }
        if text.starts_with('-') {
            return Ok(ParamPath::top(text));
        }
        if let Some((section, rest)) = text.split_once('[') {
            let (instance, rest) = rest.split_once(']').ok_or_else(bad)?;
            let name = rest.strip_prefix('.').ok_or_else(bad)?;
            if section.is_empty() || section.contains('.') || instance.is_empty() || name.is_empty()
            {
                return Err(bad());
            }
            return Ok(ParamPath::instance(section, instance, name));
        }
        if let Some((section, name)) = text.split_once('.') {
            if section.is_empty() || name.is_empty() {
                return Err(bad());
            }
            return Ok(ParamPath::section(section, name));
        }
        Ok(ParamPath::top(text))
    }
}

impl Serialize for ParamPath {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ParamPath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// Die zum Start nötigen Einstellungen eines Presets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(ts_rs::TS)]
#[ts(export)]
pub struct LaunchSettings {
    /// Modellangabe, wo der Adapter sie außerhalb des Schemas übergibt (z. B. Positionsargument).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_ref: Option<String>,
    /// Zugeordneter Eintrag im Modellkatalog (MDL-012); beim Start gilt dessen Ort, sonst
    /// `model_ref` (Spec v1.2 §4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub model_entry: Option<uuid::Uuid>,
    /// Gesetzte Parameter; alles andere bleibt beim Standard der Engine.
    #[serde(default)]
    #[ts(type = "Record<string, unknown>")]
    pub values: BTreeMap<ParamPath, Value>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Freitext-Argumente, unverändert angehängt (FLAG-008).
    #[serde(default)]
    pub raw_extra: Vec<String>,
    /// Umgebungsvariablen mit geheimem Wert: Variable → Name im Schlüsselbund (FLAG-011).
    #[serde(default)]
    pub secret_env: BTreeMap<String, String>,
}

impl LaunchSettings {
    pub fn set(&mut self, path: ParamPath, value: Value) {
        self.values.insert(path, value);
    }

    pub fn get(&self, path: &ParamPath) -> Option<&Value> {
        self.values.get(path)
    }

    /// Setzt einen Parameter auf den Standard der Engine zurück (FLAG-005/AK3).
    pub fn reset(&mut self, path: &ParamPath) {
        self.values.remove(path);
    }

    /// Ein gesetzter Parameter gilt als geändert (FLAG-005/AK2).
    pub fn is_changed(&self, path: &ParamPath) -> bool {
        self.values.contains_key(path)
    }

    pub fn changed(&self) -> impl Iterator<Item = &ParamPath> {
        self.values.keys()
    }

    /// Gesetzte Parameter, die in den Freitext-Argumenten wiederholt werden (FLAG-008/AK3).
    pub fn raw_duplicates(&self, schema: &ParamSchema) -> Vec<ParamPath> {
        let mut found = Vec::new();
        for token in &self.raw_extra {
            if !token.starts_with('-') {
                continue;
            }
            let spelling = token.split_once('=').map_or(token.as_str(), |(n, _)| n);
            if let Some(def) = schema.find_spelling("", spelling) {
                let path = ParamPath::top(def.name.clone());
                if self.values.contains_key(&path) && !found.contains(&path) {
                    found.push(path);
                }
            }
        }
        found
    }
}
