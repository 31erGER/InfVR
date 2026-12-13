//! Ablage der Regelsätze für Leitplanken (GW-018/AK2, Spec v1.9 §3.1): mitgelieferte
//! Vorlagen aus `assets/leitplanken/`, eigene Fassungen als Dateien `<kennung>.toml` im
//! Datenverzeichnis unter `leitplanken/`. Eine eigene Datei gleichen Namens geht vor, wie bei
//! den Rezepten (ENG-017). Dateien werden bei jedem Aufruf neu gelesen.

use std::path::PathBuf;

use infvr_core::guardrail::{RuleSet, parse_rule_set};

use crate::files::write_atomic;

/// Mitgelieferte Regelsätze: Kennung und Text.
pub const BUNDLED: &[(&str, &str)] = &[(
    "qwen4-denken",
    include_str!("../assets/leitplanken/qwen4-denken.toml"),
)];

/// Herkunft eines Regelsatzes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// mitgelieferte Vorlage
    Bundled,
    /// eigene Datei ohne Vorlage
    Own,
    /// eigene Datei anstelle einer Vorlage
    OwnOverride,
}

/// Ein Regelsatz mit Text, Herkunft und Prüfergebnis.
#[derive(Debug, Clone)]
pub struct GuardrailDoc {
    pub id: String,
    pub text: String,
    pub origin: Origin,
    /// Ort für Meldungen: Pfad der eigenen Datei oder „mitgeliefert“
    pub location: String,
    pub parsed: Result<RuleSet, String>,
}

#[derive(Debug, Clone)]
pub struct GuardrailStore {
    dir: PathBuf,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn bundled(id: &str) -> Option<&'static str> {
    BUNDLED.iter().find(|(b, _)| *b == id).map(|(_, t)| *t)
}

impl GuardrailStore {
    pub fn new(dir: PathBuf) -> Self {
        GuardrailStore { dir }
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.toml"))
    }

    /// Kennungen aller Regelsätze, sortiert.
    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = BUNDLED.iter().map(|(id, _)| id.to_string()).collect();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "toml")
                    && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                    && valid_id(stem)
                {
                    ids.push(stem.to_string());
                }
            }
        }
        ids.sort();
        ids.dedup();
        ids
    }

    fn check(id: &str, text: &str) -> Result<RuleSet, String> {
        let set = parse_rule_set(text).map_err(|e| e.to_string())?;
        if set.id != id {
            return Err(format!(
                "id „{}“ passt nicht zum Dateinamen „{id}.toml“",
                set.id
            ));
        }
        Ok(set)
    }

    /// Regelsatz mit Herkunft; `None`, wenn es ihn nicht gibt.
    pub fn get(&self, id: &str) -> Option<GuardrailDoc> {
        if !valid_id(id) {
            return None;
        }
        let path = self.path(id);
        let (text, origin, location) = match std::fs::read_to_string(&path) {
            Ok(text) => {
                let origin = if bundled(id).is_some() {
                    Origin::OwnOverride
                } else {
                    Origin::Own
                };
                (text, origin, path.display().to_string())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
                bundled(id)?.to_string(),
                Origin::Bundled,
                "mitgeliefert".into(),
            ),
            Err(e) => {
                return Some(GuardrailDoc {
                    id: id.to_string(),
                    text: String::new(),
                    origin: Origin::Own,
                    location: path.display().to_string(),
                    parsed: Err(format!("nicht lesbar: {e}")),
                });
            }
        };
        Some(GuardrailDoc {
            id: id.to_string(),
            parsed: Self::check(id, &text),
            text,
            origin,
            location,
        })
    }

    /// Lädt einen Regelsatz zum Anwenden; die Meldung nennt Datei, Regel und Grund
    /// (GW-018/AK6).
    pub fn load(&self, id: &str) -> Result<RuleSet, String> {
        let doc = self
            .get(id)
            .ok_or_else(|| format!("Regelsatz „{id}“ gibt es nicht ({})", self.dir.display()))?;
        doc.parsed
            .map_err(|e| format!("Regelsatz „{id}“ ({}) ist ungültig: {e}", doc.location))
    }

    /// Speichert eine eigene Fassung, nur wenn sie gültig ist.
    pub fn save(&self, id: &str, text: &str) -> Result<GuardrailDoc, String> {
        if !valid_id(id) {
            return Err(format!("Kennung „{id}“: nur Buchstaben, Ziffern, - und _"));
        }
        Self::check(id, text)?;
        write_atomic(&self.path(id), text.as_bytes()).map_err(|e| e.to_string())?;
        self.get(id)
            .ok_or_else(|| format!("Regelsatz „{id}“ fehlt nach dem Speichern"))
    }

    /// Entfernt die eigene Fassung; danach gilt wieder die Vorlage, falls es eine gibt.
    pub fn reset(&self, id: &str) -> Result<Option<GuardrailDoc>, String> {
        if !valid_id(id) {
            return Err(format!("Kennung „{id}“ ist ungültig"));
        }
        match std::fs::remove_file(self.path(id)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        Ok(self.get(id))
    }
}
