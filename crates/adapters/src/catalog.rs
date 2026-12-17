//! Modellkatalog auf dem Dateisystem (MDL-003, MDL-004, MDL-006, MDL-007, MDL-015).
//!
//! Nur lesend: Verzeichniseinträge, Größen, Zeitpunkte und kleine Beschreibungsdateien
//! (`config.json`, höchstens [`READ_LIMIT_BYTES`]). Gewichte werden nie gelesen, nichts wird
//! angelegt, geändert oder gelöscht.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use infvr_core::catalog::{
    DirListing, EntryState, FormatMatcher, KnownFile, KnownFiles, ModelFacts, ModelFormat,
    ModelLocation, READ_LIMIT_BYTES, detect_formats, facts_from_config,
};
use serde::{Deserialize, Serialize};

use crate::files::rfc3339;
use crate::models::current_snapshot;

/// Höchstens so viele Ordner je Quelle (Spec §6)
pub const MAX_VISITED: u64 = 20_000;

/// Ordner eines Eintrags im Hugging-Face-Cache
fn hub_repo(hub: &Path, id: &str) -> PathBuf {
    hub.join(format!("models--{}", id.replace('/', "--")))
}

/// Wo die Dateien eines Eintrags liegen: der Pfad bzw. der aktuelle Snapshot im Cache.
pub fn location_dir(location: &ModelLocation, hub: Option<&Path>) -> Option<PathBuf> {
    match location {
        ModelLocation::Path { path } => Some(PathBuf::from(path)),
        ModelLocation::HubId { id } => current_snapshot(&hub_repo(hub?, id)),
    }
}

/// Ortsschlüssel mit aufgelöstem Pfad (Spec §4): Verknüpfungen aufgelöst; ein Pfad in den
/// Hugging-Face-Cache gehört zum Cache-Eintrag (MDL-003/AK4, MDL-004/AK3).
pub fn location_key(location: &ModelLocation, hub: Option<&Path>) -> String {
    match location {
        ModelLocation::HubId { id } => format!("hub:{id}"),
        ModelLocation::Path { path } => {
            let Ok(canon) = std::fs::canonicalize(path) else {
                return format!("path:{path}");
            };
            if let Some(hub) = hub.and_then(|h| std::fs::canonicalize(h).ok())
                && let Ok(rest) = canon.strip_prefix(&hub)
                && let Some(first) = rest.components().next()
                && let Some(repo) = first
                    .as_os_str()
                    .to_str()
                    .and_then(|s| s.strip_prefix("models--"))
            {
                return format!("hub:{}", repo.replacen("--", "/", 1));
            }
            format!("path:{}", canon.display())
        }
    }
}

/// Ergebnis der Erkennung eines Orts.
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub state: EntryState,
    pub facts: ModelFacts,
    /// tatsächlich gelesene Bytes (MDL-006/AK3)
    pub bytes_read: u64,
}

