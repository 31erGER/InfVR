//! Modellkatalog im Hintergrunddienst (MDL-005, MDL-007, MDL-013, MDL-014, MDL-016).
//!
//! Der Katalog gehört dem Dienst (MDL-016/AK6). Er liest die Katalogdatei bei jedem Zugriff
//! neu (AK3), führt Funde der Quellen mit ihr zusammen und hält die abgeleiteten Angaben
//! im Zwischenspeicher `$cache/models/` (AK5). Eingelesen wird nur auf Anfrage einer
//! Oberfläche (MDL-014/AK4), in einem eigenen Faden, abbrechbar (AK2).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use infvr_adapters::catalog as fs;
use infvr_adapters::files::{now_rfc3339, write_atomic};
use infvr_adapters::models::scan_hf_cache;
use infvr_core::catalog::{
    CatalogEntry, CatalogFile, DEFAULT_DEPTH, EntryOrigin, EntryState, Found, ModelFacts,
    ModelFormat, ModelLocation, SourceKind, adapter_source_id, entry_id, merge_with,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::protocol::{Event, ScanStatus};
use crate::supervisor::Supervisor;

/// Älter als das wird beim Öffnen einer Ansicht neu eingelesen (Spec v1.2 §6)
pub const STALE_AFTER: Duration = Duration::from_secs(60);
/// Fortschritt höchstens so oft (RES-002)
const PROGRESS_EVERY: Duration = Duration::from_millis(200);

/// Ein Eintrag mit Ortsschlüssel, Zustand und Angaben.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    pub entry: CatalogEntry,
    pub state: EntryState,
    pub facts: Option<ModelFacts>,
}

/// Was das Einlesen von außen braucht: Orte, Formate, Quellen der Adapter.
#[derive(Debug, Clone, Default)]
pub struct ScanContext {
    pub hub: Option<PathBuf>,
    /// alle Formate aller Adapter
    pub formats: Vec<ModelFormat>,
    /// von Adaptern beigesteuerte Ordner: Kennung, Engine, Pfad
    pub adapter_sources: Vec<(Uuid, String, PathBuf)>,
    /// Kennungen von Einträgen mit Presets: bleiben, auch wenn ihre Quelle aus ist
    pub with_presets: BTreeSet<Uuid>,
}

#[derive(Default)]
struct State {
    items: Vec<Item>,
    scan: ScanStatus,
    file_error: Option<String>,
    last_scan: Option<Instant>,
    /// Funde je Quelle beim letzten Einlesen
    found_per_source: Vec<(Uuid, u32)>,
    /// während eines Durchlaufs ausdrücklich angefordert: danach noch einmal
    rerun: bool,
}

struct Inner {
    file: PathBuf,
    cache: PathBuf,
    supervisor: Supervisor,
    state: Mutex<State>,
    cancel: AtomicBool,
    /// zählt die Änderungen der Liste; abgeleitete Namen gelten je Stand (CMD-010/AK5)
    revision: AtomicU64,
}

/// Zwischengespeicherte Angaben je Ortsschlüssel.
#[derive(Serialize, Deserialize)]
struct CachedFacts {
    key: String,
    facts: ModelFacts,
}

#[derive(Clone)]
pub struct Catalog {
    inner: Arc<Inner>,
}

