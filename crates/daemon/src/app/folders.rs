//! Ordner der Modelle und Presets (MDL-018, CMD-005/AK5): was gilt, was ein angegebener
//! Ordner enthält, und der Umzug der Presets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use infvr_adapters::catalog::{known_files, probe, scan_folder};
use infvr_adapters::engines;
use infvr_adapters::files::writable;
use infvr_core::app_settings::AppSettings;
use infvr_core::catalog::{DEFAULT_DEPTH, EntryState, ModelFormat, ModelLocation, usable_with};
use infvr_core::recommend::{Entry, Recorded, local_path, target};

use super::{App, bad};
use crate::protocol::{
    EngineCount, EngineFolder, FolderCheck, FolderState, Folders, FormatCount, RemoteError,
};

/// Länger prüft niemand gern; ein Netzlaufwerk darf die Oberfläche nicht aufhalten.
const CHECK_LIMIT: Duration = Duration::from_secs(10);

/// Absoluter Pfad aus einer Eingabe: `~` aufgelöst, ohne Schrägstrich am Ende.
fn absolute(input: &str) -> Result<String, RemoteError> {
    let text = input.trim();
    let home = || std::env::var("HOME").ok().filter(|h| !h.is_empty());
    let full = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            format!(
                "{}{rest}",
                home().ok_or_else(|| bad("HOME ist nicht gesetzt"))?
            )
        }
        _ => text.to_string(),
    };
    if !full.starts_with('/') || full.split('/').any(|c| c == "..") {
        return Err(bad(format!(
            "„{text}“ ist kein vollständiger Pfad; er beginnt mit / oder ~"
        )));
    }
    let short = full.trim_end_matches('/');
    Ok(if short.is_empty() { "/" } else { short }.to_string())
}

impl App {
    /// Ablage ohne eigene Wahl: `<Datenverzeichnis>/modelle`
    fn default_models_dir(&self) -> PathBuf {
        self.inner.dirs.data.join("modelle")
    }

    /// Ziel der Downloads für eine Engine-Art (MDL-018/AK3)
    fn models_dir_for(&self, kind: &str) -> PathBuf {
        self.settings()
            .engine_model_dirs
            .get(kind)
            .map_or_else(|| self.download_dir(), PathBuf::from)
    }

    /// Modellordner eines Eintrags der Empfehlungsliste: wo er liegt oder unvollständig
    /// liegt, sonst wohin ein neuer Download kommt (MDL-018/AK4).
    pub(super) fn entry_dir(&self, entry: &Entry, rec: Option<&Recorded>) -> PathBuf {
        let wanted = self.models_dir_for(&entry.engine);
        let text = |d: &Path| d.display().to_string();
        if let Some(r) = rec.filter(|r| r.begun()) {
            // Vermerke vor dem 17.12.2026 nennen den Ordner nicht
            let dir = r
                .dir
                .as_ref()
                .map_or_else(|| self.default_models_dir(), PathBuf::from);
            if target(entry, &text(&dir)).is_some_and(|t| Path::new(&t).exists()) {
                return dir;
            }
        }
        let there = |d: &Path| local_path(entry, &text(d)).is_some_and(|p| Path::new(&p).exists());
        [wanted.clone(), self.download_dir()]
            .into_iter()
            .find(|d| there(d))
            .unwrap_or(wanted)
    }

    /// Modellordner, in den das System diesen Eintrag geladen hat. Gelöscht wird nur dort: Im
    /// eingestellten Ordner kann eine gleichnamige Datei des Benutzers liegen (DL-007/AK3).
    pub(super) fn own_dir(&self, entry: &Entry, rec: &Recorded) -> String {
        rec.dir
            .clone()
            .unwrap_or_else(|| self.entry_dir(entry, Some(rec)).display().to_string())
    }

    /// Ordner, die der Katalog von selbst durchsucht: der Modellordner, abweichende Ordner
    /// und frühere Ordner, in die das System geladen hat (MDL-018/AK1, AK3, AK4).
    pub(super) fn model_folders(&self) -> Vec<PathBuf> {
        let mut dirs = vec![self.download_dir()];
        let mut add = |d: PathBuf| {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        };
        for d in self.settings().engine_model_dirs.values() {
            add(PathBuf::from(d));
        }
        let old = self.default_models_dir();
        if std::fs::read_dir(&old).is_ok_and(|mut d| d.next().is_some()) {
            add(old);
        }
        for dir in self
            .records()
            .values()
            .filter(|r| r.owned)
            .filter_map(|r| r.dir.as_ref())
        {
            if Path::new(dir).is_dir() {
                add(PathBuf::from(dir));
            }
        }
        dirs
    }

    /// Formate aller Adapter und die verbreiteten Modelldateien (MDL-006/AK2, MDL-018/AK5)
    pub(super) fn model_formats(&self) -> Vec<ModelFormat> {
        let mut formats: Vec<ModelFormat> = Vec::new();
        let known = known_files().iter().map(|k| k.model_format());
        for f in engines::all()
            .iter()
            .flat_map(|a| a.model_formats())
            .chain(known)
        {
            if !formats.iter().any(|x| x.id == f.id) {
                formats.push(f);
            }
        }
        formats
    }

