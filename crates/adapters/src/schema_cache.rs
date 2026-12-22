//! Zwischenspeicher der Schemata je Installation (ENG-011) und Erkennen von Engine-Updates
//! (ENG-007).

use std::path::PathBuf;

use infvr_core::engine::EngineInstallation;
use infvr_core::schema::ParamSchema;
use infvr_core::schema_diff::{SchemaDiff, diff};
use serde::{Deserialize, Serialize};

use crate::engines::{EngineAdapter, SchemaReadError};
use crate::files::write_atomic;

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    fingerprint: String,
    version: String,
    schema: ParamSchema,
}

/// Geänderter Stand einer Engine (ENG-007/AK4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SchemaChange {
    pub old_version: String,
    pub new_version: String,
    pub diff: SchemaDiff,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SchemaOutcome {
    pub schema: ParamSchema,
    pub from_cache: bool,
    /// Version laut Erkennung beim Ermitteln
    pub version: String,
    pub fingerprint: String,
    /// gesetzt, wenn ein zuvor gespeichertes Schema abwich
    pub changes: Option<SchemaChange>,
}

#[derive(Debug, Clone)]
pub struct SchemaCache {
    dir: PathBuf,
}

impl SchemaCache {
    pub fn new(dir: PathBuf) -> Self {
        SchemaCache { dir }
    }

    fn path(&self, inst: &EngineInstallation) -> PathBuf {
        self.dir.join(format!("{}.json", inst.id))
    }

    /// Zuletzt ermitteltes Schema, ohne die Engine zu fragen und ohne zu prüfen, ob sie sich
    /// seitdem geändert hat (CMD-010/AK5).
    pub fn known(&self, inst: &EngineInstallation) -> Option<ParamSchema> {
        std::fs::read_to_string(self.path(inst))
            .ok()
            .and_then(|t| serde_json::from_str::<Entry>(&t).ok())
            .map(|e| e.schema)
            .filter(|s| s.validate().is_ok())
    }

    /// Zahl der Parameter des zwischengespeicherten Schemas, ohne die Engine zu fragen
    /// (Systemprüfung, START-005); `None`, wenn noch keines ermittelt oder es beschädigt ist.
    pub fn cached_param_count(&self, inst: &EngineInstallation) -> Option<usize> {
        self.known(inst).map(|s| s.param_count())
    }

    /// Liefert das Schema: aus dem Zwischenspeicher, solange der Fingerabdruck stimmt und
    /// `refresh` nicht gesetzt ist; sonst neu ermittelt und mit dem alten verglichen.
    /// Ein beschädigter Eintrag wird verworfen (ENG-011/AK3).
    pub fn get(
        &self,
        adapter: &dyn EngineAdapter,
        inst: &EngineInstallation,
        refresh: bool,
    ) -> Result<SchemaOutcome, SchemaReadError> {
        self.get_with(adapter, inst, refresh, None, None)
    }

    /// Wie [`SchemaCache::get`]; scheitert die Ermittlung, gilt `fallback`, etwa die
    /// Parameterliste eines Rezepts (ENG-029/AK3). `context` ist der Endpunkt der
    /// Container-Laufzeit, auf dem das Image liegt; `None`: der aktive (ENG-033).
    #[allow(clippy::too_many_arguments)]
    pub fn get_with(
        &self,
        adapter: &dyn EngineAdapter,
        inst: &EngineInstallation,
        refresh: bool,
        fallback: Option<ParamSchema>,
        context: Option<&str>,
    ) -> Result<SchemaOutcome, SchemaReadError> {
        let fingerprint = crate::engines::install_fingerprint(adapter, inst);
        let path = self.path(inst);
        let cached: Option<Entry> = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .filter(|e: &Entry| e.schema.validate().is_ok());

        if let Some(entry) = &cached {
            if !refresh && entry.fingerprint == fingerprint {
                return Ok(SchemaOutcome {
                    schema: entry.schema.clone(),
                    from_cache: true,
                    version: entry.version.clone(),
                    fingerprint,
                    changes: None,
                });
            }
        }

        let version = crate::engines::detect_install(adapter, inst, context)
            .map(|d| d.version)
            .unwrap_or_else(|_| inst.detected_version.clone());
        let schema = match (
            crate::engines::read_install_schema(adapter, inst, context),
            fallback,
        ) {
            (Ok(schema), _) => schema,
            (Err(_), Some(fallback)) => fallback,
            (Err(e), None) => return Err(e),
        };
        let changes = cached.and_then(|old| {
            let d = diff(&old.schema, &schema);
            (!d.is_empty() || old.version != version).then(|| SchemaChange {
                old_version: old.version,
                new_version: version.clone(),
                diff: d,
            })
        });
        let entry = Entry {
            fingerprint: fingerprint.clone(),
            version: version.clone(),
            schema,
        };
        if let Ok(json) = serde_json::to_string(&entry) {
            // Ein nicht schreibbarer Zwischenspeicher verlangsamt nur, er verhindert nichts.
            let _ = write_atomic(&path, json.as_bytes());
        }
        Ok(SchemaOutcome {
            schema: entry.schema,
            from_cache: false,
            version,
            fingerprint,
            changes,
        })
    }
}
