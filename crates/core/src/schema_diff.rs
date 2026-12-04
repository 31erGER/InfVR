//! Vergleich zweier Schemata nach einem Engine-Update (ENG-007/AK4, AK5).

use serde::{Deserialize, Serialize};

use crate::schema::{ParamDef, ParamSchema};
use crate::settings::ParamPath;

/// Änderung an einem in beiden Schemata vorhandenen Parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ParamChange {
    #[ts(as = "String")]
    pub path: ParamPath,
    pub type_changed: bool,
    pub default_changed: bool,
    pub help_changed: bool,
    pub old: ParamDef,
    pub new: ParamDef,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SchemaDiff {
    /// neu hinzugekommen, in der Reihenfolge des neuen Schemas
    #[ts(as = "Vec<String>")]
    pub added: Vec<ParamPath>,
    /// entfallen, in der Reihenfolge des alten Schemas
    #[ts(as = "Vec<String>")]
    pub removed: Vec<ParamPath>,
    pub changed: Vec<ParamChange>,
}

impl SchemaDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

fn entries(schema: &ParamSchema) -> impl Iterator<Item = (ParamPath, &ParamDef)> {
    schema.sections.iter().flat_map(|s| {
        s.params
            .iter()
            .map(move |p| (ParamPath::section(s.key.clone(), p.name.clone()), p))
    })
}

/// Vergleicht Parameter über Abschnitt und Namen.
pub fn diff(old: &ParamSchema, new: &ParamSchema) -> SchemaDiff {
    let mut result = SchemaDiff::default();
    for (path, _) in entries(new) {
        if old.find(&path.section, &path.name).is_none() {
            result.added.push(path);
        }
    }
    for (path, before) in entries(old) {
        match new.find(&path.section, &path.name) {
            None => result.removed.push(path),
            Some(after) => {
                let change = ParamChange {
                    type_changed: before.value_type != after.value_type,
                    default_changed: before.default != after.default,
                    help_changed: before.help != after.help,
                    path,
                    old: before.clone(),
                    new: after.clone(),
                };
                if change.type_changed || change.default_changed || change.help_changed {
                    result.changed.push(change);
                }
            }
        }
    }
    result
}