    pub(super) fn folders(&self) -> Folders {
        let s = self.settings();
        let installed = self.installations().list().unwrap_or_default();
        let engines = engines::all()
            .iter()
            .map(|a| a.profile())
            .filter(|p| {
                installed.iter().any(|i| i.kind == p.kind)
                    || s.engine_model_dirs.contains_key(&p.kind)
            })
            .map(|p| EngineFolder {
                path: s.engine_model_dirs.get(&p.kind).cloned(),
                kind: p.kind,
                title: p.title,
            })
            .collect();
        Folders {
            models: self.download_dir().display().to_string(),
            models_chosen: !s.download_dir.is_empty(),
            engines,
            templates: self.template_dir(&s).display().to_string(),
            templates_chosen: !s.template_dir.is_empty(),
            templates_suggested: self.suggested_template_dir(&s),
            template_count: u32::try_from(self.presets().list().presets.len()).unwrap_or(u32::MAX),
        }
    }

    pub(super) fn template_dir(&self, s: &AppSettings) -> PathBuf {
        if s.template_dir.is_empty() {
            self.inner.dirs.presets()
        } else {
            PathBuf::from(&s.template_dir)
        }
    }

    /// `templates` neben dem gewählten Modellordner, wenn dort geschrieben werden darf. Im
    /// Container läge der Ordner außerhalb der Volumes und überdauerte keinen Neubau.
    fn suggested_template_dir(&self, s: &AppSettings) -> Option<String> {
        if !s.template_dir.is_empty() || s.download_dir.is_empty() || self.system_env().container {
            return None;
        }
        let parent = Path::new(&s.download_dir).parent()?;
        let dir = parent.join("templates");
        let usable = if dir.exists() {
            writable(&dir)
        } else {
            writable(parent)
        };
        usable.then(|| dir.display().to_string())
    }

    /// Kopiert die Presets in den Ordner, den `next` nennt (CMD-005/AK5); Rückgabe: Dateien,
    /// die nach dem Speichern der Einstellung am alten Ort überflüssig sind.
    pub(super) fn copy_templates(&self, next: &AppSettings) -> Result<Vec<PathBuf>, RemoteError> {
        self.presets()
            .copy_to(&self.template_dir(next))
            .map_err(bad)
    }

    /// Prüft einen Modellordner, ohne ihn zu übernehmen (MDL-018/AK1, AK2, AK5).
    pub(super) fn check_folder(
        &self,
        input: &str,
        create: bool,
    ) -> Result<FolderCheck, RemoteError> {
        let path = absolute(input)?;
        let dir = Path::new(&path);
        if create && !dir.exists() {
            std::fs::create_dir_all(dir)
                .map_err(|e| bad(format!("{path} lässt sich nicht anlegen: {e}")))?;
        }
        let formats = self.model_formats();
        let look = |p: &str| {
            let location = ModelLocation::Path {
                path: p.to_string(),
            };
            probe(&location, None, &formats, false)
        };
        let itself = look(&path);
        let state = match itself.state {
            EntryState::Missing => FolderState::Missing,
            _ if !itself.facts.formats.is_empty() => FolderState::Model,
            _ if dir.is_file() => FolderState::File,
            _ if std::fs::read_dir(dir).is_err() => FolderState::Unreadable,
            _ => FolderState::Ok,
        };
        let mut check = FolderCheck {
            path: path.clone(),
            state,
            writable: writable(dir),
            found: 0,
            formats: Vec::new(),
            engines: Vec::new(),
            incomplete: false,
        };
        if state != FolderState::Ok {
            return Ok(check);
        }
        let (cancel, started) = (AtomicBool::new(false), Instant::now());
        let late = || started.elapsed() > CHECK_LIMIT;
        let scan = scan_folder(dir, DEFAULT_DEPTH, &formats, &cancel, &mut |_, _, _| {
            if late() {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        check.incomplete = scan.incomplete;
        let engines: Vec<_> = self
            .installations()
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|i| {
                let ids: Vec<String> = engines::by_kind(&i.kind)
                    .map(|a| a.model_formats().into_iter().map(|f| f.id).collect())
                    .unwrap_or_default();
                (i, ids)
            })
            .collect();
        let mut usable = vec![0u32; engines.len()];
        let mut per_format: BTreeMap<String, u32> = BTreeMap::new();
        for model in &scan.found {
            if late() {
                check.incomplete = true;
                break;
            }
            check.found += 1;
            let found = look(&model.display().to_string()).facts.formats;
            if let Some(id) = found.first() {
                *per_format.entry(id.clone()).or_default() += 1;
            }
            for (n, (_, ids)) in usable.iter_mut().zip(&engines) {
                *n += u32::from(usable_with(&found, ids));
            }
        }
        check.formats = per_format
            .into_iter()
            .map(|(id, count)| FormatCount {
                title: formats
                    .iter()
                    .find(|f| f.id == id)
                    .map_or(id, |f| f.title.clone()),
                count,
            })
            .collect();
        check.engines = engines
            .into_iter()
            .zip(usable)
            .map(|((i, ids), usable)| EngineCount {
                reads: formats
                    .iter()
                    .filter(|f| ids.contains(&f.id))
                    .map(|f| f.title.clone())
                    .collect(),
                engine_id: i.id,
                name: i.name,
                kind: i.kind,
                usable,
            })
            .collect();
        Ok(check)
    }
}
