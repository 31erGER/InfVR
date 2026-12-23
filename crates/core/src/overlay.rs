//! Kuratierte Gruppierung der Parameter über eine Zuordnungsdatei (FLAG-012).
//!
//! Die Datei beeinflusst nur Kategorie, Reihenfolge und Einstufung als Basis-Parameter. Sie
//! hat keine Felder, um Parameter zu verbergen, umzubenennen oder im Typ zu ändern; fehlt
//! sie oder ist sie fehlerhaft, bleibt jeder Parameter des Schemas bedienbar.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::schema::ParamSchema;
use crate::settings::ParamPath;

pub const UNCATEGORIZED_ID: &str = "uncategorized";
pub const UNCATEGORIZED_TITLE: &str = "Nicht zugeordnet";
pub const OVERLAY_FORMAT: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryDef {
    pub id: String,
    pub title: String,
    /// Ein Satz zur Wirkung der Kategorie (z. B. „Passt es auf die GPU?"),
    /// wird unter dem Gruppennamen gezeigt. Fehlt er, bleibt die Gruppe gültig.
    #[serde(default)]
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverlayEntry {
    pub category: String,
    /// kleiner = weiter oben
    #[serde(default = "default_priority")]
    pub priority: u16,
    /// Basis-Parameter, ohne Experten-Umschalter sichtbar (FLAG-013)
    #[serde(default)]
    pub basic: bool,
}

fn default_priority() -> u16 {
    u16::MAX
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overlay {
    pub format: u64,
    #[serde(default)]
    pub categories: Vec<CategoryDef>,
    /// Schlüssel: Parametername bzw. `abschnitt.name`
    #[serde(default)]
    pub params: BTreeMap<String, OverlayEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OverlayError {
    #[error("Zuordnungsdatei ist kein gültiges TOML: {0}")]
    Toml(String),
    #[error("Zuordnungsdatei hat Format {found}, unterstützt wird {expected}")]
    UnsupportedFormat { found: u64, expected: u64 },
}

impl Overlay {
    pub fn from_toml(text: &str) -> Result<Overlay, OverlayError> {
        let overlay: Overlay =
            toml::from_str(text).map_err(|e| OverlayError::Toml(e.to_string()))?;
        if overlay.format != OVERLAY_FORMAT {
            return Err(OverlayError::UnsupportedFormat {
                found: overlay.format,
                expected: OVERLAY_FORMAT,
            });
        }
        Ok(overlay)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct GroupedParam {
    /// Schlüssel wie in der Zuordnungsdatei
    pub key: String,
    pub section: String,
    pub name: String,
    pub priority: Option<u16>,
    pub basic: bool,
    /// nicht in der Zuordnungsdatei genannt (FLAG-012/AK2)
    pub is_new: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Group {
    pub id: String,
    pub title: String,
    /// Wirkung der Gruppe in einem Satz; leer, wenn die Zuordnung keinen Hinweis nennt.
    pub hint: String,
    pub params: Vec<GroupedParam>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Grouping {
    pub groups: Vec<Group>,
    /// Hinweise zu Unstimmigkeiten der Zuordnungsdatei (FLAG-012/AK4)
    pub warnings: Vec<String>,
}

/// Ordnet die Parameter des Schemas den Kategorien der Zuordnungsdatei zu.
pub fn group(schema: &ParamSchema, overlay: Option<&Overlay>) -> Grouping {
    let mut warnings = Vec::new();
    let mut buckets: Vec<Group> = Vec::new();
    let mut seen_categories = BTreeSet::new();
    if let Some(overlay) = overlay {
        for cat in &overlay.categories {
            if seen_categories.insert(cat.id.as_str()) && cat.id != UNCATEGORIZED_ID {
                buckets.push(Group {
                    id: cat.id.clone(),
                    title: cat.title.clone(),
                    hint: cat.hint.clone(),
                    params: Vec::new(),
                });
            } else {
                warnings.push(format!("Kategorie {:?} ist mehrfach definiert", cat.id));
            }
        }
    }
    let mut rest = Group {
        id: UNCATEGORIZED_ID.into(),
        title: UNCATEGORIZED_TITLE.into(),
        hint: String::new(),
        params: Vec::new(),
    };

    let mut known_keys = BTreeSet::new();
    for section in &schema.sections {
        for param in &section.params {
            let key = ParamPath::section(section.key.clone(), param.name.clone()).schema_key();
            known_keys.insert(key.clone());
            let entry = overlay.and_then(|o| o.params.get(&key));
            let mut grouped = GroupedParam {
                key: key.clone(),
                section: section.key.clone(),
                name: param.name.clone(),
                priority: entry.map(|e| e.priority),
                basic: entry.is_some_and(|e| e.basic),
                is_new: overlay.is_some() && entry.is_none(),
            };
            match entry.and_then(|e| buckets.iter_mut().find(|b| b.id == e.category)) {
                Some(bucket) => bucket.params.push(grouped),
                None => {
                    if let Some(e) = entry {
                        warnings.push(format!(
                            "{key}: Kategorie {:?} ist nicht definiert",
                            e.category
                        ));
                        grouped.basic = false;
                    }
                    rest.params.push(grouped);
                }
            }
        }
    }

    if let Some(overlay) = overlay {
        for key in overlay.params.keys() {
            if !known_keys.contains(key) {
                warnings.push(format!(
                    "Zuordnungsdatei nennt {key}, das Schema der Engine kennt es nicht"
                ));
            }
        }
    }

    for bucket in &mut buckets {
        bucket
            .params
            .sort_by(|a, b| (a.priority, &a.key).cmp(&(b.priority, &b.key)));
    }
    buckets.retain(|b| !b.params.is_empty());
    if !rest.params.is_empty() {
        buckets.push(rest);
    }
    Grouping {
        groups: buckets,
        warnings,
    }
}
