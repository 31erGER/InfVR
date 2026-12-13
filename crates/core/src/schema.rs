//! Parameter-Schema einer Engine (ENG-003, ENG-013).
//!
//! Das Schema wird zur Laufzeit aus der installierten Engine ermittelt; dieses Modul enthält
//! nur die Datentypen, das Austauschformat und dessen Prüfung, keine Flag-Namen.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Werttyp eines Parameters (Spec §3.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum ValueType {
    /// Wahrheitswert; `negation` ist das Gegenstück (`--no-flag`), falls die Engine es kennt.
    Bool {
        negation: Option<String>,
    },
    String,
    Integer,
    Float,
    Enum {
        choices: Vec<String>,
    },
    StringList,
    /// JSON-Wert (Objekt oder Liste); vLLM 0.34 liest so z. B. `--allowed-origins` als Liste.
    JsonObject,
    /// Beliebiger Wert außer `null`: Die Engine nimmt mehrere Formen an, z. B. Text oder
    /// Liste (Radiance: `cards: all | [N, ...]`).
    Any,
}

/// Ein Parameter der Engine – auf der Kommandozeile ein Flag, in einer
/// Konfigurationsdatei ein Schlüssel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ParamDef {
    /// Name, wie die Engine ihn erwartet, z. B. `--max-model-len` oder `port`.
    pub name: String,
    pub aliases: Vec<String>,
    pub value_type: ValueType,
    pub default: Option<Value>,
    /// Unveränderter Hilfetext der Engine (FLAG-004/AK1).
    pub help: String,
    pub deprecated: bool,
}

impl ParamDef {
    pub fn new(name: impl Into<String>, value_type: ValueType) -> Self {
        ParamDef {
            name: name.into(),
            aliases: Vec::new(),
            value_type,
            default: None,
            help: String::new(),
            deprecated: false,
        }
    }

    pub fn with_default(mut self, default: Value) -> Self {
        self.default = Some(default);
        self
    }

    pub fn with_aliases(mut self, aliases: &[&str]) -> Self {
        self.aliases = aliases.iter().map(|a| (*a).to_string()).collect();
        self
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = help.into();
        self
    }

    /// Alle Schreibweisen, unter denen der Parameter in einer Befehlszeile auftreten kann.
    pub fn spellings(&self) -> impl Iterator<Item = &str> {
        let negation = match &self.value_type {
            ValueType::Bool { negation: Some(n) } => Some(n.as_str()),
            _ => None,
        };
        std::iter::once(self.name.as_str())
            .chain(self.aliases.iter().map(String::as_str))
            .chain(negation)
    }
}

/// Abschnitt des Schemas (ENG-003/AK7). Bei Kommandozeilen-Engines gibt es genau einen
/// Abschnitt mit leerem Schlüssel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SectionDef {
    pub key: String,
    /// Wiederholbar, z. B. je Modell (ENG-013).
    pub repeatable: bool,
    pub params: Vec<ParamDef>,
}

/// Woher das Schema stammt (ENG-003/AK1, AK2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum SchemaSource {
    /// strukturiertes Auslesen der Parameterdefinition
    Introspection,
    /// Hilfeausgabe als Hauptweg der Engine
    HelpOutput,
    /// Hilfeausgabe, weil der Hauptweg gescheitert ist („Fallback-Parser aktiv")
    HelpOutputFallback,
    /// Parameterliste des Rezepts, weil die Engine keine auswertbare Hilfe ausgibt: „aus dem
    /// Rezept, nicht aus der Engine ermittelt“ (ENG-029/AK3)
    Recipe,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ParamSchema {
    pub sections: Vec<SectionDef>,
    pub source: SchemaSource,
}

/// Fehler beim Einlesen oder Prüfen eines Schemas (ENG-003/AK5, RES-005).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SchemaError {
    #[error("kein gültiges JSON: {0}")]
    Json(String),
    #[error("Format {found} wird nicht unterstützt (erwartet {expected})")]
    UnsupportedFormat { found: u64, expected: u64 },
    #[error("Abschnitt {section:?}: Parameter ohne Namen")]
    EmptyName { section: String },
    #[error("Abschnitt {section:?}: Name {name:?} enthält Leerraum")]
    InvalidName { section: String, name: String },
    #[error("Abschnitt {section:?}: {name:?} ist mehrfach definiert")]
    Duplicate { section: String, name: String },
    #[error("Abschnitt {0:?} ist mehrfach definiert")]
    DuplicateSection(String),
    #[error("die Ausgabe enthält keine erkennbaren Parameter")]
    NoParams,
}