/// Stabiler 64-Bit-Hash (FNV-1a) für Fingerabdrücke, unabhängig von der Rust-Version.
fn fnv(bytes: &[u8], mut hash: u64) -> u64 {
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;

fn secs(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Einträge eines Ordners: Name, Größe (Verknüpfungen aufgelöst), Änderungszeit, Ordner?
/// Ein Verzeichniseintrag: Name, Größe, Änderungszeit, ist Ordner
type DirEntryInfo = (String, u64, Option<SystemTime>, bool);

fn entries(dir: &Path) -> std::io::Result<Vec<DirEntryInfo>> {
    let mut out: Vec<_> = std::fs::read_dir(dir)?
        .flatten()
        .map(|e| {
            let meta = std::fs::metadata(e.path()).ok();
            (
                e.file_name().to_string_lossy().into_owned(),
                meta.as_ref().map_or(0, |m| m.len()),
                meta.as_ref().and_then(|m| m.modified().ok()),
                meta.as_ref().is_some_and(|m| m.is_dir()),
            )
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Liest `config.json` höchstens bis zur Grenze; Ergebnis, gelesene Bytes, Hinweis.
fn read_config(dir: &Path, size: u64) -> (Option<serde_json::Value>, u64, Option<String>) {
    if size > READ_LIMIT_BYTES {
        return (
            None,
            0,
            Some(format!(
                "config.json ist größer als {} MiB und wird nicht gelesen",
                READ_LIMIT_BYTES / (1024 * 1024)
            )),
        );
    }
    let mut text = String::new();
    match std::fs::File::open(dir.join("config.json"))
        .and_then(|f| f.take(READ_LIMIT_BYTES).read_to_string(&mut text))
    {
        Err(e) => (None, 0, Some(format!("config.json nicht lesbar: {e}"))),
        Ok(n) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(v) if v.is_object() => (Some(v), n as u64, None),
            Ok(_) => (
                None,
                n as u64,
                Some("config.json ist kein JSON-Objekt".into()),
            ),
            Err(e) => (None, n as u64, Some(format!("config.json beschädigt: {e}"))),
        },
    }
}

/// Belegter Speicherplatz eines Ordners (Dateien, Verknüpfungen aufgelöst), ohne
/// doppelt gezählte Ziele und mit Tiefengrenze.
fn tree_size(dir: &Path, depth: u8, seen: &mut BTreeSet<PathBuf>) -> u64 {
    let Ok(list) = std::fs::read_dir(dir) else {
        return 0;
    };
    list.flatten()
        .map(|e| {
            let p = e.path();
            let Ok(canon) = std::fs::canonicalize(&p) else {
                return 0;
            };
            if !seen.insert(canon.clone()) {
                return 0;
            }
            match std::fs::metadata(&canon) {
                Ok(m) if m.is_dir() && depth > 0 => tree_size(&canon, depth - 1, seen),
                Ok(m) if m.is_file() => m.len(),
                _ => 0,
            }
        })
        .sum()
}

/// Fingerabdruck aus Namen, Größen und Änderungszeiten (Spec §6); Inhalte werden nicht
/// gelesen.
fn hash_listing(list: &[DirEntryInfo]) -> String {
    let mut hash = FNV_START;
    for (name, size, modified, _) in list {
        hash = fnv(name.as_bytes(), hash);
        hash = fnv(&size.to_le_bytes(), hash);
        hash = fnv(&modified.map_or(0, secs).to_le_bytes(), hash);
    }
    format!("{hash:016x}")
}

/// Nur der Fingerabdruck eines Orts, ohne Beschreibungsdateien zu lesen: Ist er gleich
/// dem im Zwischenspeicher, werden die Angaben nicht neu ermittelt (MDL-014/AK3).
pub fn fingerprint(location: &ModelLocation, hub: Option<&Path>) -> Result<String, EntryState> {
    let dir = location_dir(location, hub).ok_or(EntryState::Missing)?;
    let meta = std::fs::metadata(&dir).map_err(|_| EntryState::Missing)?;
    if meta.is_dir() {
        entries(&dir)
            .map(|l| hash_listing(&l))
            .map_err(|_| EntryState::Unreadable)
    } else {
        Ok(hash_listing(&[(
            String::new(),
            meta.len(),
            meta.modified().ok(),
            false,
        )]))
    }
}

/// Erkennt den Ort und liest seine Angaben (MDL-006, MDL-007). `with_size` ermittelt
/// zusätzlich den belegten Speicherplatz, was bei großen Ordnern dauert (MDL-007/AK5).
pub fn probe(
    location: &ModelLocation,
    hub: Option<&Path>,
    formats: &[ModelFormat],
    with_size: bool,
) -> Probe {
    let missing = |state| Probe {
        state,
        facts: ModelFacts::default(),
        bytes_read: 0,
    };
    let Some(dir) = location_dir(location, hub) else {
        return missing(EntryState::Missing);
    };
    let Ok(meta) = std::fs::metadata(&dir) else {
        return missing(EntryState::Missing);
    };
    let mut facts = ModelFacts::default();
    let mut bytes_read = 0;
    let listing_entries = if meta.is_dir() {
        match entries(&dir) {
            Ok(e) => e,
            Err(_) => return missing(EntryState::Unreadable),
        }
    } else {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        vec![(name, meta.len(), meta.modified().ok(), false)]
    };
    let fingerprint_list: Vec<DirEntryInfo> = if meta.is_dir() {
        listing_entries.clone()
    } else {
        vec![(String::new(), meta.len(), meta.modified().ok(), false)]
    };
    let mut listing = DirListing {
        files: listing_entries
            .iter()
            .filter(|e| !e.3)
            .map(|e| (e.0.clone(), e.1))
            .collect(),
        config_is_object: false,
    };
    if meta.is_dir()
        && let Some(size) = listing
            .files
            .iter()
            .find(|(n, _)| n == "config.json")
            .map(|(_, s)| *s)
    {
        let (config, read, problem) = read_config(&dir, size);
        bytes_read += read;
        facts.problems.extend(problem);
        if let Some(config) = config {
            listing.config_is_object = true;
            let c = facts_from_config(&config);
            facts.architecture = c.architecture;
            facts.max_context = c.max_context;
            facts.dtype = c.dtype;
            facts.quantization = c.quantization;
        }
    }
    facts.formats = if meta.is_dir() {
        detect_formats(&listing, &folder_formats(formats))
    } else {
        detect_formats(&listing, formats)
    };
    if meta.is_dir() {
        let weights = listing
            .files
            .iter()
            .filter(|(n, _)| {
                let n = n.to_ascii_lowercase();
                n.ends_with(".safetensors") || (n.ends_with(".bin") && n != "training_args.bin")
            })
            .count();
        facts.weight_files = u32::try_from(weights).ok();
    }
    facts.modified = listing_entries
        .iter()
        .filter_map(|e| e.2)
        .max()
        .map(rfc3339);
    facts.fingerprint = hash_listing(&fingerprint_list);
    if with_size {
        facts.size_bytes = Some(match location {
            ModelLocation::HubId { id } => hub.map_or(0, |h| {
                tree_size(&hub_repo(h, id).join("blobs"), 2, &mut BTreeSet::new())
            }),
            ModelLocation::Path { .. } if meta.is_dir() => tree_size(&dir, 8, &mut BTreeSet::new()),
            ModelLocation::Path { .. } => meta.len(),
        });
    }
    Probe {
        state: EntryState::Present,
        facts,
        bytes_read,
    }
}

/// Ergebnis des Einlesens eines Ordners.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScanResult {
    pub found: Vec<PathBuf>,
    /// übersprungene Orte mit Grund (MDL-004/AK6)
    pub skipped: Vec<String>,
    pub visited: u64,
    /// abgebrochen oder Grenze erreicht
    pub incomplete: bool,
}

/// Formate, die einen Ordner beschreiben; Formate mit Dateiendung gelten nur für Dateien.
fn folder_formats(formats: &[ModelFormat]) -> Vec<ModelFormat> {
    formats
        .iter()
        .filter(|f| !matches!(f.matcher, FormatMatcher::Extension(_)))
        .cloned()
        .collect()
}

fn matches_file_format(name: &str, formats: &[ModelFormat]) -> bool {
    let lower = name.to_ascii_lowercase();
    formats.iter().any(|f| match &f.matcher {
        FormatMatcher::Extension(ext) => lower.ends_with(&ext.to_ascii_lowercase()),
        _ => false,
    })
}

/// Verbreitete Modelldateien ohne Rücksicht auf die Engines (MDL-018/AK5).
pub fn known_files() -> &'static [KnownFile] {
    static FILES: std::sync::OnceLock<Vec<KnownFile>> = std::sync::OnceLock::new();
    FILES.get_or_init(|| {
        toml::from_str::<KnownFiles>(include_str!("../assets/modelldateien.toml"))
            .map(|k| k.files)
            .unwrap_or_default()
    })
}

/// Vorhandene Teile des geteilten Modells, zu dem die Datei gehört, sie selbst
/// eingeschlossen; leer, wenn sie allein steht (ENG-031/AK5).
pub fn existing_parts(file: &Path) -> Vec<String> {
    let (Some(dir), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str())) else {
        return Vec::new();
    };
    known_files()
        .iter()
        .flat_map(|k| k.part_names(name))
        .map(|n| dir.join(n))
        .filter(|p| p.is_file())
        .map(|p| p.display().to_string())
        .collect()
}

/// Durchsucht einen Modellordner in der Breite bis `max_depth` (MDL-004). Ein als Modell
/// erkannter Ordner wird nicht weiter durchsucht; Kreise und nicht lesbare Ordner werden
/// übersprungen und genannt; `cancel` bricht ab. `progress` erhält besuchte Ordner,
/// gefundene Modelle und den aktuellen Ordner.
pub fn scan_folder(
    root: &Path,
    max_depth: u8,
    formats: &[ModelFormat],
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, usize, &Path),
) -> ScanResult {
    let mut result = ScanResult::default();
    let dir_formats = folder_formats(formats);
    let mut seen = BTreeSet::new();
    let mut queue = std::collections::VecDeque::new();
    match std::fs::canonicalize(root) {
        Ok(c) => {
            seen.insert(c);
            queue.push_back((root.to_path_buf(), 0u8));
        }
        Err(e) => result.skipped.push(format!("{}: {e}", root.display())),
    }
    while let Some((dir, depth)) = queue.pop_front() {
        if cancel.load(Ordering::Relaxed) || result.visited >= MAX_VISITED {
            if result.visited >= MAX_VISITED {
                result.skipped.push(format!(
                    "{}: Grenze von {MAX_VISITED} Ordnern erreicht",
                    root.display()
                ));
            }
            result.incomplete = true;
            break;
        }
        result.visited += 1;
        progress(result.visited, result.found.len(), &dir);
        let list = match entries(&dir) {
            Ok(l) => l,
            Err(e) => {
                result
                    .skipped
                    .push(format!("{}: nicht lesbar ({e})", dir.display()));
                continue;
            }
        };
        let mut listing = DirListing {
            files: list
                .iter()
                .filter(|e| !e.3)
                .map(|e| (e.0.clone(), e.1))
                .collect(),
            config_is_object: false,
        };
        if let Some(size) = listing
            .files
            .iter()
            .find(|(n, _)| n == "config.json")
            .map(|(_, s)| *s)
        {
            listing.config_is_object = read_config(&dir, size).0.is_some();
        }
        if !detect_formats(&listing, &dir_formats).is_empty() {
            result.found.push(dir);
            continue;
        }
        for (name, _, _, is_dir) in &list {
            let path = dir.join(name);
            if !is_dir {
                if matches_file_format(name, formats)
                    && !known_files().iter().any(|k| k.is_companion(name))
                {
                    result.found.push(path);
                }
                continue;
            }
            if depth + 1 > max_depth {
                continue;
            }
            match std::fs::canonicalize(&path) {
                Ok(c) if seen.insert(c.clone()) => queue.push_back((path, depth + 1)),
                Ok(_) => result
                    .skipped
                    .push(format!("{}: Verknüpfung im Kreis", path.display())),
                Err(e) => result.skipped.push(format!("{}: {e}", path.display())),
            }
        }
    }
    result
}