impl Catalog {
    pub fn new(config_dir: &Path, cache_dir: &Path, supervisor: Supervisor) -> Catalog {
        Catalog {
            inner: Arc::new(Inner {
                file: config_dir.join("models.toml"),
                cache: cache_dir.join("models"),
                supervisor,
                state: Mutex::new(State::default()),
                cancel: AtomicBool::new(false),
                revision: AtomicU64::new(0),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        match self.inner.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        }
    }

    /// Liest die Katalogdatei; fehlt sie, gilt der leere Katalog. Ist sie beschädigt, gilt
    /// der leere Katalog mit der Fehlerstelle, die Datei bleibt unberührt (MDL-016/AK4).
    pub fn load(&self) -> (CatalogFile, Option<String>) {
        match std::fs::read_to_string(&self.inner.file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (CatalogFile::default(), None),
            Err(e) => (
                CatalogFile::default(),
                Some(format!("Katalogdatei nicht lesbar: {e}")),
            ),
            Ok(text) => match CatalogFile::from_toml(&text) {
                Ok(f) => (f, None),
                Err(e) => (CatalogFile::default(), Some(e)),
            },
        }
    }

    /// Ändert die Katalogdatei; eine beschädigte Datei wird nicht überschrieben.
    pub fn modify<T>(
        &self,
        change: impl FnOnce(&mut CatalogFile) -> Result<T, String>,
    ) -> Result<T, String> {
        let (mut file, error) = self.load();
        if let Some(e) = error {
            return Err(format!(
                "{e} – die Datei wird nicht überschrieben; bitte zuerst reparieren"
            ));
        }
        let out = change(&mut file)?;
        let text = file.to_toml()?;
        let unchanged = std::fs::read_to_string(&self.inner.file).is_ok_and(|t| t == text);
        if !unchanged {
            write_atomic(&self.inner.file, text.as_bytes()).map_err(|e| e.to_string())?;
        }
        Ok(out)
    }

    pub fn items(&self) -> Vec<Item> {
        self.lock().items.clone()
    }

    /// Stand der Liste; ändert sich mit jeder Meldung
    pub fn revision(&self) -> u64 {
        self.inner.revision.load(Ordering::Relaxed)
    }

    /// Meldet eine Änderung: an die Oberfläche und an alles, was aus der Liste abgeleitet ist.
    pub fn changed(&self) {
        self.inner.revision.fetch_add(1, Ordering::Relaxed);
        self.inner.supervisor.emit(Event::CatalogChanged);
    }

    /// Wurde schon eingelesen?
    pub fn scanned(&self) -> bool {
        self.lock().last_scan.is_some()
    }

    pub fn scan_status(&self) -> ScanStatus {
        self.lock().scan.clone()
    }

    pub fn file_error(&self) -> Option<String> {
        self.lock().file_error.clone()
    }

    pub fn found_per_source(&self) -> Vec<(Uuid, u32)> {
        self.lock().found_per_source.clone()
    }

    /// Eintrag zu einer Kennung.
    pub fn item(&self, id: Uuid) -> Option<Item> {
        self.lock().items.iter().find(|i| i.entry.id == id).cloned()
    }

    /// Eintrag zu einem Ortsschlüssel.
    pub fn item_by_key(&self, key: &str) -> Option<Item> {
        self.lock().items.iter().find(|i| i.key == key).cloned()
    }

    fn cache_path(&self, key: &str) -> PathBuf {
        self.inner.cache.join(format!("{}.json", entry_id(key)))
    }

    fn cached(&self, key: &str) -> Option<ModelFacts> {
        let text = std::fs::read_to_string(self.cache_path(key)).ok()?;
        let c: CachedFacts = serde_json::from_str(&text).ok()?;
        (c.key == key).then_some(c.facts)
    }

    fn store(&self, key: &str, facts: &ModelFacts) {
        let c = CachedFacts {
            key: key.to_string(),
            facts: facts.clone(),
        };
        if let Ok(text) = serde_json::to_string(&c) {
            let _ = std::fs::create_dir_all(&self.inner.cache);
            let _ = write_atomic(&self.cache_path(key), text.as_bytes());
        }
    }

    /// Ist der letzte Stand älter als [`STALE_AFTER`] oder fehlt er?
    pub fn stale(&self) -> bool {
        self.lock()
            .last_scan
            .is_none_or(|t| t.elapsed() > STALE_AFTER)
    }

    /// Startet das Einlesen in einem eigenen Faden, falls keines läuft; `false`, wenn
    /// schon eines läuft. Mit `rerun` folgt dann ein weiterer Durchlauf, damit Änderungen
    /// nach dem Beginn des laufenden nicht verloren gehen.
    pub fn start_scan(&self, ctx: ScanContext, rerun: bool) -> bool {
        {
            let mut s = self.lock();
            if s.scan.running {
                s.rerun |= rerun;
                return false;
            }
            s.scan = ScanStatus {
                running: true,
                ..ScanStatus::default()
            };
        }
        self.inner.cancel.store(false, Ordering::Relaxed);
        let me = self.clone();
        let started = std::thread::Builder::new()
            .name("katalog".into())
            .spawn(move || me.scan(&ctx));
        if started.is_err() {
            self.lock().scan.running = false;
            return false;
        }
        true
    }

    pub fn cancel_scan(&self) -> bool {
        let running = {
            let mut s = self.lock();
            s.rerun = false;
            s.scan.running
        };
        if running {
            self.inner.cancel.store(true, Ordering::Relaxed);
        }
        running
    }

    /// Liest synchron ein (für Tests und den Faden aus [`Catalog::start_scan`]).
    pub fn scan(&self, ctx: &ScanContext) {
        // Nur für Tests: Verzögerung je Ordner und vor dem Nachtragen der Größen, damit
        // Fortschritt, Abbruch und Größen im Hintergrund beobachtbar sind.
        let delay = std::env::var("INFVR_CATALOG_DELAY_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .map(Duration::from_millis);
        let (file, file_error) = self.load();
        let hub = ctx.hub.as_deref();
        let mut found: Vec<Found> = Vec::new();
        let mut skipped = Vec::new();
        let mut visited_total = 0u64;
        // Erster Fortschritt sofort, danach höchstens alle PROGRESS_EVERY
        let mut last_progress = Instant::now()
            .checked_sub(PROGRESS_EVERY)
            .unwrap_or_else(Instant::now);
        let mut per_source: Vec<(Uuid, u32)> = Vec::new();
        let cancelled = || self.inner.cancel.load(Ordering::Relaxed);

        // Ordner der Quellen: hinterlegte und von Adaptern beigesteuerte (MDL-004, MDL-005)
        let mut folders: Vec<(Uuid, PathBuf, u8)> = file
            .sources
            .iter()
            .filter(|s| s.enabled && s.kind == SourceKind::Folder)
            .filter_map(|s| {
                Some((
                    s.id,
                    PathBuf::from(s.path.as_ref()?),
                    s.max_depth.unwrap_or(DEFAULT_DEPTH),
                ))
            })
            .collect();
        for (id, _, path) in &ctx.adapter_sources {
            if file.source_enabled(*id) {
                folders.push((*id, path.clone(), DEFAULT_DEPTH));
            }
        }
        for (source, root, depth) in &folders {
            let before = found.len();
            let mut progress = |visited: u64, n: usize, current: &Path| {
                if let Some(d) = delay {
                    std::thread::sleep(d);
                }
                if last_progress.elapsed() >= PROGRESS_EVERY {
                    last_progress = Instant::now();
                    let scan = {
                        let mut s = self.lock();
                        s.scan.visited = visited_total + visited;
                        s.scan.found = (before + n) as u64;
                        s.scan.current = Some(current.display().to_string());
                        s.scan.clone()
                    };
                    self.inner.supervisor.emit(Event::CatalogProgress { scan });
                }
            };
            let r = fs::scan_folder(
                root,
                *depth,
                &ctx.formats,
                &self.inner.cancel,
                &mut progress,
            );
            visited_total += r.visited;
            skipped.extend(r.skipped);
            for p in r.found {
                let location = ModelLocation::Path {
                    path: p.display().to_string(),
                };
                found.push(Found {
                    key: fs::location_key(&location, hub),
                    location,
                    source: *source,
                });
            }
            per_source.push((
                *source,
                u32::try_from(found.len() - before).unwrap_or(u32::MAX),
            ));
            if cancelled() {
                break;
            }
        }
        // Hugging-Face-Cache (MDL-005/AK1)
        if let Some(hf) = file.sources.iter().find(|s| s.kind == SourceKind::HfCache)
            && hf.enabled
            && let Some(hub) = hub
        {
            let models = scan_hf_cache(hub);
            per_source.push((hf.id, u32::try_from(models.len()).unwrap_or(u32::MAX)));
            for m in models {
                found.push(Found {
                    location: ModelLocation::HubId { id: m.id.clone() },
                    key: format!("hub:{}", m.id),
                    source: hf.id,
                });
            }
        }

        // Zusammenführen; Einträge abgeschalteter Quellen fehlen, außer mit Presets
        let merged = merge_with(&file, &found, &|e| fs::location_key(&e.location, hub));
        let mut items: Vec<Item> = Vec::new();
        let mut need_size = Vec::new();
        for (key, entry) in merged {
            if let EntryOrigin::Source { id } = entry.origin
                && !file.source_enabled(id)
                && !ctx.with_presets.contains(&entry.id)
            {
                continue;
            }
            let cached = self.cached(&key);
            let (state, facts) = match fs::fingerprint(&entry.location, hub) {
                Err(state) => (state, cached),
                Ok(fp) => match cached {
                    // MDL-014/AK3: unverändert, nicht neu ermitteln
                    Some(c) if c.fingerprint == fp && c.size_bytes.is_some() => {
                        (EntryState::Present, Some(c))
                    }
                    _ => {
                        let p = fs::probe(&entry.location, hub, &ctx.formats, false);
                        self.store(&key, &p.facts);
                        need_size.push(key.clone());
                        (p.state, Some(p.facts))
                    }
                },
            };
            items.push(Item {
                key,
                entry,
                state,
                facts,
            });
        }
        let was_cancelled = cancelled();
        {
            let mut s = self.lock();
            s.items = items;
            s.file_error = file_error;
            s.found_per_source = per_source;
            s.scan.visited = visited_total;
            s.scan.found = found.len() as u64;
            s.scan.skipped = skipped;
            s.scan.current = None;
        }
        self.changed();

        // MDL-007/AK5: Größen im Hintergrund nachtragen; die Liste ist schon sichtbar.
        if let Some(d) = delay {
            std::thread::sleep(d * 10);
        }
        for key in need_size {
            if cancelled() {
                break;
            }
            let Some(item) = self.item_by_key(&key) else {
                continue;
            };
            let p = fs::probe(&item.entry.location, hub, &ctx.formats, true);
            self.store(&key, &p.facts);
            let mut s = self.lock();
            if let Some(i) = s.items.iter_mut().find(|i| i.key == key) {
                i.facts = Some(p.facts);
            }
        }
        // Während des Durchlaufs angefordert: noch einmal mit dem neuen Stand der Datei
        let rerun = {
            let mut s = self.lock();
            std::mem::take(&mut s.rerun) && !cancelled()
        };
        if rerun {
            self.inner.cancel.store(false, Ordering::Relaxed);
            return self.scan(ctx);
        }
        let scan = {
            let mut s = self.lock();
            s.scan.running = false;
            s.scan.cancelled = was_cancelled || cancelled();
            s.scan.finished_at = Some(now_rfc3339());
            s.last_scan = Some(Instant::now());
            s.scan.clone()
        };
        self.inner.supervisor.emit(Event::CatalogProgress { scan });
        self.changed();
    }

    /// Nimmt einen Eintrag nach einer Änderung sofort in die Liste auf bzw. ersetzt ihn,
    /// ohne den ganzen Katalog neu einzulesen.
    pub fn refresh_item(&self, entry: CatalogEntry, ctx: &ScanContext) -> Item {
        let hub = ctx.hub.as_deref();
        let key = fs::location_key(&entry.location, hub);
        let p = fs::probe(&entry.location, hub, &ctx.formats, true);
        if p.state == EntryState::Present {
            self.store(&key, &p.facts);
        }
        let item = Item {
            key,
            entry,
            state: p.state,
            facts: (p.state == EntryState::Present).then_some(p.facts),
        };
        {
            let mut s = self.lock();
            s.items
                .retain(|i| i.entry.id != item.entry.id && i.key != item.key);
            s.items.push(item.clone());
            s.items.sort_by(|a, b| a.key.cmp(&b.key));
        }
        self.changed();
        item
    }

    /// Entfernt Einträge aus der Liste (nach dem Ausblenden oder Entfernen).
    pub fn drop_items(&self, keep: impl Fn(&Item) -> bool) {
        self.lock().items.retain(|i| keep(i));
        self.changed();
    }

    /// Markiert den Stand als veraltet, damit das nächste Öffnen neu einliest.
    pub fn invalidate(&self) {
        self.lock().last_scan = None;
    }
}

/// Kennung einer von einem Adapter beigesteuerten Quelle (für den Kontext des Einlesens).
pub fn adapter_source(engine: &str, path: &Path) -> (Uuid, String, PathBuf) {
    (
        adapter_source_id(engine, &path.display().to_string()),
        engine.to_string(),
        path.to_path_buf(),
    )
}