/// Version des Austauschformats zwischen Ermittlungsskript und Produkt.
pub const SCHEMA_FORMAT: u64 = 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSchema {
    format: u64,
    sections: Vec<RawSection>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSection {
    key: String,
    #[serde(default)]
    repeatable: bool,
    params: Vec<RawParam>,
}

#[derive(Deserialize)]
struct RawParam {
    name: String,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default, rename = "type")]
    value_type: Option<String>,
    #[serde(default)]
    choices: Vec<String>,
    #[serde(default)]
    negation: Option<String>,
    #[serde(default)]
    default: Option<Value>,
    #[serde(default)]
    help: String,
    #[serde(default)]
    deprecated: bool,
}

impl RawParam {
    fn into_def(self) -> ParamDef {
        // ENG-003/AK4: unbekannte oder unvollständige Typen werden als Text angeboten.
        let value_type = match self.value_type.as_deref() {
            Some("bool") => ValueType::Bool {
                negation: self.negation.filter(|n| !n.is_empty()),
            },
            Some("integer") => ValueType::Integer,
            Some("float") => ValueType::Float,
            Some("enum") if !self.choices.is_empty() => ValueType::Enum {
                choices: self.choices,
            },
            Some("string_list") => ValueType::StringList,
            Some("json") => ValueType::JsonObject,
            Some("any") => ValueType::Any,
            _ => ValueType::String,
        };
        ParamDef {
            name: self.name,
            aliases: self.aliases,
            value_type,
            default: self.default.filter(|v| !v.is_null()),
            help: self.help,
            deprecated: self.deprecated,
        }
    }
}

impl ParamSchema {
    /// Liest das Austauschformat (siehe `docs/schema-format.md`) und prüft es.
    pub fn from_json(text: &str, source: SchemaSource) -> Result<ParamSchema, SchemaError> {
        let raw: RawSchema =
            serde_json::from_str(text).map_err(|e| SchemaError::Json(e.to_string()))?;
        if raw.format != SCHEMA_FORMAT {
            return Err(SchemaError::UnsupportedFormat {
                found: raw.format,
                expected: SCHEMA_FORMAT,
            });
        }
        let schema = ParamSchema {
            source,
            sections: raw
                .sections
                .into_iter()
                .map(|s| SectionDef {
                    key: s.key,
                    repeatable: s.repeatable,
                    params: s.params.into_iter().map(RawParam::into_def).collect(),
                })
                .collect(),
        };
        schema.validate()?;
        Ok(schema)
    }

    /// Prüft Eindeutigkeit und Form der Namen (ENG-003/AK5).
    pub fn validate(&self) -> Result<(), SchemaError> {
        let mut section_keys = BTreeSet::new();
        for section in &self.sections {
            if !section_keys.insert(section.key.as_str()) {
                return Err(SchemaError::DuplicateSection(section.key.clone()));
            }
            let mut seen = BTreeSet::new();
            for param in &section.params {
                if param.name.is_empty() {
                    return Err(SchemaError::EmptyName {
                        section: section.key.clone(),
                    });
                }
                for spelling in param.spellings() {
                    if spelling.is_empty() || spelling.chars().any(char::is_whitespace) {
                        return Err(SchemaError::InvalidName {
                            section: section.key.clone(),
                            name: spelling.to_string(),
                        });
                    }
                    if !seen.insert(spelling) {
                        return Err(SchemaError::Duplicate {
                            section: section.key.clone(),
                            name: spelling.to_string(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn param_count(&self) -> usize {
        self.sections.iter().map(|s| s.params.len()).sum()
    }

    pub fn section(&self, key: &str) -> Option<&SectionDef> {
        self.sections.iter().find(|s| s.key == key)
    }

    /// Sucht einen Parameter über seinen Namen (nicht über Aliasse).
    pub fn find(&self, section: &str, name: &str) -> Option<&ParamDef> {
        self.section(section)?
            .params
            .iter()
            .find(|p| p.name == name)
    }

    /// Sucht einen Parameter über eine beliebige Schreibweise (Name, Alias, Negation).
    pub fn find_spelling(&self, section: &str, spelling: &str) -> Option<&ParamDef> {
        self.section(section)?
            .params
            .iter()
            .find(|p| p.spellings().any(|s| s == spelling))
    }
}