/// Ein Unterordner in der Ordnerauswahl.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct BrowseDir {
    pub name: String,
    /// als Modell erkannt (Hugging-Face-Ordner)
    pub model: bool,
}

/// Ein Ordner mit seinen Einträgen, für die Auswahl eines Orts ohne Dateidialog des
/// Systems (MDL-003/AK1; im Entwicklungsmodus läuft die Oberfläche im Browser).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Browse {
    pub path: String,
    pub parent: Option<String>,
    pub dirs: Vec<BrowseDir>,
    /// Dateien mit Größe in Bytes
    pub files: Vec<(String, u64)>,
}

/// Listet einen Ordner (MDL-003/AK1).
pub fn browse(dir: &Path) -> std::io::Result<Browse> {
    let list = entries(dir)?;
    let dirs = list
        .iter()
        .filter(|e| e.3)
        .map(|e| {
            let sub = dir.join(&e.0);
            let model = entries(&sub).is_ok_and(|l| {
                let listing = DirListing {
                    files: l
                        .iter()
                        .filter(|x| !x.3)
                        .map(|x| (x.0.clone(), x.1))
                        .collect(),
                    config_is_object: true,
                };
                !detect_formats(&listing, &[]).is_empty()
            });
            BrowseDir {
                name: e.0.clone(),
                model,
            }
        })
        .collect();
    Ok(Browse {
        path: dir.display().to_string(),
        parent: dir.parent().map(|p| p.display().to_string()),
        dirs,
        files: list
            .iter()
            .filter(|e| !e.3)
            .map(|e| (e.0.clone(), e.1))
            .collect(),
    })
}

/// Prüfhilfe für MDL-015/AK1: je Datei und Ordner Größe, Änderungszeit und Inhalt.
pub fn tree_snapshot(root: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, String>) {
        let Ok(list) = std::fs::read_dir(dir) else {
            return;
        };
        for e in list.flatten() {
            let p = e.path();
            let rel = p
                .strip_prefix(base)
                .map(|r| r.display().to_string())
                .unwrap_or_default();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            if meta.is_dir() {
                out.insert(rel, format!("ordner {modified}"));
                walk(&p, base, out);
            } else {
                let content = std::fs::read(&p).map_or(0, |b| fnv(&b, FNV_START));
                out.insert(rel, format!("{} {modified} {content:016x}", meta.len()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}
