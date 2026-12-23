//! Anwendungslogik hinter beiden Kanälen (DEV-002/AK1): Unix-Socket der ausgelieferten App
//! und HTTP/WebSocket des Entwicklungsservers rufen dieselbe [`App::dispatch`] auf.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use infvr_adapters::engines::{self, EngineAdapter};
use infvr_adapters::files::{DataDirs, now_rfc3339, write_atomic};
use infvr_adapters::overlay_file::group_with_file;
use infvr_adapters::prereq_check::{check_recipe, check_recipe_for, distros};
use infvr_adapters::preset_store::PresetStore;
use infvr_adapters::registry::InstallationStore;
use infvr_adapters::schema_cache::SchemaCache;
use infvr_adapters::secrets::{KeyringStore, SecretStore};
use infvr_adapters::syscheck::{SystemEnv, device_facts, dir_fact, model_mounts, port_fact};
use infvr_adapters::telemetry::{SystemSource, TelemetrySource};
use infvr_core::app_settings::{AppSettings, Setting, UpdateSearch};
use infvr_core::catalog::{
    CatalogEntry, EntryOrigin, EntryState, ModelLocation, SourceKind, usable_with,
};
use infvr_core::cmdline::{CliLayout, parse_cli};
use infvr_core::config_file::parse_config_yaml;
use infvr_core::engine::{
    Delivery, EngineInstallation, InstallOrigin, LaunchPlan, PreviousVersion, plan_launch,
};
use infvr_core::export::{ExportKind, export_engine_config, export_shell, export_systemd};
use infvr_core::migration::{Resolution, check_settings, resolve};
use infvr_core::overlay::group;
use infvr_core::prereq::Recipe;
use infvr_core::preset::ServerPreset;
use infvr_core::process_info::{
    LoadedFile, LoadedFileKind, ProcessMemory, ServerInspection, explain_memory,
};
use infvr_core::recipe::{
    InstallPlan, PlanValues, Purpose, Variant, is_newer, plan as plan_recipe, plan_preview,
};
use infvr_core::schema::ParamSchema;
use infvr_core::secrets::{
    mask_placeholder, referenced_secrets, resolve_secrets, restore_secret_refs,
    route_secrets_via_env, valid_secret_name,
};
use infvr_core::settings::{LaunchSettings, ParamPath};
use infvr_core::state::ServerState;
use infvr_core::syscheck::{
    EngineFact, PrereqCheck, PrereqFact, SecretStoreFact, SystemFacts, SystemReport, report,
};
use infvr_core::telemetry::{Telemetry, Throttle};
use infvr_core::vram::{GpuBudget, ModelArch, estimate};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::catalog::{Catalog, ScanContext, adapter_source};
use crate::installer::{StepsOutcome, run_steps};
use crate::paths::Paths;
use crate::protocol::{
    AutoSearch, CatalogItem, CatalogList, CatalogProbe, CatalogSourceView, ConfigFileSpec,
    EngineFit, ErrorKind, HiddenEntry, InputView, InstallPreview, JobKind, JobState, JobView,
    LaunchRequest, Precheck, PresetGroup, PresetList, Preview, ReassignCheck, RecipeDoc,
    RegisterResponse, RemoteError, RemoveCheck, RunMode, SchemaResponse, SecretInfo, SecretList,
    SessionLogSpec, SettingsResponse, StartResponse, SystemFix, SystemInfo, UpdateInfo,
    UpdateSource, VramResponse,
};
use crate::supervisor::Supervisor;
use crate::updates::{self, UpdateState};
use tokio::sync::watch;

mod analytics;
mod container;
mod context;
mod downloads;
mod folders;
mod gateway;
mod guardrails;
mod kv_cache;
mod release;
mod standards;
mod throughput;
pub use gateway::{
    SERVER_UNIT, autostart_unit, autostart_unit_path, server_unit, server_unit_path,
};

#[derive(Clone)]
pub struct App {
    inner: Arc<AppInner>,
}

struct AppInner {
    dirs: DataDirs,
    paths: Paths,
    supervisor: Supervisor,
    settings: Mutex<AppSettings>,
    last_preset: Mutex<Option<ServerPreset>>,
    /// Zuletzt gemeldete effektive Kontextlänge je Preset (GW-002/AK4): bleibt
    /// für das zuletzt gestartete Preset und das Ziel des festen Namens stehen,
    /// solange kein Server bereit ist, damit neue Sitzungen die echte Grenze sehen.
    effective_contexts: Mutex<std::collections::BTreeMap<Uuid, context::LiveContext>>,
    /// Ablage geheimer Werte (MDL-002); Werte stehen nie in Dateien des Produkts.
    secrets: Box<dyn SecretStore>,
    /// GPU-Telemetrie, nur auf Anfrage der Oberfläche (RES-003/AK7)
    telemetry: Mutex<TelemetryState>,
    started: std::time::Instant,
    /// Abbruch des laufenden Bezugs (ENG-014/AK3)
    job_cancel: Mutex<Option<watch::Sender<bool>>>,
    /// Modellkatalog (MDL-016/AK6: gehört dem Dienst)
    catalog: Catalog,
    /// Installationen, deren Schema schon im Hintergrund erfragt wurde (CMD-010/AK5)
    schema_asked: Mutex<std::collections::BTreeSet<Uuid>>,
    /// letzte Verwendung je Katalogeintrag (Spec v1.2 §8: nicht in der Katalogdatei)
    last_used: Mutex<std::collections::BTreeMap<Uuid, String>>,
    /// Betriebsart des Programms, das die Anwendungslogik beherbergt
    mode: Mutex<RunMode>,
    /// Aufforderung, den Dienst zu beenden (Ablösung, DIST-017)
    retire: watch::Sender<bool>,
    /// der Rechner, wie ihn die Systemprüfung betrachtet (START-005)
    system: Mutex<SystemEnv>,
    /// Modell-Endpunkt (GW-001)
    gateway: gateway::Gateway,
    /// GPU-Speicher je GPU unmittelbar vor dem letzten Start; `None` vor dem ersten
    /// (PROC-014/AK2, AK4)
    gpu_baseline: Mutex<Option<Vec<infvr_core::gpu_release::GpuMem>>>,
    /// Regelsatz des zuletzt gestarteten Presets (GW-018)
    active_guard: Mutex<Option<guardrails::ActiveGuard>>,
    /// Download-Aufträge (DL-003/AK4: gehören dem Dienst)
    downloads: Mutex<downloads::DownloadQueue>,
    /// Messpunkte des Durchsatzes (UI-008/AK4)
    throughput: Mutex<throughput::ThroughputState>,
    /// Lokale Nutzungs- und Leistungsstatistik (STAT-001 bis STAT-003)
    analytics: Mutex<analytics::AnalyticsStore>,
}

/// Quelle und letzter Stand der Telemetrie.
struct TelemetryState {
    source: Box<dyn TelemetrySource>,
    throttle: Throttle,
    samples: u64,
    last: Option<Telemetry>,
}

/// Höchstens eine Abfrage der Quellen je Sekunde (RES-003/AK3).
const TELEMETRY_INTERVAL_MS: u64 = 1000;

/// Wie Verweise auf geheime Werte aufgelöst werden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reveal {
    /// Platzhalter, für Vorschau und Anzeige (FLAG-011/AK1)
    Mask,
    /// echte Werte, für den Start und auf ausdrücklichen Wunsch (FLAG-011/AK2)
    Real,
}

/// Name des Zugangstokens; ist er hinterlegt, erhält jeder Start `HF_TOKEN` (MDL-002/AK2).
pub const HF_TOKEN_SECRET: &str = "hf_token";

fn err(kind: ErrorKind, message: impl Into<String>) -> RemoteError {
    RemoteError::new(kind, message)
}

fn bad(e: impl std::fmt::Display) -> RemoteError {
    err(ErrorKind::BadRequest, e.to_string())
}

fn io(e: impl std::fmt::Display) -> RemoteError {
    err(ErrorKind::Io, e.to_string())
}

fn to_value<T: serde::Serialize>(v: T) -> Result<Value, RemoteError> {
    serde_json::to_value(v).map_err(io)
}

fn params<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, RemoteError> {
    serde_json::from_value(value).map_err(|e| bad(format!("Parameter: {e}")))
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, RemoteError> + Send + 'static,
) -> Result<T, RemoteError> {
    tokio::task::spawn_blocking(f).await.map_err(io)?
}

/// Was ein Auftrag braucht, um seinen Plan festzulegen und auszuführen.
struct JobWork {
    recipe: Recipe,
    variant: String,
    update: bool,
    values: PlanValues,
    dir: PathBuf,
    upgrade_of: Option<Uuid>,
}

#[derive(Deserialize)]
struct InstallParams {
    kind: String,
    variant: String,
    /// bestimmte Version; ohne Angabe die neueste (ENG-022)
    #[serde(default)]
    version: Option<String>,
    /// Eingaben des Rezepts (ENG-016/AK1)
    #[serde(default)]
    inputs: std::collections::BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct IdParam {
    id: Uuid,
}

#[derive(Deserialize)]
struct PathParam {
    path: String,
}

#[derive(Deserialize)]
struct RegisterParams {
    program: String,
    name: String,
    #[serde(default)]
    kind: Option<String>,
}

#[derive(Deserialize)]
struct SchemaParams {
    id: Uuid,
    #[serde(default)]
    refresh: bool,
}

#[derive(Deserialize)]
struct PresetParam {
    preset: ServerPreset,
}

#[derive(Deserialize)]
struct ParseParams {
    engine_id: Uuid,
    line: String,
}

/// Knopf „Installieren“ der Systemprüfung: Engine und Voraussetzung, nie der Befehl
/// (START-008/AK4).
#[derive(Deserialize)]
struct FixParams {
    engine: String,
    prereq: String,
}

#[derive(Deserialize)]
struct SettingParams {
    key: String,
    #[serde(default)]
    value: Value,
}

#[derive(Deserialize)]
struct KindParam {
    kind: String,
}

impl App {
    pub fn new(dirs: DataDirs, paths: Paths, supervisor: Supervisor) -> App {
        Self::with_secrets(dirs, paths, supervisor, Box::new(KeyringStore))
    }

    pub fn with_secrets(
        dirs: DataDirs,
        paths: Paths,
        supervisor: Supervisor,
        secrets: Box<dyn SecretStore>,
    ) -> App {
        let settings = std::fs::read_to_string(dirs.config.join("settings.toml"))
            .ok()
            .and_then(|t| AppSettings::from_toml(&t).ok())
            .unwrap_or_default();
        // RES-006/AK6: gilt auch für den Dienst ohne Oberfläche.
        supervisor.set_ring_capacity(usize::try_from(settings.ring_lines).unwrap_or(usize::MAX));
        let (dirs_config, dirs_cache) = (dirs.config.clone(), dirs.cache.clone());
        let analytics_store = analytics::AnalyticsStore::load(
            &dirs.data.join("analytics.jsonl"),
            settings.analytics_retention_days,
        );
        let supervisor_for_catalog = supervisor.clone();
        let app = App {
            inner: Arc::new(AppInner {
                dirs,
                paths,
                supervisor,
                settings: Mutex::new(settings),
                last_preset: Mutex::new(None),
                effective_contexts: Mutex::new(std::collections::BTreeMap::new()),
                secrets,
                telemetry: Mutex::new(TelemetryState {
                    source: Box::new(SystemSource::detect()),
                    throttle: Throttle::new(TELEMETRY_INTERVAL_MS),
                    samples: 0,
                    last: None,
                }),
                started: std::time::Instant::now(),
                job_cancel: Mutex::new(None),
                catalog: Catalog::new(&dirs_config, &dirs_cache, supervisor_for_catalog),
                last_used: Mutex::new(std::collections::BTreeMap::new()),
                schema_asked: Mutex::new(std::collections::BTreeSet::new()),
                mode: Mutex::new(RunMode::Desktop),
                retire: watch::channel(false).0,
                system: Mutex::new(SystemEnv::detect()),
                gateway: gateway::Gateway::new(),
                gpu_baseline: Mutex::new(None),
                active_guard: Mutex::new(None),
                downloads: Mutex::new(downloads::DownloadQueue::default()),
                throughput: Mutex::new(throughput::ThroughputState::default()),
                analytics: Mutex::new(analytics_store),
            }),
        };
        app.analytics_start_observer();
        // PROC-014: vor jedem Start auf freien GPU-Speicher warten
        let weak = Arc::downgrade(&app.inner);
        app.inner.supervisor.set_before_spawn(Arc::new(move || {
            let weak = weak.clone();
            Box::pin(async move {
                match weak.upgrade() {
                    Some(inner) => App { inner }.gpu_release().await,
                    None => Ok(()),
                }
            })
        }));
        app
    }

    /// Legt die Betriebsart fest (Server-Modus, Entwicklungsmodus); Vorgabe ist das
    /// Desktop-Paket.
    pub fn set_mode(&self, mode: RunMode) {
        if let Ok(mut m) = self.inner.mode.lock() {
            *m = mode;
        }
    }

    pub fn mode(&self) -> RunMode {
        self.inner.mode.lock().map_or(RunMode::Desktop, |m| *m)
    }

    /// Fordert das beherbergende Programm auf, sich zu beenden (DIST-017).
    pub fn retire(&self) {
        self.inner.retire.send_replace(true);
    }

    /// Kehrt zurück, sobald [`App::retire`] aufgerufen wurde.
    pub async fn retired(&self) {
        let mut rx = self.inner.retire.subscribe();
        while !*rx.borrow_and_update() {
            if rx.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }

    /// Ersetzt die Sicht der Systemprüfung auf den Rechner (nachgebildete Umgebung,
    /// START-005/AK5).
    pub fn set_system_env(&self, env: SystemEnv) {
        if let Ok(mut s) = self.inner.system.lock() {
            *s = env;
        }
    }

    fn system_env(&self) -> SystemEnv {
        self.inner
            .system
            .lock()
            .map_or_else(|_| SystemEnv::detect(), |s| s.clone())
    }

    /// Erhebt, was die Systemprüfung bewertet (START-005). Enthält keine geheimen Werte.
    fn system_facts(&self) -> SystemFacts {
        let env = self.system_env();
        let telemetry = self.telemetry();
        let installations = self.installations().list().unwrap_or_default();
        let adapters = engines::all();
        let cache = self.cache();
        let engines = installations
            .iter()
            .map(|inst| EngineFact {
                name: inst.name.clone(),
                kind: adapters
                    .iter()
                    .map(|a| a.profile())
                    .find(|p| p.kind == inst.kind)
                    .map_or_else(|| inst.kind.clone(), |p| p.title),
                version: inst.detected_version.clone(),
                program: inst.program.clone(),
                program_found: Path::new(&inst.program).is_file(),
                is_container: !inst.runtime.is_local(),
                schema_params: cache.cached_param_count(inst),
            })
            .collect();

        // Voraussetzungen und Vorgabe-Ports der Engines, die registriert oder beziehbar sind.
        let distros = distros();
        let mut prerequisites = Vec::new();
        let mut default_ports: std::collections::BTreeMap<u16, Vec<String>> = Default::default();
        for adapter in &adapters {
            let profile = adapter.profile();
            let recipe = self.recipe(adapter.as_ref());
            let matching_insts: Vec<&EngineInstallation> = installations
                .iter()
                .filter(|i| i.kind == profile.kind)
                .collect();
            let registered = !matching_insts.is_empty();
            if !registered && recipe.is_none() {
                continue;
            }
            let mut installed_variants = Vec::new();
            for inst in &matching_insts {
                match &inst.origin {
                    InstallOrigin::Managed { variant, .. } if !variant.is_empty() => {
                        if !installed_variants.contains(variant) {
                            installed_variants.push(variant.clone());
                        }
                    }
                    _ => {
                        if let Some(c) = &inst.container
                            && !c.options.is_empty()
                            && !installed_variants.contains(&c.options)
                        {
                            installed_variants.push(c.options.clone());
                        }
                    }
                }
            }
            default_ports
                .entry(profile.default_port)
                .or_default()
                .push(profile.title.clone());
            if let Some(recipe) = recipe.filter(|r| !r.prerequisites.is_empty()) {
                prerequisites.push(PrereqFact {
                    engine: profile.title,
                    kind: profile.kind.to_string(),
                    installed: registered,
                    installed_variants,
                    results: recipe
                        .prerequisites
                        .iter()
                        .map(|p| PrereqCheck {
                            result: infvr_core::prereq::evaluate_on(
                                p,
                                &infvr_adapters::prereq_check::SystemProbe,
                                &distros,
                            ),
                            needed_for: p.needed_for.clone(),
                            variant_ids: p.variants.clone(),
                            // START-008/AK1: Bezeichnungen der Varianten, für die sie gilt
                            variants: p
                                .variants
                                .iter()
                                .map(|id| {
                                    recipe
                                        .variants
                                        .iter()
                                        .find(|v| &v.id == id)
                                        .map_or_else(|| id.clone(), |v| v.title.clone())
                                })
                                .collect(),
                        })
                        .collect(),
                });
            }
        }
        let snapshot = self.inner.supervisor.snapshot();
        let own_port = snapshot
            .state
            .has_process()
            .then_some(snapshot.run)
            .flatten()
            .and_then(|run| {
                let (_, port) = run.endpoint_url.rsplit_once(':')?;
                port.trim_end_matches('/').parse::<u16>().ok()
            });
        let mut ports: Vec<_> = default_ports
            .iter()
            .map(|(port, titles)| {
                port_fact(
                    &format!("Vorgabe von {}", titles.join(", ")),
                    *port,
                    own_port == Some(*port),
                )
            })
            .collect();
        if let Some(port) = own_port.filter(|p| !default_ports.contains_key(p)) {
            ports.push(port_fact("laufender Server", port, true));
        }

        let (dirs, paths) = (&self.inner.dirs, &self.inner.paths);
        // START-007: Laufzeiten der registrierten Installationen und der Vorgabe
        let programs: Vec<String> = installations
            .iter()
            .filter_map(|i| i.container.as_ref().map(|c| c.program.clone()))
            .collect();
        let host = infvr_adapters::syscheck::host_facts(
            &env,
            &programs,
            &[
                ("Modellordner".into(), self.download_dir()),
                ("Datenverzeichnis".into(), dirs.data.clone()),
            ],
        );
        let probe = self.inner.secrets.get("infvr_pruefung");
        let fix_unavailable = infvr_adapters::terminal::find(&env).err();
        SystemFacts {
            fix_unavailable,
            mode: match self.mode() {
                RunMode::Desktop => "Desktop-Paket",
                RunMode::Server => "Server-Modus",
                RunMode::Dev => "Entwicklungsmodus",
            }
            .into(),
            version: crate::protocol::VERSION.into(),
            container: env.container,
            gpus: telemetry.gpus,
            gpu_notes: telemetry.notes,
            devices: if env.container {
                device_facts(&env.dev_root)
            } else {
                Vec::new()
            },
            engines,
            prerequisites,
            dirs: vec![
                dir_fact("Konfiguration", "INFVR_CONFIG_DIR", &dirs.config),
                dir_fact("Engines", "INFVR_DATA_DIR", &dirs.data),
                dir_fact("Zwischenspeicher", "INFVR_CACHE_DIR", &dirs.cache),
                dir_fact("Protokolle", "INFVR_STATE_DIR", &paths.state_dir),
                dir_fact("Laufzeit", "INFVR_RUNTIME_DIR", &paths.runtime_dir),
            ],
            ports,
            secrets: SecretStoreFact {
                description: self.inner.secrets.describe().into(),
                available: probe.is_ok(),
                persistent: self.inner.secrets.persistent(),
                error: probe.err().map(|e| e.to_string()),
            },
            host,
        }
    }

    /// Bericht der Systemprüfung; Oberfläche und Befehl erhalten denselben (START-005/AK4).
    fn system_check(&self) -> SystemReport {
        report(&self.system_facts())
    }

    /// Tatsachen des Rechners für Assistent und Installationsprüfung (START-003, ENG-014/AK2).
    pub(super) fn host_for_setup(&self) -> infvr_core::setup::HostForSetup {
        let env = self.system_env();
        let program = self.container_program();
        let runtime = infvr_adapters::syscheck::runtime_fact(&program);
        infvr_core::setup::HostForSetup {
            gpus: self.telemetry().gpus,
            container: env.container,
            runtime,
            fix_unavailable: infvr_adapters::terminal::find(&env).err(),
        }
    }

    /// Wege zu einer Engine für den Assistenten (START-003/AK6, AK7).
    fn setup_engines(&self) -> infvr_core::setup::EngineOptions {
        use infvr_core::setup::{RecipeForSetup, engine_options};
        let distros = distros();
        let recipes: Vec<RecipeForSetup> = engines::all()
            .iter()
            .filter_map(|a| {
                let recipe = self.recipe(a.as_ref())?;
                let results = recipe
                    .prerequisites
                    .iter()
                    .map(|p| {
                        infvr_core::prereq::evaluate_on(
                            p,
                            &infvr_adapters::prereq_check::SystemProbe,
                            &distros,
                        )
                    })
                    .collect();
                Some(RecipeForSetup {
                    kind: a.profile().kind,
                    recipe,
                    results,
                })
            })
            .collect();
        let host = self.host_for_setup();
        engine_options(&host, &recipes)
    }

    /// Öffnet ein Terminal mit dem Installationsbefehl einer fehlenden Voraussetzung
    /// (START-008/AK3). Der Befehl kommt frisch aus dem Rezept oder der Rechnerprüfung, nie
    /// aus der Anfrage (AK4, AK9).
    fn system_fix(&self, engine: &str, prereq: &str) -> Result<SystemFix, RemoteError> {
        if engine == infvr_core::syscheck::HOST_FIX {
            let fix = report(&self.system_facts())
                .items
                .into_iter()
                .filter_map(|i| i.fix)
                .find(|f| f.engine == engine && f.prereq == prereq)
                .ok_or_else(|| {
                    bad(format!(
                        "die Systemprüfung bietet „{prereq}“ gerade nicht an; bitte erneut prüfen"
                    ))
                })?;
            return self.open_terminal(fix.command);
        }
        let adapter = engines::all()
            .into_iter()
            .find(|a| a.profile().kind == engine)
            .ok_or_else(|| bad(format!("unbekannte Engine {engine:?}")))?;
        let recipe = self
            .recipe(adapter.as_ref())
            .ok_or_else(|| bad(format!("kein Rezept für {engine}")))?;
        let p = recipe
            .prerequisites
            .iter()
            .find(|p| p.id == prereq)
            .ok_or_else(|| bad(format!("unbekannte Voraussetzung {prereq:?}")))?;
        let result = infvr_core::prereq::evaluate_on(
            p,
            &infvr_adapters::prereq_check::SystemProbe,
            &distros(),
        );
        if !result.status.blocks() {
            return Err(bad(format!("{} ist bereits erfüllt", p.title)));
        }
        let command = result.command.ok_or_else(|| {
            bad(format!(
                "für {} ist für diese Distribution kein Installationsbefehl hinterlegt",
                p.title
            ))
        })?;
        self.open_terminal(command)
    }

    /// Terminal mit einem Befehl der Systemprüfung (START-008/AK3).
    fn open_terminal(&self, command: String) -> Result<SystemFix, RemoteError> {
        let terminal = infvr_adapters::terminal::find(&self.system_env()).map_err(bad)?;
        infvr_adapters::terminal::open(&terminal, &command).map_err(|e| {
            bad(format!(
                "Terminal {} ließ sich nicht öffnen: {e}",
                terminal.name
            ))
        })?;
        Ok(SystemFix {
            terminal: terminal.name,
            command,
        })
    }

    fn system_info(&self) -> SystemInfo {
        let env = self.system_env();
        SystemInfo {
            mode: self.mode(),
            version: crate::protocol::VERSION.into(),
            build: crate::protocol::BUILD.map(str::to_string),
            container: env.container,
            model_root: env.model_root.display().to_string(),
            model_mounts: if env.container {
                model_mounts(&env)
            } else {
                Vec::new()
            },
            secret_store: self.inner.secrets.describe().into(),
            secrets_persistent: self.inner.secrets.persistent(),
        }
    }

    /// Ersetzt die Quelle der Telemetrie (z. B. simuliert, RES-003/AK6).
    pub fn set_telemetry_source(&self, source: Box<dyn TelemetrySource>) {
        if let Ok(mut t) = self.inner.telemetry.lock() {
            t.source = source;
            t.last = None;
        }
    }

    /// Frische Werte ohne Drosselung, für das Warten auf die Freigabe des GPU-Speichers
    /// (PROC-014; Ausnahme in RES-003/AK3, AK7); die Anzeige erhält sie mit.
    fn telemetry_now(&self) -> Telemetry {
        let Ok(mut t) = self.inner.telemetry.lock() else {
            return Telemetry {
                gpus: Vec::new(),
                samples: 0,
                notes: vec!["Telemetrie nicht verfügbar".into()],
            };
        };
        let (gpus, notes) = t.source.sample();
        t.samples += 1;
        let fresh = Telemetry {
            gpus,
            samples: t.samples,
            notes,
        };
        t.last = Some(fresh.clone());
        fresh
    }

    /// Aktuelle Werte; die Quellen werden höchstens einmal je Sekunde gefragt (RES-003/AK3)
    /// und nur, wenn jemand fragt (AK7).
    fn telemetry(&self) -> Telemetry {
        let now = u64::try_from(self.inner.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let Ok(mut t) = self.inner.telemetry.lock() else {
            return Telemetry {
                gpus: Vec::new(),
                samples: 0,
                notes: vec!["Telemetrie nicht verfügbar".into()],
            };
        };
        if t.throttle.due(now) || t.last.is_none() {
            let (gpus, notes) = t.source.sample();
            t.samples += 1;
            t.last = Some(Telemetry {
                gpus,
                samples: t.samples,
                notes,
            });
        }
        t.last.clone().unwrap_or(Telemetry {
            gpus: Vec::new(),
            samples: t.samples,
            notes: Vec::new(),
        })
    }

    /// Schätzung des GPU-Speicherbedarfs eines Presets (RES-004); ohne Grundlage eine
    /// Begründung statt eines Fehlers, damit der Start möglich bleibt (AK5, AK6).
    fn vram_estimate(&self, preset: &ServerPreset) -> VramResponse {
        let none = |reason: String| VramResponse {
            estimate: None,
            reason: Some(reason),
        };
        let (inst, adapter) = match self.install(preset.engine_id) {
            Ok(pair) => pair,
            Err(e) => return none(e.message),
        };
        let schema = match self.schema_of(&inst, adapter.as_ref()) {
            Ok(s) => s,
            Err(e) => return none(e.message),
        };
        let inputs = match adapter.vram_inputs(&schema, &preset.settings) {
            Ok(i) => i,
            Err(reason) => return none(reason),
        };
        let model = preset
            .settings
            .model_ref
            .clone()
            .or_else(|| {
                preset
                    .settings
                    .get(&ParamPath::top("--model"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .filter(|m| !m.trim().is_empty());
        let Some(model) = model else {
            return none("Kein Modell angegeben".into());
        };
        let hub = infvr_adapters::models::hf_hub_cache_dir(&|k| std::env::var(k).ok());
        let Some(dir) = infvr_adapters::models::model_dir(&model, hub.as_deref()) else {
            return none(format!(
                "Konfiguration von {model} nicht gefunden (lokaler Ordner oder Hugging-Face-Cache)"
            ));
        };
        let Some(config) = infvr_adapters::models::read_model_config(&dir) else {
            return none(format!(
                "config.json in {} fehlt oder ist unlesbar",
                dir.display()
            ));
        };
        let arch = match ModelArch::from_config(&config) {
            Ok(a) => a,
            Err(reason) => return none(reason),
        };
        let checkpoint = infvr_adapters::models::checkpoint_bytes(&dir);
        // GPU aus der Telemetrie: kleinste unter den genutzten; belegter Speicher zählt nur,
        // solange kein eigener Server läuft (sonst wäre es dessen eigener Bedarf).
        let count =
            (inputs.tensor_parallel_size.max(1) * inputs.pipeline_parallel_size.max(1)) as usize;
        let tele = self.telemetry();
        let used_gpus: Vec<_> = tele
            .gpus
            .iter()
            .filter(|g| g.vram_total_bytes.is_some())
            .take(count)
            .collect();
        let idle = matches!(
            self.inner.supervisor.state(),
            ServerState::Idle | ServerState::Crashed { .. }
        );
        let gpu = used_gpus
            .iter()
            .filter_map(|g| g.vram_total_bytes)
            .min()
            .map(|total_bytes| GpuBudget {
                total_bytes,
                used_bytes: if idle {
                    used_gpus.iter().filter_map(|g| g.vram_used_bytes).max()
                } else {
                    None
                },
            });
        VramResponse {
            estimate: Some(estimate(&arch, checkpoint, &inputs, gpu)),
            reason: None,
        }
    }

    // --- Modellkatalog (MDL-003 bis MDL-017) -------------------------------------------

    fn hub(&self) -> Option<PathBuf> {
        infvr_adapters::models::hf_hub_cache_dir(&|k| std::env::var(k).ok())
    }

    /// Kontext des Einlesens: Orte, Formate aller Adapter, beigesteuerte Ordner.
    fn catalog_ctx(&self) -> ScanContext {
        let env = |k: &str| std::env::var(k).ok();
        let formats = self.model_formats();
        let mut adapter_sources = Vec::new();
        for a in &engines::all() {
            for path in a.model_sources(&env) {
                adapter_sources.push(adapter_source(&a.profile().kind, &path));
            }
        }
        // DL-007/AK2, MDL-018: der Modellordner ist von selbst eine Quelle
        for dir in self.model_folders() {
            adapter_sources.push(adapter_source("downloads", &dir));
        }
        let with_presets = self
            .presets()
            .list()
            .presets
            .iter()
            .filter_map(|p| self.preset_entry(&p.settings))
            .collect();
        ScanContext {
            hub: self.hub(),
            formats,
            adapter_sources,
            with_presets,
        }
    }

    /// Ort zu einer Modellangabe: vorhandener Pfad oder `org/name` im Cache.
    fn ref_location(model_ref: &str) -> ModelLocation {
        let looks_like_path = model_ref.starts_with('/')
            || model_ref.starts_with('.')
            || model_ref.starts_with('~')
            || Path::new(model_ref).exists();
        if looks_like_path {
            ModelLocation::Path {
                path: model_ref.to_string(),
            }
        } else {
            ModelLocation::HubId {
                id: model_ref.to_string(),
            }
        }
    }

    /// Katalogeintrag eines Presets: die Zuordnung, sonst über die Modellangabe
    /// (MDL-011/AK4, MDL-012).
    fn preset_entry(&self, settings: &LaunchSettings) -> Option<Uuid> {
        if let Some(id) = settings.model_entry
            && self.entry_location(id).is_some()
        {
            return Some(id);
        }
        let model = settings.model_ref.as_deref()?;
        let key = infvr_adapters::catalog::location_key(
            &Self::ref_location(model),
            self.hub().as_deref(),
        );
        self.inner.catalog.item_by_key(&key).map(|i| i.entry.id)
    }

    /// Ort eines Eintrags aus der Liste oder, vor dem ersten Einlesen, aus der Datei.
    fn entry_location(&self, id: Uuid) -> Option<(ModelLocation, EntryState)> {
        if let Some(item) = self.inner.catalog.item(id) {
            return Some((item.entry.location, item.state));
        }
        let (file, _) = self.inner.catalog.load();
        file.entries
            .into_iter()
            .find(|e| e.id == id)
            .map(|e| (e.location, EntryState::Present))
    }

    /// Beim Speichern: Zuordnung setzen und die Modellangabe im Klartext mitschreiben
    /// (MDL-011/AK4, MDL-012/AK3).
    pub(crate) fn associate(&self, settings: &mut LaunchSettings) {
        if let Some(model) = settings.model_ref.as_deref() {
            let key = infvr_adapters::catalog::location_key(
                &Self::ref_location(model),
                self.hub().as_deref(),
            );
            if let Some(item) = self.inner.catalog.item_by_key(&key) {
                settings.model_entry = Some(item.entry.id);
                return;
            }
        }
        if let Some((location, _)) = settings.model_entry.and_then(|id| self.entry_location(id)) {
            settings.model_ref = Some(location.text().to_string());
        }
    }

    /// Presets nach Katalogeintrag gruppiert, sonst nach Modellangabe (MDL-012/AK1).
    fn group_presets(&self, presets: &[ServerPreset]) -> Vec<PresetGroup> {
        let mut groups: Vec<PresetGroup> = Vec::new();
        for p in presets {
            let entry = self.preset_entry(&p.settings);
            let title = match entry.and_then(|id| self.inner.catalog.item(id)) {
                Some(item) => item.entry.name(),
                None => p
                    .settings
                    .model_ref
                    .clone()
                    .unwrap_or_else(|| infvr_core::preset::NO_MODEL.to_string()),
            };
            match groups
                .iter_mut()
                .find(|g| g.entry == entry && g.model == title)
            {
                Some(g) => g.presets.push(p.clone()),
                None => groups.push(PresetGroup {
                    model: title,
                    entry,
                    presets: vec![p.clone()],
                }),
            }
        }
        groups.sort_by(|a, b| a.model.cmp(&b.model));
        for g in &mut groups {
            g.presets.sort_by(|a, b| a.name.cmp(&b.name));
        }
        groups
    }

    /// Verwendbarkeit mit den registrierten Engines (MDL-008/AK1).
    fn engine_fits(&self, formats: &[String]) -> Vec<EngineFit> {
        self.installations()
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|inst| {
                let ids: Vec<String> = engines::by_kind(&inst.kind)
                    .map(|a| a.model_formats().into_iter().map(|f| f.id).collect())
                    .unwrap_or_default();
                EngineFit {
                    engine_id: inst.id,
                    name: inst.name,
                    kind: inst.kind,
                    usable: usable_with(formats, &ids),
                }
            })
            .collect()
    }

    /// Liste für die Oberfläche; liest bei veraltetem Stand im Hintergrund neu ein
    /// (MDL-014/AK1: der letzte Stand erscheint sofort).
    fn catalog_list(&self, force: bool) -> CatalogList {
        let catalog = &self.inner.catalog;
        if force || catalog.stale() {
            catalog.start_scan(self.catalog_ctx(), force);
        }
        let (file, load_error) = catalog.load();
        let presets = self.presets().list().presets;
        let running_entry = matches!(
            self.inner.supervisor.state(),
            ServerState::Idle | ServerState::Crashed { .. }
        )
        .then_some(None)
        .unwrap_or_else(|| {
            self.inner
                .last_preset
                .lock()
                .ok()
                .and_then(|p| p.as_ref().and_then(|p| self.preset_entry(&p.settings)))
        });
        let used = self
            .inner
            .last_used
            .lock()
            .map(|u| u.clone())
            .unwrap_or_default();
        let ctx = self.catalog_ctx();
        let source_title = |e: &CatalogEntry| match &e.origin {
            EntryOrigin::Manual => "einzeln aufgenommen".to_string(),
            EntryOrigin::Source { id } => file
                .sources
                .iter()
                .find(|s| s.id == *id)
                .map(|s| match s.kind {
                    SourceKind::HfCache => "Hugging-Face-Cache".to_string(),
                    _ => s.path.clone().unwrap_or_default(),
                })
                .or_else(|| {
                    let own = ctx.adapter_sources.iter().find(|(i, _, _)| i == id);
                    own.map(|(_, _, path)| path.display().to_string())
                })
                .unwrap_or_else(|| "Quelle einer Engine".to_string()),
        };
        let loaded = self.loaded_models();
        let items: Vec<CatalogItem> = catalog
            .items()
            .into_iter()
            .map(|i| {
                let preset_count = presets
                    .iter()
                    .filter(|p| self.preset_entry(&p.settings) == Some(i.entry.id))
                    .count();
                CatalogItem {
                    name: i.entry.name(),
                    source: source_title(&i.entry),
                    engines: self.engine_fits(i.facts.as_ref().map_or(&[][..], |f| &f.formats)),
                    preset_count: u32::try_from(preset_count).unwrap_or(u32::MAX),
                    last_used: used.get(&i.entry.id).cloned(),
                    running: running_entry == Some(i.entry.id),
                    recommendation: loaded.get(i.entry.location.text()).cloned(),
                    state: i.state,
                    facts: i.facts,
                    entry: i.entry,
                }
            })
            .collect();
        let found = catalog.found_per_source();
        let mut sources: Vec<CatalogSourceView> = file
            .sources
            .iter()
            .map(|s| CatalogSourceView {
                title: match s.kind {
                    SourceKind::HfCache => "Hugging-Face-Cache".into(),
                    _ => s.path.clone().unwrap_or_default(),
                },
                found: found
                    .iter()
                    .find(|(id, _)| *id == s.id)
                    .map_or(0, |(_, n)| *n),
                source: s.clone(),
            })
            .collect();
        for (id, engine, path) in ctx.adapter_sources.clone() {
            if !sources.iter().any(|s| s.source.id == id) {
                sources.push(CatalogSourceView {
                    title: if engine == "downloads" {
                        path.display().to_string()
                    } else {
                        format!("{} ({engine})", path.display())
                    },
                    found: found.iter().find(|(i, _)| *i == id).map_or(0, |(_, n)| *n),
                    source: infvr_core::catalog::CatalogSource {
                        id,
                        kind: SourceKind::Adapter,
                        path: Some(path.display().to_string()),
                        max_depth: None,
                        engine: Some(engine),
                        enabled: true,
                    },
                });
            }
        }
        let total_bytes = items
            .iter()
            .filter_map(|i| i.facts.as_ref().and_then(|f| f.size_bytes))
            .sum();
        let hidden = file
            .hidden
            .iter()
            .map(|key| HiddenEntry {
                id: infvr_core::catalog::entry_id(key),
                location: key
                    .split_once(':')
                    .map_or(key.as_str(), |(_, rest)| rest)
                    .to_string(),
            })
            .collect();
        CatalogList {
            items,
            sources,
            scan: catalog.scan_status(),
            file_error: load_error.or_else(|| catalog.file_error()),
            total_bytes,
            hidden,
            formats: ctx.formats,
        }
    }

    /// Vorschau des Erkannten (MDL-003/AK1, AK4).
    fn catalog_probe(&self, path: &str) -> CatalogProbe {
        let ctx = self.catalog_ctx();
        let location = ModelLocation::Path {
            path: path.trim().to_string(),
        };
        let key = infvr_adapters::catalog::location_key(&location, ctx.hub.as_deref());
        // Ein Pfad in den Hugging-Face-Cache gehört zum Cache-Eintrag (Spec §4).
        let location = match key.strip_prefix("hub:") {
            Some(id) => ModelLocation::HubId { id: id.to_string() },
            None => location,
        };
        let p = infvr_adapters::catalog::probe(&location, ctx.hub.as_deref(), &ctx.formats, true);
        let existing = self
            .inner
            .catalog
            .item_by_key(&key)
            .map(|i| i.entry.id)
            .or_else(|| {
                let (file, _) = self.inner.catalog.load();
                file.entries
                    .iter()
                    .find(|e| {
                        infvr_adapters::catalog::location_key(&e.location, ctx.hub.as_deref())
                            == key
                    })
                    .map(|e| e.id)
            });
        CatalogProbe {
            name: location.derived_name(),
            engines: self.engine_fits(&p.facts.formats),
            state: p.state,
            facts: p.facts,
            existing,
            location,
        }
    }

    /// Einzeln aufnehmen (MDL-003/AK2, AK4, AK5, AK6).
    fn catalog_add(&self, path: &str) -> Result<CatalogItem, RemoteError> {
        let probe = self.catalog_probe(path);
        match probe.state {
            EntryState::Missing => return Err(bad(format!("{path}: Pfad existiert nicht"))),
            EntryState::Unreadable => return Err(bad(format!("{path}: nicht lesbar"))),
            EntryState::Present => {}
        }
        if let Some(id) = probe.existing {
            return self.catalog_item_view(id);
        }
        let ctx = self.catalog_ctx();
        let key = infvr_adapters::catalog::location_key(&probe.location, ctx.hub.as_deref());
        let entry = CatalogEntry {
            id: infvr_core::catalog::entry_id(&key),
            location: probe.location.clone(),
            origin: EntryOrigin::Manual,
            display_name: None,
            tags: Vec::new(),
            note: None,
            added_at: now_rfc3339(),
        };
        self.inner
            .catalog
            .modify(|f| {
                f.entries.push(entry.clone());
                f.hidden.retain(|h| *h != key);
                Ok(())
            })
            .map_err(bad)?;
        let item = self.inner.catalog.refresh_item(entry, &ctx);
        self.catalog_item_view(item.entry.id)
    }

    fn catalog_item_view(&self, id: Uuid) -> Result<CatalogItem, RemoteError> {
        self.catalog_list(false)
            .items
            .into_iter()
            .find(|i| i.entry.id == id)
            .ok_or_else(|| bad(format!("Eintrag {id} ist nicht im Katalog")))
    }

    /// Ändert einen Eintrag und speichert ihn in der Katalogdatei (MDL-009/AK2).
    fn catalog_change_entry(
        &self,
        id: Uuid,
        change: impl FnOnce(&mut CatalogEntry),
    ) -> Result<CatalogItem, RemoteError> {
        let current = self
            .inner
            .catalog
            .item(id)
            .map(|i| i.entry)
            .or_else(|| {
                self.inner
                    .catalog
                    .load()
                    .0
                    .entries
                    .into_iter()
                    .find(|e| e.id == id)
            })
            .ok_or_else(|| bad(format!("Eintrag {id} ist nicht im Katalog")))?;
        let mut entry = current;
        change(&mut entry);
        let stored = entry.clone();
        self.inner
            .catalog
            .modify(|f| {
                match f.entries.iter_mut().find(|e| e.id == id) {
                    Some(e) => *e = stored,
                    None => f.entries.push(stored),
                }
                Ok(())
            })
            .map_err(bad)?;
        self.inner.catalog.refresh_item(entry, &self.catalog_ctx());
        self.catalog_item_view(id)
    }

    /// Pfad neu zuweisen (MDL-013/AK3): erst prüfen und Abweichungen nennen, mit `confirm`
    /// übernehmen. Kennung und eigene Angaben bleiben (MDL-009/AK3).
    fn catalog_reassign(
        &self,
        id: Uuid,
        path: &str,
        confirm: bool,
    ) -> Result<ReassignCheck, RemoteError> {
        let old = self
            .inner
            .catalog
            .item(id)
            .ok_or_else(|| bad(format!("Eintrag {id} ist nicht im Katalog")))?;
        let probe = self.catalog_probe(path);
        let mut differences = Vec::new();
        if probe.state != EntryState::Present {
            return Err(bad(format!("{path}: am neuen Ort liegt nichts Lesbares")));
        }
        let old_formats = old
            .facts
            .as_ref()
            .map(|f| f.formats.clone())
            .unwrap_or_default();
        if probe.facts.formats != old_formats {
            differences.push(format!(
                "Format: bisher {}, am neuen Ort {}",
                if old_formats.is_empty() {
                    "unbekannt".into()
                } else {
                    old_formats.join(", ")
                },
                if probe.facts.formats.is_empty() {
                    "unbekannt".into()
                } else {
                    probe.facts.formats.join(", ")
                }
            ));
        }
        if let (Some(a), Some(b)) = (
            old.facts.as_ref().and_then(|f| f.architecture.clone()),
            probe.facts.architecture.clone(),
        ) && a != b
        {
            differences.push(format!("Architektur: bisher {a}, am neuen Ort {b}"));
        }
        if let Some(other) = probe.existing.filter(|e| *e != id) {
            differences.push(format!(
                "Der neue Ort ist schon als anderer Eintrag im Katalog ({other})"
            ));
        }
        if !confirm {
            return Ok(ReassignCheck {
                probe,
                differences,
                applied: false,
            });
        }
        let location = probe.location.clone();
        self.catalog_change_entry(id, |e| {
            e.location = location;
            if e.origin != EntryOrigin::Manual {
                e.origin = EntryOrigin::Manual;
            }
        })?;
        Ok(ReassignCheck {
            probe,
            differences,
            applied: true,
        })
    }

    /// Verweis entfernen (MDL-012/AK5, MDL-015/AK2): ohne `confirm` nur die betroffenen
    /// Presets nennen. Ein Fund aus einer Quelle wird ausgeblendet; Modelldateien bleiben.
    fn catalog_remove(&self, id: Uuid, confirm: bool) -> Result<RemoveCheck, RemoteError> {
        let item = self
            .inner
            .catalog
            .item(id)
            .ok_or_else(|| bad(format!("Eintrag {id} ist nicht im Katalog")))?;
        let presets: Vec<String> = self
            .presets()
            .list()
            .presets
            .into_iter()
            .filter(|p| self.preset_entry(&p.settings) == Some(id))
            .map(|p| p.name)
            .collect();
        if !confirm {
            return Ok(RemoveCheck {
                presets,
                removed: false,
            });
        }
        let key = item.key.clone();
        let from_source = matches!(item.entry.origin, EntryOrigin::Source { .. });
        self.inner
            .catalog
            .modify(|f| {
                f.entries.retain(|e| e.id != id);
                if from_source && !f.hidden.contains(&key) {
                    f.hidden.push(key.clone());
                }
                Ok(())
            })
            .map_err(bad)?;
        self.inner.catalog.drop_items(|i| i.entry.id != id);
        Ok(RemoveCheck {
            presets,
            removed: true,
        })
    }

    /// Fund aus- bzw. einblenden (MDL-004/AK4).
    fn catalog_hide(&self, id: Uuid, hide: bool) -> Result<bool, RemoteError> {
        if hide {
            let item = self
                .inner
                .catalog
                .item(id)
                .ok_or_else(|| bad(format!("Eintrag {id} ist nicht im Katalog")))?;
            let key = item.key.clone();
            self.inner
                .catalog
                .modify(|f| {
                    if !f.hidden.contains(&key) {
                        f.hidden.push(key.clone());
                    }
                    Ok(())
                })
                .map_err(bad)?;
            self.inner.catalog.drop_items(|i| i.key != key);
        } else {
            self.inner
                .catalog
                .modify(|f| {
                    f.hidden.retain(|k| infvr_core::catalog::entry_id(k) != id);
                    Ok(())
                })
                .map_err(bad)?;
            self.inner.catalog.invalidate();
        }
        Ok(true)
    }

    fn catalog_add_source(
        &self,
        path: &str,
        max_depth: Option<u8>,
    ) -> Result<CatalogList, RemoteError> {
        let path = path.trim();
        if !Path::new(path).is_dir() {
            return Err(bad(format!("{path}: kein lesbarer Ordner")));
        }
        self.inner
            .catalog
            .modify(|f| {
                if f.sources.iter().any(|s| s.path.as_deref() == Some(path)) {
                    return Err(format!("{path} ist schon als Quelle hinterlegt"));
                }
                f.add_folder_source(
                    Uuid::new_v4(),
                    path,
                    max_depth.unwrap_or(infvr_core::catalog::DEFAULT_DEPTH),
                );
                Ok(())
            })
            .map_err(bad)?;
        Ok(self.catalog_list(true))
    }

    /// Quelle entfernen (MDL-004/AK5): Einträge mit Presets bleiben als einzeln
    /// aufgenommene; eingebaute Quellen lassen sich nicht entfernen (MDL-005/AK4).
    fn catalog_remove_source(&self, id: Uuid) -> Result<CatalogList, RemoteError> {
        let keep: Vec<CatalogEntry> = self
            .inner
            .catalog
            .items()
            .into_iter()
            .filter(|i| i.entry.origin == EntryOrigin::Source { id })
            .filter(|i| {
                self.presets()
                    .list()
                    .presets
                    .iter()
                    .any(|p| self.preset_entry(&p.settings) == Some(i.entry.id))
            })
            .map(|i| i.entry)
            .collect();
        self.inner
            .catalog
            .modify(|f| {
                let source = f
                    .sources
                    .iter()
                    .find(|s| s.id == id)
                    .ok_or_else(|| format!("Quelle {id} gibt es nicht"))?;
                if source.built_in() {
                    return Err(
                        "Eingebaute Quellen lassen sich abschalten, aber nicht entfernen".into(),
                    );
                }
                f.sources.retain(|s| s.id != id);
                f.entries.retain(|e| e.origin != EntryOrigin::Source { id });
                for mut e in keep {
                    e.origin = EntryOrigin::Manual;
                    if e.added_at.is_empty() {
                        e.added_at = now_rfc3339();
                    }
                    f.entries.push(e);
                }
                Ok(())
            })
            .map_err(bad)?;
        Ok(self.catalog_list(true))
    }

    /// Quelle ein- oder ausschalten (MDL-005/AK2, AK4); Quellen der Adapter werden dafür
    /// in die Datei übernommen.
    fn catalog_enable_source(&self, id: Uuid, enabled: bool) -> Result<CatalogList, RemoteError> {
        let adapter = self
            .catalog_ctx()
            .adapter_sources
            .into_iter()
            .find(|(i, _, _)| *i == id);
        self.inner
            .catalog
            .modify(|f| {
                if let Some(s) = f.sources.iter_mut().find(|s| s.id == id) {
                    s.enabled = enabled;
                    return Ok(());
                }
                let (_, engine, path) =
                    adapter.ok_or_else(|| format!("Quelle {id} gibt es nicht"))?;
                f.sources.push(infvr_core::catalog::CatalogSource {
                    id,
                    kind: SourceKind::Adapter,
                    path: Some(path.display().to_string()),
                    max_depth: None,
                    engine: Some(engine),
                    enabled,
                });
                Ok(())
            })
            .map_err(bad)?;
        Ok(self.catalog_list(true))
    }

    /// Speicherschätzung für einen Eintrag mit den Standardwerten einer Engine (MDL-017).
    fn catalog_estimate(&self, id: Uuid, engine_id: Uuid) -> VramResponse {
        let Some((location, _)) = self.entry_location(id) else {
            return VramResponse {
                estimate: None,
                reason: Some(format!("Eintrag {id} ist nicht im Katalog")),
            };
        };
        let mut preset = ServerPreset::new(Uuid::nil(), "Katalog", engine_id);
        preset.settings.model_ref = Some(location.text().to_string());
        self.vram_estimate(&preset)
    }

    fn recipe_path(&self, kind: &str) -> PathBuf {
        self.inner
            .dirs
            .config
            .join("recipes")
            .join(format!("{kind}.toml"))
    }

    /// Rezept zur Anzeige und Bearbeitung; die Datei wird bei jedem Aufruf neu gelesen,
    /// damit Änderungen außerhalb der Oberfläche gelten (ENG-017/AK6).
    fn recipe_doc(&self, kind: &str) -> Result<RecipeDoc, RemoteError> {
        let adapter =
            engines::by_kind(kind).ok_or_else(|| bad(format!("kein Adapter {kind:?}")))?;
        let template = adapter.default_recipe();
        let (text, customized) = match std::fs::read_to_string(self.recipe_path(kind)) {
            Ok(t) => (t, true),
            Err(_) => (template.unwrap_or_default().to_string(), false),
        };
        let (recipe, error) = if text.trim().is_empty() {
            (None, None)
        } else {
            match Recipe::from_toml(&text) {
                Ok(r) => (Some(r), None),
                Err(e) => (None, Some(e.to_string())),
            }
        };
        Ok(RecipeDoc {
            kind: kind.to_string(),
            title: adapter.profile().title,
            text,
            customized,
            has_template: template.is_some(),
            recipe,
            error,
        })
    }

    /// Speichert ein Rezept nur, wenn es gültig ist (ENG-017/AK2, AK4).
    fn save_recipe(&self, kind: &str, text: &str) -> Result<RecipeDoc, RemoteError> {
        engines::by_kind(kind).ok_or_else(|| bad(format!("kein Adapter {kind:?}")))?;
        let recipe = Recipe::from_toml(text).map_err(|e| bad(e.to_string()))?;
        if recipe.engine != kind {
            return Err(bad(format!(
                "Rezept ist ungültig: engine = {:?}, erwartet {kind:?}",
                recipe.engine
            )));
        }
        write_atomic(&self.recipe_path(kind), text.as_bytes()).map_err(io)?;
        self.recipe_doc(kind)
    }

    /// Startet den Bezug einer Variante (ENG-014), wahlweise in einer bestimmten Version
    /// (ENG-022).
    fn start_install(
        &self,
        kind: &str,
        variant: &str,
        values: PlanValues,
    ) -> Result<JobView, RemoteError> {
        let adapter =
            engines::by_kind(kind).ok_or_else(|| bad(format!("kein Adapter {kind:?}")))?;
        let recipe = self.recipe(adapter.as_ref()).ok_or_else(|| {
            bad(format!(
                "Für {} gibt es kein Rezept",
                adapter.profile().title
            ))
        })?;
        self.start_job(
            adapter.as_ref(),
            &recipe,
            variant,
            JobKind::Install,
            None,
            values,
        )
    }

    /// Läuft gerade ein Server dieser Installation?
    fn server_uses(&self, id: Uuid) -> bool {
        let running = !matches!(
            self.inner.supervisor.state(),
            ServerState::Idle | ServerState::Crashed { .. }
        );
        let same_engine = self
            .inner
            .last_preset
            .lock()
            .map(|p| p.as_ref().is_some_and(|p| p.engine_id == id))
            .unwrap_or(false);
        running && same_engine
    }

    /// Startet die Aktualisierung einer bezogenen Installation (ENG-008), wahlweise auf
    /// eine bestimmte Version (ENG-022).
    fn start_upgrade(&self, id: Uuid, version: Option<String>) -> Result<JobView, RemoteError> {
        let (inst, adapter) = self.install(id)?;
        let InstallOrigin::Managed {
            variant, inputs, ..
        } = &inst.origin
        else {
            return Err(err(
                ErrorKind::NotAllowed,
                "Diese Engine wurde außerhalb des Produkts installiert; der Benutzer aktualisiert sie selbst, das Produkt erkennt die Änderung",
            ));
        };
        // AK2: nicht, solange ein Server dieser Installation läuft
        if self.server_uses(id) {
            return Err(err(
                ErrorKind::NotAllowed,
                "Ein Server dieser Installation läuft; vor der Aktualisierung beenden",
            ));
        }
        let recipe = self.recipe(adapter.as_ref()).ok_or_else(|| {
            bad(format!(
                "Für {} gibt es kein Rezept",
                adapter.profile().title
            ))
        })?;
        let variant = variant.clone();
        // Eingaben des Bezugs gelten weiter, soweit das Rezept sie noch kennt.
        let known = recipe
            .variants
            .iter()
            .find(|v| v.id == variant)
            .map(|v| v.inputs.iter().map(|i| i.id.clone()).collect::<Vec<_>>())
            .unwrap_or_default();
        let values = PlanValues {
            version,
            inputs: inputs
                .iter()
                .filter(|(k, _)| known.contains(k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        };
        self.start_job(
            adapter.as_ref(),
            &recipe,
            &variant,
            JobKind::Update,
            Some(id),
            values,
        )
    }

    /// Stellt eine Installation auf ihre vorgehaltene Version um (ENG-021/AK2). Die
    /// bisher aktuelle bleibt an deren Stelle vorgehalten.
    fn rollback(&self, id: Uuid) -> Result<EngineInstallation, RemoteError> {
        let (mut inst, adapter) = self.install(id)?;
        if inst.container.is_some() && !inst.runtime.is_local() {
            return self.container_rollback(inst);
        }
        let InstallOrigin::Managed {
            dir,
            variant,
            previous: Some(previous),
            inputs,
        } = inst.origin.clone()
        else {
            return Err(err(
                ErrorKind::NotAllowed,
                "Für diese Installation ist keine andere Version vorgehalten",
            ));
        };
        if self.server_uses(id) {
            return Err(err(
                ErrorKind::NotAllowed,
                "Ein Server dieser Installation läuft; vor dem Wechsel der Version beenden",
            ));
        }
        if self.inner.supervisor.job_running() {
            return Err(err(
                ErrorKind::NotAllowed,
                "Es läuft eine Installation oder Aktualisierung; danach erneut versuchen",
            ));
        }
        let detected = adapter
            .detect(Path::new(&previous.program))
            .map_err(|e| bad(format!("Die vorgehaltene Version ist nicht nutzbar: {e}")))?;
        let kept = PreviousVersion {
            size_bytes: updates::dir_size(Path::new(&dir)),
            dir,
            program: inst.program.clone(),
            version: inst.detected_version.clone(),
        };
        inst.program = previous.program.clone();
        inst.detected_version = if detected.version.is_empty() {
            previous.version.clone()
        } else {
            detected.version
        };
        inst.origin = InstallOrigin::Managed {
            dir: previous.dir,
            variant,
            previous: Some(kept),
            inputs,
        };
        // ENG-021/AK3: Der neue Fingerabdruck stößt beim nächsten Lesen des Schemas den
        // Abgleich an (ENG-007); der Zwischenspeicher behält dafür den alten.
        self.installations().update(&inst).map_err(io)?;
        Ok(inst)
    }

    /// Entfernt die vorgehaltene Version (ENG-021/AK5).
    fn remove_previous(&self, id: Uuid) -> Result<EngineInstallation, RemoteError> {
        let (mut inst, _) = self.install(id)?;
        if inst.container.is_some() && !inst.runtime.is_local() {
            return self.container_remove_previous(inst);
        }
        let InstallOrigin::Managed {
            dir,
            variant,
            previous: Some(previous),
            inputs,
        } = inst.origin.clone()
        else {
            return Err(err(
                ErrorKind::NotAllowed,
                "Für diese Installation ist keine andere Version vorgehalten",
            ));
        };
        self.remove_engine_dir(&previous.dir);
        inst.origin = InstallOrigin::Managed {
            dir,
            variant,
            previous: None,
            inputs,
        };
        self.installations().update(&inst).map_err(io)?;
        Ok(inst)
    }

    fn updates_path(&self) -> PathBuf {
        self.inner.dirs.cache.join("updates.json")
    }

    /// Variante, nach der für eine Installation gesucht wird: die des Bezugs, bei einer
    /// selbst installierten Engine die erste des Rezepts mit einer Abfrage.
    fn update_variant<'a>(inst: &EngineInstallation, recipe: &'a Recipe) -> Option<&'a Variant> {
        // ENG-028/AK2: eine Container-Installation sucht nach ihrer Variante
        if let Some(c) = inst.container.as_ref().filter(|_| !inst.runtime.is_local()) {
            return recipe.variants.iter().find(|v| v.id == c.options);
        }
        match &inst.origin {
            InstallOrigin::Managed { variant, .. } => {
                recipe.variants.iter().find(|v| &v.id == variant)
            }
            InstallOrigin::External => recipe.variants.iter().find(|v| v.latest.is_some()),
        }
    }

    /// Versionsstand aller Installationen aus dem bekannten Stand (ENG-020/AK1); fragt
    /// nirgends an.
    fn update_infos(&self, state: &UpdateState) -> Result<Vec<UpdateInfo>, RemoteError> {
        let mut out = Vec::new();
        for inst in self.installations().list().map_err(io)? {
            let recipe = engines::by_kind(&inst.kind).and_then(|a| self.recipe(a.as_ref()));
            let variant = recipe.as_ref().and_then(|r| Self::update_variant(&inst, r));
            let latest = variant.and_then(|v| v.latest.as_ref());
            let known = state.entries.get(&inst.id).cloned().unwrap_or_default();
            let managed = matches!(inst.origin, InstallOrigin::Managed { .. });
            out.push(UpdateInfo {
                installation_id: inst.id,
                update_available: known
                    .available
                    .as_deref()
                    .is_some_and(|a| is_newer(&inst.detected_version, a)),
                installed: inst.detected_version,
                available: known.available,
                checked_at: known.checked_at.map(|t| {
                    infvr_adapters::files::rfc3339(
                        std::time::UNIX_EPOCH + std::time::Duration::from_secs(t),
                    )
                }),
                error: known.error,
                source: latest.map(|l| l.source.clone()).unwrap_or_default(),
                changes: latest.map(|l| l.changes.clone()).unwrap_or_default(),
                searchable: latest.is_some(),
                managed,
                version_selectable: managed && variant.is_some_and(Variant::takes_version),
            });
        }
        Ok(out)
    }

    /// Sucht für jede Installation mit Angaben im Rezept (ENG-019/AK1): eine Abfrage je
    /// Engine und Variante. Scheitert eine, bleibt der letzte Stand (ENG-018/AK3).
    fn check_updates(&self, auto: bool) -> Result<Vec<UpdateInfo>, RemoteError> {
        let path = self.updates_path();
        let mut state = UpdateState::load(&path);
        let installs = self.installations().list().map_err(io)?;
        state
            .entries
            .retain(|id, _| installs.iter().any(|i| &i.id == id));
        let mut results: std::collections::BTreeMap<(String, String), Result<String, String>> =
            std::collections::BTreeMap::new();
        for inst in &installs {
            let Some(recipe) = engines::by_kind(&inst.kind).and_then(|a| self.recipe(a.as_ref()))
            else {
                continue;
            };
            let Some(variant) = Self::update_variant(inst, &recipe) else {
                continue;
            };
            let Some(latest) = &variant.latest else {
                continue;
            };
            let result = results
                .entry((inst.kind.clone(), variant.id.clone()))
                .or_insert_with(|| updates::lookup(latest))
                .clone();
            let entry = state.entries.entry(inst.id).or_default();
            match result {
                Ok(version) => {
                    entry.available = Some(version);
                    entry.checked_at = Some(updates::now_secs());
                    entry.error = None;
                }
                Err(e) => entry.error = Some(e),
            }
        }
        if auto {
            state.last_auto = updates::now_secs();
        }
        state.save(&path).map_err(io)?;
        self.update_infos(&state)
    }

    /// Selbsttätige Suche beim Öffnen der Oberfläche: nur nach Zustimmung und höchstens
    /// einmal in 24 Stunden (ENG-019/AK3, AK4). Aufgerufen wird sie von einer
    /// verbundenen Oberfläche; der Dienst selbst sucht nie (AK5).
    fn auto_updates(&self) -> Result<AutoSearch, RemoteError> {
        let state = UpdateState::load(&self.updates_path());
        let allowed = self.settings().update_search == UpdateSearch::Allowed;
        if allowed && state.auto_due(updates::now_secs()) {
            return Ok(AutoSearch {
                searched: true,
                updates: self.check_updates(true)?,
            });
        }
        Ok(AutoSearch {
            searched: false,
            updates: self.update_infos(&state)?,
        })
    }

    /// Die Stellen, die bei einer Suche abgefragt würden (ENG-019/AK2).
    fn update_sources(&self) -> Result<Vec<UpdateSource>, RemoteError> {
        let installs = self.installations().list().map_err(io)?;
        let mut out = Vec::new();
        for adapter in engines::all() {
            let Some(recipe) = self.recipe(adapter.as_ref()) else {
                continue;
            };
            let kind = adapter.profile().kind;
            for variant in &recipe.variants {
                let Some(latest) = &variant.latest else {
                    continue;
                };
                let installed = installs.iter().any(|i| {
                    i.kind == kind
                        && Self::update_variant(i, &recipe).is_some_and(|v| v.id == variant.id)
                });
                out.push(UpdateSource {
                    engine: recipe.title.clone(),
                    variant: variant.title.clone(),
                    source: latest.source.clone(),
                    installed,
                });
            }
        }
        Ok(out)
    }

    /// Vorschau eines Bezugs: Schritte wie ausgeführt, Voraussetzungen, Eingaben mit dem
    /// auf diesem Rechner erkannten Vorschlag. Fragt nirgends im Netz an.
    fn install_preview(
        &self,
        kind: &str,
        variant: &str,
        mut values: PlanValues,
    ) -> Result<InstallPreview, RemoteError> {
        let adapter =
            engines::by_kind(kind).ok_or_else(|| bad(format!("kein Adapter {kind:?}")))?;
        let doc = self.recipe_doc(kind)?;
        let recipe = doc
            .recipe
            .ok_or_else(|| bad(doc.error.unwrap_or_else(|| "kein Rezept".into())))?;
        let v = recipe
            .variants
            .iter()
            .find(|v| v.id == variant)
            .ok_or_else(|| bad(format!("Variante {variant:?} gibt es im Rezept nicht")))?;
        let mut inputs = Vec::new();
        for input in &v.inputs {
            let detected = updates::detect_input(input);
            let given = values.inputs.get(&input.id).filter(|s| !s.is_empty());
            let value = given
                .cloned()
                .or_else(|| detected.clone())
                .unwrap_or_else(|| input.default.clone());
            if given.is_none() && !value.is_empty() {
                values.inputs.insert(input.id.clone(), value.clone());
            }
            inputs.push(InputView {
                id: input.id.clone(),
                title: input.title.clone(),
                help: input.help.clone(),
                detected,
                value,
            });
        }
        let dir = self
            .inner
            .dirs
            .engines()
            .join(format!("{}-{variant}-…", adapter.profile().kind));
        let plan = plan_preview(&recipe, variant, &dir.display().to_string(), false, &values)
            .map_err(bad)?;
        let prerequisites = check_recipe_for(&recipe, Purpose::Install, variant);
        let env = self.system_env();
        let fix_unavailable = infvr_adapters::terminal::find(&env).err();
        let mut checks = Vec::new();
        if v.is_container() {
            let host = self.host_for_setup();
            if let Some(need) = infvr_core::setup::runtime_need(&host) {
                checks.push(need);
            }
        }
        for p in &prerequisites {
            if p.status.blocks() {
                checks.push(infvr_core::syscheck::missing_item(
                    kind,
                    p,
                    fix_unavailable.as_deref(),
                ));
            }
        }
        Ok(InstallPreview {
            plan,
            customized: doc.customized,
            prerequisites,
            version_selectable: v.takes_version(),
            inputs,
            checks,
        })
    }

    fn start_job(
        &self,
        adapter: &dyn EngineAdapter,
        recipe: &Recipe,
        variant: &str,
        kind: JobKind,
        upgrade_of: Option<Uuid>,
        values: PlanValues,
    ) -> Result<JobView, RemoteError> {
        // ENG-014/AK2: zuerst die Voraussetzungen; fehlt etwas, startet nichts.
        let missing: Vec<String> = check_recipe_for(recipe, Purpose::Install, variant)
            .into_iter()
            .filter(|r| r.blocking)
            .map(|r| r.title)
            .collect();
        if !missing.is_empty() {
            return Err(err(
                ErrorKind::NotAllowed,
                format!(
                    "Voraussetzungen fehlen oder sind veraltet: {}",
                    missing.join(", ")
                ),
            ));
        }
        let profile = adapter.profile();
        let job_id = Uuid::new_v4();
        let short: String = job_id.simple().to_string().chars().take(8).collect();
        let dir = self
            .inner
            .dirs
            .engines()
            .join(format!("{}-{variant}-{short}", profile.kind));
        // Angaben prüfen und Schritte zählen; die neueste Version ermittelt erst der
        // Auftrag selbst (ENG-022/AK1), damit dieser Aufruf nicht auf das Netz wartet.
        let plan = plan_preview(
            recipe,
            variant,
            &dir.display().to_string(),
            kind == JobKind::Update,
            &values,
        )
        .map_err(bad)?;
        let view = JobView {
            id: job_id.to_string(),
            kind,
            engine: profile.kind.clone(),
            variant: variant.to_string(),
            title: format!("{} – {}", recipe.title, plan.variant_title),
            state: JobState::Running {
                step: 0,
                step_count: u32::try_from(plan.steps.len()).unwrap_or(u32::MAX),
                step_title: "Vorbereitung".into(),
            },
        };
        self.inner.supervisor.job_begin(view.clone())?;
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let mut failed = view.clone();
            failed.state = JobState::Failed {
                message: format!("Verzeichnis {} nicht anlegbar: {e}", dir.display()),
            };
            self.inner.supervisor.job_update(failed);
            return Err(io(e));
        }
        let (tx, rx) = watch::channel(false);
        if let Ok(mut c) = self.inner.job_cancel.lock() {
            *c = Some(tx);
        }
        let app = self.clone();
        let work = JobWork {
            recipe: recipe.clone(),
            variant: variant.to_string(),
            update: kind == JobKind::Update,
            values,
            dir,
            upgrade_of,
        };
        tokio::spawn(app.job_task(view.clone(), work, rx));
        Ok(view)
    }

    /// Ermittelt, wo nötig, die neueste Version und legt den Plan fest (ENG-022/AK1).
    async fn resolve_plan(&self, work: &JobWork) -> Result<InstallPlan, String> {
        let sup = &self.inner.supervisor;
        let mut values = work.values.clone();
        let variant = work
            .recipe
            .variants
            .iter()
            .find(|v| v.id == work.variant)
            .ok_or_else(|| format!("Variante {:?} gibt es im Rezept nicht", work.variant))?;
        let unset = values.version.as_deref().is_none_or(str::is_empty);
        if variant.takes_version() && unset {
            let latest = variant
                .latest
                .clone()
                .ok_or("Das Rezept nennt keine Versionsabfrage")?;
            sup.job_output(
                format!(
                    "\r\n\x1b[1;36m▶ Neueste Version ermitteln ({})\x1b[0m\r\n$ {}\r\n",
                    latest.source,
                    latest
                        .run
                        .iter()
                        .map(|w| infvr_core::shell::quote(w))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
                .as_bytes(),
            );
            let found = tokio::task::spawn_blocking(move || updates::lookup(&latest))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| format!("Neueste Version nicht ermittelbar: {e}"))?;
            sup.job_output(format!("Neueste Version: {found}\r\n").as_bytes());
            values.version = Some(found);
        }
        plan_recipe(
            &work.recipe,
            &work.variant,
            &work.dir.display().to_string(),
            work.update,
            &values,
        )
    }

    async fn job_task(self, mut view: JobView, work: JobWork, mut cancel: watch::Receiver<bool>) {
        let sup = self.inner.supervisor.clone();
        let dir = work.dir.clone();
        let upgrade_of = work.upgrade_of;
        let (outcome, plan) = match self.resolve_plan(&work).await {
            Ok(plan) => (
                run_steps(&sup, &mut view, &plan, &mut cancel).await,
                Some(plan),
            ),
            Err(message) => (StepsOutcome::Failed(message), None),
        };
        let state = match (outcome, plan) {
            (StepsOutcome::Done, Some(plan)) => {
                let app = self.clone();
                let (p, d) = (plan.clone(), dir.clone());
                match tokio::task::spawn_blocking(move || app.finish_job(&p, &d, upgrade_of)).await
                {
                    Ok(Ok(id)) => JobState::Succeeded {
                        installation_id: id.to_string(),
                    },
                    Ok(Err(e)) => JobState::Failed {
                        message: format!("Prüfen und Eintragen gescheitert: {}", e.message),
                    },
                    Err(e) => JobState::Failed {
                        message: e.to_string(),
                    },
                }
            }
            (StepsOutcome::Failed(message), _) => JobState::Failed { message },
            (StepsOutcome::Cancelled, _) => JobState::Cancelled,
            (StepsOutcome::Done, None) => JobState::Failed {
                message: "kein Plan".into(),
            },
        };
        // ENG-014/AK3, ENG-008/AK4: Abbruch und Fehler hinterlassen nichts Nutzbares; die
        // bisherige Installation bleibt unberührt.
        if !matches!(state, JobState::Succeeded { .. }) {
            let _ = std::fs::remove_dir_all(&dir);
        }
        view.state = state;
        sup.job_update(view);
        if let Ok(mut c) = self.inner.job_cancel.lock() {
            *c = None;
        }
    }

    /// Prüft und registriert das Ergebnis (ENG-014/AK4) bzw. stellt die bestehende
    /// Installation auf das neue Verzeichnis um (ENG-008).
    fn finish_job(
        &self,
        plan: &InstallPlan,
        dir: &Path,
        upgrade_of: Option<Uuid>,
    ) -> Result<Uuid, RemoteError> {
        let adapter = engines::by_kind(&plan.engine)
            .ok_or_else(|| bad(format!("kein Adapter {:?}", plan.engine)))?;
        let managed = |previous: Option<PreviousVersion>| InstallOrigin::Managed {
            dir: dir.display().to_string(),
            variant: plan.variant.clone(),
            previous,
            inputs: plan.inputs.clone(),
        };
        // Nennt die Engine ihre Version nicht selbst, gilt die bezogene (ENG-022/AK2).
        let version_of = |detected: String| match (&plan.version, detected.is_empty()) {
            (Some(planned), true) => planned.clone(),
            _ => detected,
        };
        let store = self.installations();
        match upgrade_of {
            None => {
                let name = format!("{} ({})", adapter.profile().title, plan.variant_title);
                let mut inst = store
                    .register(adapter.as_ref(), Path::new(&plan.program), &name)
                    .map_err(|e| bad(e.to_string()))?;
                inst.origin = managed(None);
                inst.detected_version = version_of(inst.detected_version.clone());
                inst.default_env.extend(plan.default_env.clone());
                store.update(&inst).map_err(io)?;
                Ok(inst.id)
            }
            Some(id) => {
                let old = store
                    .get(id)
                    .map_err(io)?
                    .ok_or_else(|| bad(format!("Installation {id} ist nicht mehr eingetragen")))?;
                let detection = adapter
                    .detect(Path::new(&plan.program))
                    .map_err(|e| bad(e.to_string()))?;
                // ENG-021/AK1, AK4: Die bisherige Version bleibt als einzige Vorversion;
                // eine ältere Vorversion löst sie ab.
                let (kept, superseded) = match &old.origin {
                    InstallOrigin::Managed {
                        dir: old_dir,
                        previous,
                        ..
                    } => (
                        Some(PreviousVersion {
                            size_bytes: updates::dir_size(Path::new(old_dir)),
                            dir: old_dir.clone(),
                            program: old.program.clone(),
                            version: old.detected_version.clone(),
                        }),
                        previous.clone(),
                    ),
                    InstallOrigin::External => (None, None),
                };
                let mut inst = old.clone();
                inst.program = plan.program.clone();
                inst.detected_version = version_of(detection.version);
                inst.origin = managed(kept);
                inst.fingerprint = adapter.fingerprint(&inst);
                store.update(&inst).map_err(io)?;
                if let Some(superseded) = superseded {
                    self.remove_engine_dir(&superseded.dir);
                }
                Ok(id)
            }
        }
    }

    /// Entfernt ein Verzeichnis – nur innerhalb des verwalteten Orts, nie anderswo
    /// (ENG-014/AK5).
    fn remove_engine_dir(&self, dir: &str) {
        let dir = Path::new(dir);
        if strictly_inside(&self.inner.dirs.engines(), dir) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Entfernt die Verzeichnisse einer bezogenen Installation samt vorgehaltener Version.
    fn remove_managed_dir(&self, origin: &InstallOrigin) {
        if let InstallOrigin::Managed { dir, previous, .. } = origin {
            self.remove_engine_dir(dir);
            if let Some(previous) = previous {
                self.remove_engine_dir(&previous.dir);
            }
        }
    }

    pub fn supervisor(&self) -> &Supervisor {
        &self.inner.supervisor
    }

    /// Modellordner (MDL-018, DL-007/AK1): Einstellung oder `<Datenverzeichnis>/modelle`.
    pub(crate) fn download_dir(&self) -> PathBuf {
        let s = self.settings();
        if s.download_dir.is_empty() {
            self.inner.dirs.data.join("modelle")
        } else {
            PathBuf::from(s.download_dir)
        }
    }

    fn settings(&self) -> AppSettings {
        self.inner
            .settings
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    /// Ändert die Einstellungen und schreibt sie nach `settings.toml`.
    async fn update_settings(
        &self,
        change: impl FnOnce(&mut AppSettings),
    ) -> Result<AppSettings, RemoteError> {
        let updated = {
            let mut guard = self.inner.settings.lock().map_err(io)?;
            change(&mut guard);
            guard.clone()
        };
        let text = updated.to_toml().map_err(io)?;
        let path = self.inner.dirs.config.join("settings.toml");
        blocking(move || write_atomic(&path, text.as_bytes()).map_err(io)).await?;
        Ok(updated)
    }

    fn installations(&self) -> InstallationStore {
        InstallationStore::new(self.inner.dirs.installations())
    }

    fn presets(&self) -> PresetStore {
        let s = self.settings();
        let dir = self.template_dir(&s);
        if s.template_dir.is_empty() {
            PresetStore::new(dir)
        } else {
            PresetStore::chosen(dir)
        }
    }

    fn cache(&self) -> SchemaCache {
        SchemaCache::new(self.inner.dirs.schemas())
    }

    fn install(
        &self,
        id: Uuid,
    ) -> Result<(EngineInstallation, Box<dyn EngineAdapter>), RemoteError> {
        let inst = self
            .installations()
            .get(id)
            .map_err(io)?
            .ok_or_else(|| bad(format!("Installation {id} ist nicht eingetragen")))?;
        let adapter = engines::by_kind(&inst.kind)
            .ok_or_else(|| bad(format!("kein Adapter für {:?}", inst.kind)))?;
        Ok((inst, adapter))
    }

    /// Rezept einer Engine: lokale Datei, sonst die mitgelieferte Vorlage (ENG-015/AK5).
    fn recipe(&self, adapter: &dyn EngineAdapter) -> Option<Recipe> {
        let kind = adapter.profile().kind;
        let local = self
            .inner
            .dirs
            .config
            .join("recipes")
            .join(format!("{kind}.toml"));
        std::fs::read_to_string(local)
            .ok()
            .and_then(|t| Recipe::from_toml(&t).ok())
            .or_else(|| {
                adapter
                    .default_recipe()
                    .and_then(|t| Recipe::from_toml(t).ok())
            })
    }

    fn overlay_path(&self, adapter: &dyn EngineAdapter) -> PathBuf {
        let kind = adapter.profile().kind;
        self.inner.dirs.overlays().join(format!("{kind}.toml"))
    }

    fn schema_of(
        &self,
        inst: &EngineInstallation,
        adapter: &dyn EngineAdapter,
    ) -> Result<ParamSchema, RemoteError> {
        let fallback = self.recipe_fallback(inst, adapter);
        // ENG-033: das Image kann auf einem anderen Endpunkt der Laufzeit liegen
        let context = self.image_endpoint(inst);
        self.cache()
            .get_with(adapter, inst, false, fallback, context.as_deref())
            .map(|o| o.schema)
            .map_err(io)
    }

    fn config_path(&self) -> String {
        self.inner
            .paths
            .runtime_dir
            .join("run")
            .join("server.yaml")
            .display()
            .to_string()
    }

    fn secrets_index(&self) -> PathBuf {
        self.inner.dirs.config.join("secrets.toml")
    }

    /// Namen hinterlegter geheimer Werte; die Werte selbst stehen nur im Schlüsselbund.
    fn secret_names(&self) -> Vec<String> {
        #[derive(Deserialize, Default)]
        struct Index {
            #[serde(default)]
            names: Vec<String>,
        }
        std::fs::read_to_string(self.secrets_index())
            .ok()
            .and_then(|t| toml::from_str::<Index>(&t).ok())
            .unwrap_or_default()
            .names
    }

    fn write_secret_names(&self, mut names: Vec<String>) -> Result<(), RemoteError> {
        names.sort();
        names.dedup();
        let text = toml::to_string(&serde_json::json!({ "names": names })).map_err(io)?;
        write_atomic(&self.secrets_index(), text.as_bytes()).map_err(io)
    }

    /// Einstellungen mit aufgelösten Verweisen; dazu die echten Werte zum Maskieren.
    fn resolved(
        &self,
        settings: &LaunchSettings,
        reveal: Reveal,
    ) -> Result<(LaunchSettings, Vec<String>), RemoteError> {
        let mut settings = settings.clone();
        // MDL-002/AK2: ein hinterlegtes Zugangstoken erhält jeder Start als HF_TOKEN;
        // DIST-014/AK3: ebenso eines, das von außen mitgegeben wurde.
        if !settings.env.contains_key("HF_TOKEN")
            && !settings.secret_env.contains_key("HF_TOKEN")
            && (self.secret_names().iter().any(|n| n == HF_TOKEN_SECRET)
                || self.inner.secrets.external(HF_TOKEN_SECRET))
        {
            settings
                .secret_env
                .insert("HF_TOKEN".into(), HF_TOKEN_SECRET.into());
        }
        let mut values = Vec::new();
        if reveal == Reveal::Real {
            for name in referenced_secrets(&settings) {
                match self.inner.secrets.get(&name) {
                    Ok(Some(v)) => values.push((name, v)),
                    Ok(None) => {}
                    Err(e) => return Err(err(ErrorKind::NotAllowed, e.to_string())),
                }
            }
        }
        let lookup = |name: &str| match reveal {
            Reveal::Mask => Some(mask_placeholder(name)),
            Reveal::Real => values
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone()),
        };
        let out = resolve_secrets(&settings, &lookup)
            .map_err(|e| err(ErrorKind::NotAllowed, e.to_string()))?;
        Ok((out, values.into_iter().map(|(_, v)| v).collect()))
    }

    fn plan(
        &self,
        preset: &ServerPreset,
        reveal: Reveal,
        // gewählter Endpunkt der Container-Laufzeit; `None`: der aktive (ENG-033/AK5)
        container_context: Option<&str>,
    ) -> Result<(LaunchPlan, Vec<String>, ParamSchema), RemoteError> {
        let (inst, adapter) = self.install(preset.engine_id)?;
        let schema = self.schema_of(&inst, adapter.as_ref())?;
        let profile = adapter.profile();
        let config_path =
            matches!(profile.delivery, Delivery::ConfigFile { .. }).then(|| self.config_path());
        // ENG-012/AK4: geheime Werte über die Umgebung, wo die Engine das erlaubt
        let routed = route_secrets_via_env(&preset.settings, &profile.secret_env_params);
        let (mut settings, secret_values) = self.resolved(&routed, reveal)?;
        // MDL-012/AK2, AK3: Ort des zugeordneten Eintrags, sonst die Angabe aus der Datei
        if let Some((location, _)) = settings.model_entry.and_then(|id| self.entry_location(id)) {
            settings.model_ref = Some(adapter.model_argument(&location));
        }
        // MDL-011/AK1: bei benannten Modellen in deren Eintrag
        infvr_core::gateway::with_model_instance(&mut settings, &profile.model_names);
        // GW-003/AK3: alle Namen des Presets an die Engine, wo ihr Parameter mehrere nimmt
        if let infvr_core::gateway::ModelNames::Param { param, .. } = &profile.model_names {
            let def = schema.find(&param.section, &param.name);
            let list = profile.model_names.takes_list(def);
            let named = ServerPreset {
                settings: settings.clone(),
                ..preset.clone()
            };
            settings = infvr_core::gateway::with_model_names(&named, &profile.model_names, list);
        }
        // GW-013/AK2: Einstellungen der Engine für „Nur ein Modell gleichzeitig“
        if preset.single_model && profile.own_model_switching {
            let extra = adapter.single_model_values(&settings);
            settings.values.extend(extra);
        }
        let plan = if inst.runtime.is_local() {
            plan_launch(
                &settings,
                &schema,
                &inst,
                &profile,
                config_path.as_deref(),
                self.settings().stop_grace_ms,
            )
            .map_err(bad)?
        } else {
            // FLAG-011: Umgebung mit geheimem Wert erscheint im Befehl nur mit Namen
            let mut secret_names: std::collections::BTreeSet<String> =
                routed.secret_env.keys().cloned().collect();
            if settings.env.contains_key("HF_TOKEN") && !routed.env.contains_key("HF_TOKEN") {
                secret_names.insert("HF_TOKEN".into());
            }
            self.container_plan(
                &settings,
                &schema,
                &inst,
                adapter.as_ref(),
                &profile,
                config_path.as_deref(),
                &secret_names,
                container_context,
            )?
        };
        Ok((plan, secret_values, schema))
    }

    /// Startet ein Preset (CMD-003/AK2). Abweichungen vom Schema verhindern den Start
    /// (FLAG-009/AK4); ein belegter Port ebenso (PROC-007/AK2).
    async fn start_preset(&self, preset: ServerPreset) -> Result<Value, RemoteError> {
        self.start_preset_with(preset, None).await
    }

    /// Wie [`App::start_preset`], mit einer ersten Zeile im Terminal (GW-012/AK4).
    async fn start_preset_with(
        &self,
        preset: ServerPreset,
        banner: Option<String>,
    ) -> Result<Value, RemoteError> {
        // GW-018/AK6: ein angewandter Regelsatz muss gültig sein
        self.prepare_guard(&preset).await?;
        let app = self.clone();
        let p = preset.clone();
        let (plan, check_args, display, mask, (container, (pre_blockers, pre_hints))) = blocking(move || {
            let (inst, adapter) = app.install(p.engine_id)?;
            // PROC-015/AK1: Ältere Startskripte vorgebauter Radiance-Installationen auf
            // Prozessnamen `InfVR` statt `ld-linux-x86-64.so.2` anheben.
            if inst.kind == "radiance" && inst.runtime.is_local() {
                infvr_adapters::proc_inspect::upgrade_radiance_wrapper(Path::new(&inst.program));
            }
            let schema = app.schema_of(&inst, adapter.as_ref())?;
            let deviations = check_settings(&p.settings, &schema);
            if !deviations.is_empty() {
                return Err(err(
                    ErrorKind::NotAllowed,
                    format!(
                        "Template passt nicht zum Schema der Engine ({} Abweichungen: {}); erst entscheiden",
                        deviations.len(),
                        deviations
                            .iter()
                            .map(|d| format!("{} {:?}", d.path, d.kind))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            }
            // eigene Prüfung der Engine nur lokal; im Container liefe sie als zweiter Container
            let check_args = if inst.runtime.is_local() {
                adapter.profile().check_args
            } else {
                Vec::new()
            };
            // ENG-033/AK2, AK5: zuerst die Prüfung vor dem Start – sie kann den Endpunkt
            // der Laufzeit wählen; die Befehle danach tragen ihn
            let container = app.container_start(&inst, adapter.as_ref(), &p.settings)?;
            let context = container
                .as_ref()
                .and_then(|c| c.control.context.as_deref());
            let (display, _, _) = app.plan(&p, Reveal::Mask, context)?;
            let (plan, mask, _) = app.plan(&p, Reveal::Real, context)?;
            let mut prereqs = app.start_prerequisites(&inst, adapter.as_ref());
            // ENG-031/AK3
            prereqs.1.extend(adapter.start_hints(&p.settings));
            Ok((plan, check_args, display, mask, (container, prereqs)))
        })
        .await?;
        // PROC-007/AK2: Port; AK4: eigene Prüfung der Engine, wo sie eine anbietet.
        let port = plan
            .endpoint_url
            .rsplit_once(':')
            .and_then(|(_, p)| p.parse::<u16>().ok());
        let check_command = (!check_args.is_empty()).then(|| {
            let mut cmd = plan.command.clone();
            cmd.args.extend(check_args.iter().cloned());
            cmd
        });
        let mut warnings = missing_paths(&preset);
        let (container, mut blockers) = match container {
            Some(c) => {
                warnings.extend(c.warnings);
                (Some(c.control), c.blockers)
            }
            None => (None, Vec::new()),
        };
        // ENG-030/AK6
        blockers.extend(pre_blockers);
        warnings.extend(pre_hints);
        // MDL-013/AK4: Modell des Eintrags nicht gefunden
        if let Some(id) = self.preset_entry(&preset.settings)
            && let Some(item) = self.inner.catalog.item(id)
            && item.state != EntryState::Present
        {
            warnings.push(format!(
                "Modell „{}“ wurde nicht gefunden: {} – im Katalog den Pfad neu zuweisen",
                item.entry.name(),
                item.entry.location.text()
            ));
        }
        if let Some(id) = self.preset_entry(&preset.settings)
            && let Ok(mut used) = self.inner.last_used.lock()
        {
            used.insert(id, now_rfc3339());
        }
        let settings = self.settings();
        let req = LaunchRequest {
            command: plan.command,
            health_url: plan.health_url,
            endpoint_url: plan.endpoint_url,
            stop_grace_ms: plan.stop_grace_ms,
            label: preset.name.clone(),
            config_file: plan.config_file.map(|content| ConfigFileSpec {
                path: self.config_path(),
                content,
            }),
            settings: Some(preset.settings.clone()),
            preset_id: Some(preset.id.to_string()),
            session_log: settings.session_logs.then(|| SessionLogSpec {
                dir: self
                    .inner
                    .paths
                    .state_dir
                    .join("logs")
                    .display()
                    .to_string(),
                keep: settings.log_sessions_kept,
            }),
            precheck: Some(Precheck {
                port,
                command: check_command,
                blockers,
            }),
            display: Some(display.command),
            mask,
            banner,
            container,
        };
        let state = self.inner.supervisor.start(req).await?;
        self.analytics_start_observer();
        if let Ok(mut last) = self.inner.last_preset.lock() {
            *last = Some(preset);
        }
        to_value(StartResponse { state, warnings })
    }

    pub async fn dispatch(&self, method: &str, p: Value) -> Result<Value, RemoteError> {
        let sup = &self.inner.supervisor;
        match method {
            "status" => to_value(sup.snapshot()),
            "stop" => sup.stop().await.and_then(to_value),
            "acknowledge" => sup.acknowledge().and_then(to_value),

            "adapters.list" => to_value(
                engines::all()
                    .iter()
                    .map(|a| a.profile())
                    .collect::<Vec<_>>(),
            ),
            "engines.list" => {
                let app = self.clone();
                blocking(move || app.installations().list().map_err(io).and_then(to_value)).await
            }
            "engines.register" if p.get("image").is_some() => {
                let params: container::ImageParams = params(p)?;
                let app = self.clone();
                blocking(move || app.register_image(params)).await
            }
            "engines.register" => {
                let RegisterParams {
                    program,
                    name,
                    kind,
                } = params(p)?;
                let app = self.clone();
                blocking(move || app.register(&program, &name, kind.as_deref())).await
            }
            "engines.update" => {
                #[derive(Deserialize)]
                struct P {
                    installation: EngineInstallation,
                }
                let P { installation } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    app.installations()
                        .update(&installation)
                        .map_err(io)
                        .and_then(to_value)
                })
                .await
            }
            "engines.remove" => {
                let IdParam { id } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let store = app.installations();
                    let origin = store.get(id).map_err(io)?.map(|i| i.origin);
                    let removed = store.remove(id).map_err(io)?;
                    // ENG-014/AK5: bezogene Installationen vollständig entfernen
                    if removed && let Some(origin) = origin {
                        app.remove_managed_dir(&origin);
                    }
                    to_value(removed)
                })
                .await
            }
            "engines.install" => {
                let InstallParams {
                    kind,
                    variant,
                    version,
                    inputs,
                } = params(p)?;
                let app = self.clone();
                // ENG-028/AK1: eine Container-Variante lädt das Image als Download-Auftrag
                let handle = tokio::runtime::Handle::current();
                let (k, v, ver, inp) = (
                    kind.clone(),
                    variant.clone(),
                    version.clone(),
                    inputs.clone(),
                );
                let pulled = blocking(move || {
                    let _guard = handle.enter();
                    app.container_install(&k, &v, ver, inp)
                })
                .await?;
                if let Some(job) = pulled {
                    return to_value(job);
                }
                let app = self.clone();
                let values = PlanValues { version, inputs };
                // Voraussetzungsprüfung führt Programme aus: außerhalb der Ereignisschleife
                let view = blocking(move || app.start_install(&kind, &variant, values)).await?;
                to_value(view)
            }
            "engines.install.preview" => {
                let InstallParams {
                    kind,
                    variant,
                    version,
                    inputs,
                } = params(p)?;
                let app = self.clone();
                let values = PlanValues { version, inputs };
                blocking(move || {
                    app.install_preview(&kind, &variant, values)
                        .and_then(to_value)
                })
                .await
            }
            "engines.upgrade" => {
                #[derive(Deserialize)]
                struct P {
                    id: Uuid,
                    #[serde(default)]
                    version: Option<String>,
                    /// ENG-024/AK1: ausdrückliche Annahme, einen laufenden Server zu beenden
                    #[serde(default)]
                    stop_server: bool,
                }
                let P {
                    id,
                    version,
                    stop_server,
                } = params(p)?;
                if stop_server && self.server_uses(id) {
                    // erst beenden (PROC-002), dann aktualisieren; kein Neustart (AK3)
                    sup.stop().await?;
                }
                let app = self.clone();
                let handle = tokio::runtime::Handle::current();
                blocking(move || {
                    let (inst, _) = app.install(id)?;
                    // ENG-028/AK3: Container-Installationen laden das Image als Auftrag
                    if inst.container.is_some() && !inst.runtime.is_local() {
                        if app.server_uses(id) {
                            return Err(err(
                                ErrorKind::NotAllowed,
                                "Ein Server dieser Installation läuft; vor der Aktualisierung beenden",
                            ));
                        }
                        let _guard = handle.enter();
                        return app.container_upgrade(&inst, version).and_then(to_value);
                    }
                    app.start_upgrade(id, version).and_then(to_value)
                })
                .await
            }
            "engines.rollback" => {
                let IdParam { id } = params(p)?;
                let app = self.clone();
                blocking(move || app.rollback(id).and_then(to_value)).await
            }
            "engines.previous.remove" => {
                let IdParam { id } = params(p)?;
                let app = self.clone();
                blocking(move || app.remove_previous(id).and_then(to_value)).await
            }
            "engines.updates.list" => {
                let app = self.clone();
                blocking(move || {
                    app.update_infos(&UpdateState::load(&app.updates_path()))
                        .and_then(to_value)
                })
                .await
            }
            // ENG-019/AK1: Suche auf Knopfdruck
            "engines.updates.check" => {
                let app = self.clone();
                blocking(move || app.check_updates(false).and_then(to_value)).await
            }
            // ENG-019/AK4: von der Oberfläche beim Öffnen aufgerufen
            "engines.updates.auto" => {
                let app = self.clone();
                blocking(move || app.auto_updates().and_then(to_value)).await
            }
            "engines.updates.sources" => {
                let app = self.clone();
                blocking(move || app.update_sources().and_then(to_value)).await
            }
            "jobs.cancel" => {
                let sent = self
                    .inner
                    .job_cancel
                    .lock()
                    .ok()
                    .and_then(|c| c.as_ref().map(|tx| tx.send(true).is_ok()))
                    .unwrap_or(false);
                if !sent {
                    return Err(err(ErrorKind::NotAllowed, "Es läuft kein Auftrag"));
                }
                to_value(true)
            }
            "jobs.dismiss" => {
                self.inner.supervisor.job_dismiss()?;
                to_value(true)
            }
            "recipes.list" => {
                let app = self.clone();
                blocking(move || {
                    let docs: Vec<RecipeDoc> = engines::all()
                        .iter()
                        .filter_map(|a| app.recipe_doc(&a.profile().kind).ok())
                        .filter(|d| d.has_template || d.customized)
                        .collect();
                    to_value(docs)
                })
                .await
            }
            "recipes.get" => {
                let KindParam { kind } = params(p)?;
                let app = self.clone();
                blocking(move || app.recipe_doc(&kind).and_then(to_value)).await
            }
            "recipes.save" => {
                #[derive(Deserialize)]
                struct P {
                    kind: String,
                    text: String,
                }
                let P { kind, text } = params(p)?;
                let app = self.clone();
                blocking(move || app.save_recipe(&kind, &text).and_then(to_value)).await
            }
            "recipes.reset" => {
                // ENG-017/AK3: zurück auf die mitgelieferte Vorlage
                let KindParam { kind } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    match std::fs::remove_file(app.recipe_path(&kind)) {
                        Ok(()) => {}
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(e) => return Err(io(e)),
                    }
                    app.recipe_doc(&kind).and_then(to_value)
                })
                .await
            }
            "recipes.duplicate_variant" => {
                // ENG-017/AK3: Variante duplizieren, um sie anzupassen
                #[derive(Deserialize)]
                struct P {
                    kind: String,
                    variant: String,
                    id: String,
                }
                let P { kind, variant, id } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let doc = app.recipe_doc(&kind)?;
                    let mut recipe = doc
                        .recipe
                        .ok_or_else(|| bad(doc.error.unwrap_or_else(|| "kein Rezept".into())))?;
                    let mut copy = recipe
                        .variants
                        .iter()
                        .find(|v| v.id == variant)
                        .cloned()
                        .ok_or_else(|| bad(format!("Variante {variant:?} gibt es nicht")))?;
                    copy.id = id;
                    copy.title = format!("{} (Kopie)", copy.title);
                    recipe.variants.push(copy);
                    let text = toml::to_string(&recipe).map_err(io)?;
                    app.save_recipe(&kind, &text).and_then(to_value)
                })
                .await
            }
            "engines.schema" => {
                let SchemaParams { id, refresh } = params(p)?;
                let app = self.clone();
                blocking(move || app.schema(id, refresh)).await
            }
            "engines.prerequisites" => {
                let KindParam { kind } = params(p)?;
                let adapter =
                    engines::by_kind(&kind).ok_or_else(|| bad(format!("kein Adapter {kind:?}")))?;
                let recipe = self.recipe(adapter.as_ref());
                blocking(move || to_value(recipe.map(|r| check_recipe(&r)).unwrap_or_default()))
                    .await
            }

            "presets.list" => {
                let app = self.clone();
                blocking(move || {
                    let mut listing = app.presets().list();
                    // GW-003/AK6: auch Dateien ohne Modellnamen zeigen ihren
                    app.name_presets(&mut listing.presets);
                    let groups = app.group_presets(&listing.presets);
                    to_value(PresetList {
                        groups,
                        standards: app.standards(&listing.presets),
                        errors: listing.errors,
                    })
                })
                .await
            }
            "presets.save" => {
                let PresetParam { mut preset } = params(p)?;
                self.associate(&mut preset.settings);
                let app = self.clone();
                let copy = preset.clone();
                let saved = blocking(move || {
                    app.refuse_standard(preset.id, "überschreiben")?;
                    let store = app.presets();
                    let listing = store.list();
                    // GW-003/AK6: ohne Modellnamen vergibt der Dienst einen
                    let mut preset = preset;
                    app.give_name(&mut preset, &listing.presets);
                    // CMD-008/AK1: höchstens ein Standard je Modell
                    let cleared = infvr_core::gateway::defaults_to_clear(&listing.presets, &preset);
                    // GW-016/AK7, GW-017/AK4: kein Modellname gleich einem festen Namen
                    let fixed = app.fixed_conflicts_for(&app.settings(), std::slice::from_ref(&preset));
                    if !fixed.is_empty() {
                        let text: Vec<String> = fixed.iter().map(ToString::to_string).collect();
                        return Err(err(
                            ErrorKind::NotAllowed,
                            format!(
                                "Modellname schon vergeben: {}. Einen anderen Modellnamen wählen oder den festen Namen in den Einstellungen ändern.",
                                text.join("; ")
                            ),
                        ));
                    }
                    // GW-003/AK2: doppelt eingetragene Namen
                    let conflicts = app.name_conflicts_with(&listing.presets, &preset);
                    if !conflicts.is_empty() {
                        let text: Vec<String> = conflicts
                            .iter()
                            .map(|c| format!("„{}“ ({})", c.name, c.presets.join(", ")))
                            .collect();
                        return Err(err(
                            ErrorKind::NotAllowed,
                            format!(
                                "Modellname schon vergeben: {}. Namen am Modell-Endpunkt müssen eindeutig sein.",
                                text.join("; ")
                            ),
                        ));
                    }
                    for id in cleared {
                        if let Some(mut other) = listing.presets.iter().find(|p| p.id == id).cloned() {
                            other.default_for_model = false;
                            store.save(&other).map_err(io)?;
                        }
                    }
                    // CMD-009/AK4: geänderte Werte sind nicht mehr vorläufig
                    if let Some(before) = listing.presets.iter().find(|p| p.id == preset.id) {
                        preset.settle_provisional(before);
                    }
                    store.save(&preset).map_err(io).and_then(to_value)
                })
                .await;
                self.gw_invalidate();
                if saved.is_ok() {
                    // GW-018/AK7
                    self.preset_saved_guard(&copy).await;
                }
                saved
            }
            "presets.delete" => {
                let IdParam { id } = params(p)?;
                let app = self.clone();
                let deleted = blocking(move || {
                    app.refuse_standard(id, "löschen")?;
                    app.presets().delete(id).map_err(io).and_then(to_value)
                })
                .await;
                self.gw_invalidate();
                deleted
            }
            m if m.starts_with("guards.") => self.guards_command(m, p).await,
            // DL-001 bis DL-009, CMD-009 (Spec v1.10 §8.4)
            m if m.starts_with("recommendations.")
                || m.starts_with("downloads.")
                || m.starts_with("templates.") =>
            {
                self.downloads_command(m, p).await
            }
            "gateway.status" => to_value(self.gw_status()),
            // GW-016/AK1: fester Name und Ziel ohne Oberfläche (Spec v1.9 §2.5)
            "gateway.target" => to_value(self.gw_target().await),
            "gateway.set_target" => {
                #[derive(Deserialize)]
                struct P {
                    preset_id: Option<Uuid>,
                    #[serde(default)]
                    start: bool,
                }
                let P { preset_id, start } = params(p)?;
                to_value(self.gw_set_target(preset_id, start).await?)
            }
            // START-003/AK8: Testanfrage unter einem Modellnamen, mit Wechsel
            "gateway.test" => {
                #[derive(Deserialize)]
                struct P {
                    model: String,
                    prompt: String,
                    #[serde(default = "default_test_tokens")]
                    max_tokens: u32,
                }
                fn default_test_tokens() -> u32 {
                    128
                }
                let P {
                    model,
                    prompt,
                    max_tokens,
                } = params(p)?;
                to_value(self.gw_test(&model, &prompt, max_tokens).await?)
            }
            "gateway.lock" => {
                #[derive(Deserialize)]
                struct P {
                    locked: bool,
                }
                let P { locked } = params(p)?;
                to_value(self.gw_lock(locked))
            }
            "presets.check" => {
                let PresetParam { preset } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let (inst, adapter) = app.install(preset.engine_id)?;
                    let schema = app.schema_of(&inst, adapter.as_ref())?;
                    to_value(check_settings(&preset.settings, &schema))
                })
                .await
            }

            "presets.resolve" => {
                // FLAG-009/AK2: Entscheidung des Benutzers für genau einen Parameter.
                #[derive(Deserialize)]
                struct P {
                    preset: ServerPreset,
                    path: ParamPath,
                    resolution: Resolution,
                }
                let P {
                    mut preset,
                    path,
                    resolution,
                } = params(p)?;
                resolve(&mut preset.settings, &path, resolution).map_err(bad)?;
                to_value(preset)
            }
            "smoke.run" => {
                // SMK-001: nur bei bereitem Server (AK5), ein einzelner Prompt (AK4).
                #[derive(Deserialize)]
                struct P {
                    prompt: String,
                    #[serde(default = "default_max_tokens")]
                    max_tokens: u32,
                    /// GW-012/AK5: über den Modell-Endpunkt
                    #[serde(default)]
                    via_gateway: bool,
                }
                fn default_max_tokens() -> u32 {
                    128
                }
                let P {
                    prompt,
                    max_tokens,
                    via_gateway,
                } = params(p)?;
                let ServerState::Ready { endpoint_url, .. } = sup.state() else {
                    return Err(err(
                        ErrorKind::NotAllowed,
                        "Der Smoke-Test braucht einen bereiten Server",
                    ));
                };
                let (endpoint_url, model) = if via_gateway {
                    let address = self.gw_address().ok_or_else(|| {
                        err(
                            ErrorKind::NotAllowed,
                            "Der Modell-Endpunkt ist ausgeschaltet",
                        )
                    })?;
                    let model = self.gw_running_name().await.ok_or_else(|| {
                        err(
                            ErrorKind::NotAllowed,
                            "Der laufende Server stammt aus keinem gespeicherten Template und ist über den Modell-Endpunkt nicht erreichbar",
                        )
                    })?;
                    (address.trim_end_matches("/v1").to_string(), Some(model))
                } else {
                    (endpoint_url, None)
                };
                let result = infvr_adapters::smoke::run_smoke(
                    &endpoint_url,
                    model.as_deref(),
                    &prompt,
                    max_tokens,
                    std::time::Duration::from_secs(120),
                )
                .await
                .map_err(|e| err(ErrorKind::Io, e.to_string()))?;
                to_value(result)
            }
            "catalog.list" => {
                let app = self.clone();
                blocking(move || to_value(app.catalog_list(false))).await
            }
            "catalog.scan" => {
                let app = self.clone();
                blocking(move || to_value(app.catalog_list(true))).await
            }
            "catalog.scan.cancel" => to_value(self.inner.catalog.cancel_scan()),
            "catalog.probe" => {
                let PathParam { path } = params(p)?;
                let app = self.clone();
                blocking(move || to_value(app.catalog_probe(&path))).await
            }
            "catalog.add" => {
                let PathParam { path } = params(p)?;
                let app = self.clone();
                blocking(move || app.catalog_add(&path).and_then(to_value)).await
            }
            "catalog.update" => {
                #[derive(Deserialize)]
                struct P {
                    id: Uuid,
                    display_name: Option<String>,
                    #[serde(default)]
                    tags: Vec<String>,
                    note: Option<String>,
                }
                let P {
                    id,
                    display_name,
                    tags,
                    note,
                } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let clean = |s: Option<String>| {
                        s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
                    };
                    let tags: Vec<String> = tags
                        .into_iter()
                        .map(|t| t.trim().to_string())
                        .filter(|t| !t.is_empty())
                        .collect();
                    app.catalog_change_entry(id, |e| {
                        e.display_name = clean(display_name);
                        e.tags = tags;
                        e.note = clean(note);
                    })
                    .and_then(to_value)
                })
                .await
            }
            "catalog.reassign" => {
                #[derive(Deserialize)]
                struct P {
                    id: Uuid,
                    path: String,
                    #[serde(default)]
                    confirm: bool,
                }
                let P { id, path, confirm } = params(p)?;
                let app = self.clone();
                blocking(move || app.catalog_reassign(id, &path, confirm).and_then(to_value)).await
            }
            "catalog.remove" => {
                #[derive(Deserialize)]
                struct P {
                    id: Uuid,
                    #[serde(default)]
                    confirm: bool,
                }
                let P { id, confirm } = params(p)?;
                let app = self.clone();
                blocking(move || app.catalog_remove(id, confirm).and_then(to_value)).await
            }
            "catalog.hide" | "catalog.unhide" => {
                let IdParam { id } = params(p)?;
                let hide = method == "catalog.hide";
                let app = self.clone();
                blocking(move || app.catalog_hide(id, hide).and_then(to_value)).await
            }
            "catalog.sources.add" => {
                #[derive(Deserialize)]
                struct P {
                    path: String,
                    max_depth: Option<u8>,
                }
                let P { path, max_depth } = params(p)?;
                let app = self.clone();
                blocking(move || app.catalog_add_source(&path, max_depth).and_then(to_value)).await
            }
            "catalog.sources.remove" => {
                let IdParam { id } = params(p)?;
                let app = self.clone();
                blocking(move || app.catalog_remove_source(id).and_then(to_value)).await
            }
            "catalog.sources.enable" => {
                #[derive(Deserialize)]
                struct P {
                    id: Uuid,
                    enabled: bool,
                }
                let P { id, enabled } = params(p)?;
                let app = self.clone();
                blocking(move || app.catalog_enable_source(id, enabled).and_then(to_value)).await
            }
            "catalog.estimate" => {
                // MDL-017: Schätzung für einen Eintrag mit den Standardwerten einer Engine
                #[derive(Deserialize)]
                struct P {
                    id: Uuid,
                    engine_id: Uuid,
                }
                let P { id, engine_id } = params(p)?;
                let app = self.clone();
                blocking(move || to_value(app.catalog_estimate(id, engine_id))).await
            }
            "folders.get" => {
                let app = self.clone();
                blocking(move || to_value(app.folders())).await
            }
            "folders.check" => {
                // MDL-018/AK1: `create` legt den Ordner auf ausdrücklichen Klick an
                #[derive(Deserialize)]
                struct P {
                    path: String,
                    #[serde(default)]
                    create: bool,
                }
                let P { path, create } = params(p)?;
                let app = self.clone();
                blocking(move || app.check_folder(&path, create).and_then(to_value)).await
            }
            "fs.browse" => {
                #[derive(Deserialize)]
                struct P {
                    path: Option<String>,
                }
                let P { path } = params(p)?;
                let dir = path
                    .filter(|p| !p.trim().is_empty())
                    .map(PathBuf::from)
                    .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
                    .unwrap_or_else(|| PathBuf::from("/"));
                blocking(move || {
                    infvr_adapters::catalog::browse(&dir)
                        .map_err(|e| bad(format!("{}: {e}", dir.display())))
                        .and_then(to_value)
                })
                .await
            }
            // UI-008/AK4: Durchsatz aus dem Zähler, den der Adapter nennt
            "server.throughput" => to_value(self.throughput().await),
            // UI-008/AK6: effektive Kontextlänge aus dem Endpunkt, den der Adapter nennt
            "server.context" => to_value(self.context().await),
            // UI-013/AK7: Höchstbelegung des KV-Caches aus den Kennzahlen, die der Adapter nennt
            "server.kv_cache" => to_value(self.kv_cache().await),
            // PROC-015/AK2: Speicherverbrauch (InfVR vs. Engine) und geladene/verwaltete Dateien
            "server.inspect" => {
                let app = self.clone();
                blocking(move || to_value(app.server_inspect())).await
            }
            "telemetry.read" => {
                let app = self.clone();
                blocking(move || to_value(app.telemetry())).await
            }
            "vram.estimate" => {
                let PresetParam { preset } = params(p)?;
                let app = self.clone();
                blocking(move || to_value(app.vram_estimate(&preset))).await
            }
            "presets.export" => {
                // CMD-006, CMD-007: ohne geheime Werte, mit Hinweisen.
                #[derive(Deserialize)]
                struct P {
                    preset: ServerPreset,
                    kind: ExportKind,
                }
                let P { preset, kind } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let (plan, _, _) = app.plan(&preset, Reveal::Mask, None)?;
                    let config_path = app.config_path();
                    let export = match kind {
                        ExportKind::ShellScript => export_shell(&preset.name, &plan, &config_path),
                        ExportKind::SystemdUnit => {
                            export_systemd(&preset.name, &plan, &config_path)
                        }
                        ExportKind::EngineConfig => {
                            let (inst, adapter) = app.install(preset.engine_id)?;
                            let schema = app.schema_of(&inst, adapter.as_ref())?;
                            let key = adapter.profile().config_export.ok_or_else(|| {
                                bad("diese Engine liest keine Konfigurationsdatei im Stil --config")
                            })?;
                            export_engine_config(
                                &preset.name,
                                &preset.settings,
                                &schema,
                                Some(&key),
                            )
                            .map_err(bad)?
                        }
                    };
                    to_value(export)
                })
                .await
            }
            "secrets.list" => {
                // Namen und ob ein Wert hinterlegt ist; Werte verlassen den Dienst nicht.
                let app = self.clone();
                blocking(move || {
                    let secrets = &app.inner.secrets;
                    // dazu, was von außen mitgegeben wurde (DIST-014/AK3)
                    let mut names = app.secret_names();
                    names.extend(secrets.external_names());
                    if secrets.external(HF_TOKEN_SECRET) {
                        names.push(HF_TOKEN_SECRET.into());
                    }
                    names.retain(|n| valid_secret_name(n));
                    names.sort();
                    names.dedup();
                    let list: Vec<SecretInfo> = names
                        .into_iter()
                        .map(|name| SecretInfo {
                            stored: matches!(secrets.get(&name), Ok(Some(_))),
                            external: secrets.external(&name),
                            name,
                        })
                        .collect();
                    to_value(SecretList {
                        store: secrets.describe().to_string(),
                        persistent: secrets.persistent(),
                        secrets: list,
                    })
                })
                .await
            }
            "secrets.set" => {
                #[derive(Deserialize)]
                struct P {
                    name: String,
                    value: String,
                }
                let P { name, value } = params(p)?;
                if !valid_secret_name(&name) {
                    return Err(bad(format!(
                        "Name {name:?}: nur Kleinbuchstaben, Ziffern, _ und -"
                    )));
                }
                let app = self.clone();
                blocking(move || {
                    // MDL-002/AK4: ohne Schlüsselbund kein Ersatz im Klartext.
                    app.inner
                        .secrets
                        .set(&name, &value)
                        .map_err(|e| err(ErrorKind::NotAllowed, e.to_string()))?;
                    let mut names = app.secret_names();
                    names.push(name);
                    app.write_secret_names(names)?;
                    Ok(Value::Null)
                })
                .await
            }
            "secrets.delete" => {
                #[derive(Deserialize)]
                struct P {
                    name: String,
                }
                let P { name } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    app.inner
                        .secrets
                        .delete(&name)
                        .map_err(|e| err(ErrorKind::NotAllowed, e.to_string()))?;
                    let names = app
                        .secret_names()
                        .into_iter()
                        .filter(|n| *n != name)
                        .collect();
                    app.write_secret_names(names)?;
                    Ok(Value::Null)
                })
                .await
            }
            "command.preview" => {
                #[derive(Deserialize)]
                struct P {
                    preset: ServerPreset,
                    /// FLAG-011/AK2: echte Werte nur auf ausdrückliche Aktion
                    #[serde(default)]
                    reveal: bool,
                }
                let P { preset, reveal } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let mode = if reveal { Reveal::Real } else { Reveal::Mask };
                    let (plan, _, _) = app.plan(&preset, mode, None)?;
                    to_value(Preview {
                        line: plan.command.to_shell_line(),
                        segments: plan.command.segments,
                        config_file: plan.config_file,
                        endpoint_url: plan.endpoint_url,
                    })
                })
                .await
            }
            "command.parse" => {
                let ParseParams { engine_id, line } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let (inst, adapter) = app.install(engine_id)?;
                    let schema = app.schema_of(&inst, adapter.as_ref())?;
                    let profile = adapter.profile();
                    let Delivery::Cli {
                        model,
                        separate_values,
                    } = profile.delivery
                    else {
                        return Err(bad("diese Engine wird per Konfigurationsdatei gesteuert"));
                    };
                    let layout = CliLayout {
                        launcher: std::iter::once(inst.program.clone())
                            .chain(profile.launcher_args)
                            .collect(),
                        model,
                        separate_values,
                    };
                    parse_cli(&line, &schema, &layout)
                        .map_err(bad)
                        .and_then(to_value)
                })
                .await
            }

            // FLAG-010/AK5: Text der Konfigurationsdatei zurück in die Werte
            "config.parse" => {
                // Mit `settings` (den bisherigen Einstellungen) bleibt alles außer den Werten,
                // und geheime Verweise, deren Vorschau unverändert ist, bleiben Verweise.
                #[derive(Deserialize)]
                struct P {
                    engine_id: Uuid,
                    text: String,
                    #[serde(default)]
                    settings: Option<LaunchSettings>,
                }
                let P {
                    engine_id,
                    text,
                    settings,
                } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let (inst, adapter) = app.install(engine_id)?;
                    let profile = adapter.profile();
                    if !matches!(profile.delivery, Delivery::ConfigFile { .. }) {
                        return Err(bad("diese Engine wird über die Kommandozeile gesteuert"));
                    }
                    let schema = app.schema_of(&inst, adapter.as_ref())?;
                    let mut parsed = parse_config_yaml(&text, &schema).map_err(bad)?;
                    let Some(original) = settings else {
                        return to_value(parsed);
                    };
                    restore_secret_refs(&mut parsed, &original, &profile.secret_env_params);
                    to_value(LaunchSettings {
                        values: parsed.values,
                        ..original
                    })
                })
                .await
            }

            "server.start" => {
                let PresetParam { preset } = params(p)?;
                self.start_preset(preset).await
            }
            "server.restart" => {
                // PROC-006/AK2: beenden gemäß PROC-002, danach starten gemäß PROC-001.
                let preset = match serde_json::from_value::<PresetParam>(p) {
                    Ok(PresetParam { preset }) => preset,
                    Err(_) => self
                        .inner
                        .last_preset
                        .lock()
                        .ok()
                        .and_then(|l| l.clone())
                        .ok_or_else(|| bad("kein Template für den Neustart"))?,
                };
                if sup.state().has_process() {
                    sup.stop().await?;
                }
                self.start_preset(preset).await
            }

            "system.check" => {
                let app = self.clone();
                blocking(move || to_value(app.system_check())).await
            }
            "setup.engines" => {
                let app = self.clone();
                blocking(move || to_value(app.setup_engines())).await
            }
            "system.info" => {
                let app = self.clone();
                blocking(move || to_value(app.system_info())).await
            }
            "system.fix" => {
                let FixParams { engine, prereq } = params(p)?;
                let app = self.clone();
                blocking(move || to_value(app.system_fix(&engine, &prereq)?)).await
            }

            "settings.get" => to_value(self.settings_response()),
            "settings.set" | "settings.reset" => {
                let SettingParams { key, value } = params(p)?;
                let setting = Setting::from_key(&key)
                    .ok_or_else(|| bad(format!("unbekannte Einstellung {key:?}")))?;
                let apply = |s: &mut AppSettings| -> Result<(), RemoteError> {
                    if method == "settings.set" {
                        s.set(setting, &value).map_err(bad)
                    } else {
                        s.reset(setting);
                        Ok(())
                    }
                };
                // GW-016/AK7, GW-017/AK4: feste Namen nicht gleich Modellnamen von Presets
                if matches!(
                    setting,
                    Setting::GatewayFixedName | Setting::GatewayActiveName
                ) {
                    let mut candidate = self.settings();
                    apply(&mut candidate)?;
                    let app = self.clone();
                    let conflicts = blocking(move || {
                        Ok(app.fixed_conflicts_for(&candidate, &app.presets().list().presets))
                    })
                    .await?;
                    if !conflicts.is_empty() {
                        let text: Vec<String> = conflicts.iter().map(ToString::to_string).collect();
                        return Err(err(
                            ErrorKind::NotAllowed,
                            format!(
                                "{}. Einen anderen festen Namen wählen oder den Modellnamen im Template ändern.",
                                text.join("; ")
                            ),
                        ));
                    }
                }
                // CMD-005/AK5: Die Presets ziehen mit um. Gelöscht wird am alten Ort erst, wenn
                // die Einstellung gespeichert ist.
                let obsolete = if setting == Setting::TemplateDir {
                    let mut candidate = self.settings();
                    apply(&mut candidate)?;
                    let app = self.clone();
                    blocking(move || app.copy_templates(&candidate)).await?
                } else {
                    Vec::new()
                };
                let updated = {
                    let mut guard = self.inner.settings.lock().map_err(io)?;
                    let mut next = guard.clone();
                    apply(&mut next)?;
                    *guard = next.clone();
                    next
                };
                // RES-006/AK3: gilt sofort; eine kleinere Zeilenzahl verwirft die ältesten Zeilen.
                sup.set_ring_capacity(usize::try_from(updated.ring_lines).unwrap_or(usize::MAX));
                let text = updated.to_toml().map_err(io)?;
                write_atomic(
                    &self.inner.dirs.config.join("settings.toml"),
                    text.as_bytes(),
                )
                .map_err(io)?;
                for file in obsolete {
                    let _ = std::fs::remove_file(file);
                }
                if setting == Setting::TemplateDir {
                    self.gw_invalidate();
                }
                if key.starts_with("gateway_") {
                    // GW-010/AK3: Start mit der Anmeldung nur im Desktop-Paket
                    if setting == Setting::GatewayAutostart && self.mode() == RunMode::Desktop {
                        let app = self.clone();
                        let on = updated.gateway_autostart;
                        blocking(move || app.apply_autostart(on)).await?;
                    }
                    self.apply_gateway().await;
                }
                if setting == Setting::AnalyticsRetentionDays {
                    self.analytics_apply_retention(updated.analytics_retention_days);
                }
                to_value(self.settings_response())
            }

            m if m.starts_with("analytics.") => self.analytics_command(m, p).await,

            other => Err(bad(format!("unbekannte Methode {other:?}"))),
        }
    }

    /// Arbeitsspeicher des InfVR-Dienstes und des laufenden Engine-Prozesses sowie
    /// alle geladenen und von InfVR verwalteten Dateien (`PROC-015/AK2`).
    fn server_inspect(&self) -> ServerInspection {
        use std::collections::BTreeMap;

        let own_pid = std::process::id();
        let infvr_process =
            infvr_adapters::proc_inspect::inspect_process(own_pid).unwrap_or(ProcessMemory {
                pid: own_pid,
                name: "infvr-server".into(),
                process_count: 1,
                ..Default::default()
            });

        let snap = self.inner.supervisor.snapshot();
        let engine_pid = match snap.state {
            ServerState::Downloading { pid, .. }
            | ServerState::Starting { pid, .. }
            | ServerState::Ready { pid, .. }
            | ServerState::Stopping { pid, .. } => Some(pid),
            ServerState::Idle | ServerState::Inspecting | ServerState::Crashed { .. } => None,
        };

        let (engine_process, proc_files) = match engine_pid {
            Some(pid) => infvr_adapters::proc_inspect::inspect_process_group(pid),
            None => (None, Vec::new()),
        };

        let mut by_path: BTreeMap<String, LoadedFile> = BTreeMap::new();
        for f in proc_files {
            by_path.insert(f.path.clone(), f);
        }

        if let Some(run) = &snap.run {
            if let Some(settings) = &run.settings {
                if let Some(model) = settings.model_ref.as_deref() {
                    let p = Path::new(model);
                    if p.is_absolute() && p.exists() {
                        by_path.entry(model.to_string()).or_insert_with(|| {
                            infvr_adapters::proc_inspect::file_info(
                                p,
                                LoadedFileKind::Model,
                                "Modell-Datei (Template)",
                            )
                        });
                    }
                }
                for val in settings.values.values() {
                    if let Some(s) = val.as_str() {
                        let p = Path::new(s);
                        if p.is_absolute() && p.is_file() {
                            let lower = s.to_ascii_lowercase();
                            let (kind, source) =
                                if lower.ends_with(".jinja") || lower.ends_with(".jinja2") {
                                    (LoadedFileKind::Template, "Chat-Vorlage (Template)")
                                } else if lower.ends_with(".rad")
                                    || lower.ends_with(".gguf")
                                    || lower.ends_with(".safetensors")
                                {
                                    (LoadedFileKind::Model, "Modell-Datei (Parameter)")
                                } else {
                                    continue;
                                };
                            by_path.entry(s.to_string()).or_insert_with(|| {
                                infvr_adapters::proc_inspect::file_info(p, kind, source)
                            });
                        }
                    }
                }
            }
            if run.config_file.is_some() {
                let cfg = PathBuf::from(self.config_path());
                if cfg.is_file() {
                    let key = cfg.display().to_string();
                    by_path.entry(key).or_insert_with(|| {
                        infvr_adapters::proc_inspect::file_info(
                            &cfg,
                            LoadedFileKind::Config,
                            "Erzeugte Engine-Konfiguration",
                        )
                    });
                }
            }
            if let Some(log) = &run.session_log {
                let p = Path::new(log);
                if p.is_file() {
                    by_path.entry(log.clone()).or_insert_with(|| {
                        infvr_adapters::proc_inspect::file_info(
                            p,
                            LoadedFileKind::Log,
                            "Sitzungsprotokoll",
                        )
                    });
                }
            }
        }

        // Von InfVR selbst verwaltete Dateien
        let settings_file = self.inner.dirs.config.join("settings.toml");
        if settings_file.is_file() {
            by_path
                .entry(settings_file.display().to_string())
                .or_insert_with(|| {
                    infvr_adapters::proc_inspect::file_info(
                        &settings_file,
                        LoadedFileKind::Config,
                        "InfVR-Einstellungen",
                    )
                });
        }
        let analytics_file = self.analytics_path();
        if analytics_file.is_file() {
            by_path
                .entry(analytics_file.display().to_string())
                .or_insert_with(|| {
                    infvr_adapters::proc_inspect::file_info(
                        &analytics_file,
                        LoadedFileKind::Data,
                        "InfVR-Statistik (lokal)",
                    )
                });
        }

        let mut files: Vec<LoadedFile> = by_path.into_values().collect();
        files.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.path.cmp(&b.path)));

        let explanation = explain_memory(&infvr_process, engine_process.as_ref());
        ServerInspection {
            infvr_process,
            engine_process,
            files,
            explanation,
        }
    }

    fn register(
        &self,
        program: &str,
        name: &str,
        kind: Option<&str>,
    ) -> Result<Value, RemoteError> {
        let candidates: Vec<Box<dyn EngineAdapter>> = match kind {
            Some(k) => engines::by_kind(k).into_iter().collect(),
            None => engines::all(),
        };
        let mut causes = Vec::new();
        for adapter in candidates {
            match self
                .installations()
                .register(adapter.as_ref(), Path::new(program), name)
            {
                Ok(inst) => {
                    // ENG-015/AK1: Voraussetzungsprüfung als Teil der Registrierung.
                    let prerequisites = self
                        .recipe(adapter.as_ref())
                        .map(|r| check_recipe(&r))
                        .unwrap_or_default();
                    return to_value(RegisterResponse {
                        installation: inst,
                        prerequisites,
                        notice: None,
                    });
                }
                Err(e) => causes.push(format!("{}: {e}", adapter.profile().title)),
            }
        }
        Err(err(
            ErrorKind::BadRequest,
            format!("nicht eingetragen – {}", causes.join("; ")),
        ))
    }

    fn schema(&self, id: Uuid, refresh: bool) -> Result<Value, RemoteError> {
        let (mut inst, adapter) = self.install(id)?;
        let fallback = self.recipe_fallback(&inst, adapter.as_ref());
        // ENG-033: das Image kann auf einem anderen Endpunkt der Laufzeit liegen
        let context = self.image_endpoint(&inst);
        let outcome = self
            .cache()
            .get_with(
                adapter.as_ref(),
                &inst,
                refresh,
                fallback,
                context.as_deref(),
            )
            .map_err(io)?;
        if outcome.version != inst.detected_version || outcome.fingerprint != inst.fingerprint {
            inst.detected_version = outcome.version.clone();
            inst.fingerprint = outcome.fingerprint.clone();
            let _ = self.installations().update(&inst);
        }
        let path = self.overlay_path(adapter.as_ref());
        let grouping = if path.exists() {
            group_with_file(&outcome.schema, &path)
        } else {
            let overlay = adapter
                .default_overlay()
                .and_then(|t| infvr_core::overlay::Overlay::from_toml(t).ok());
            group(&outcome.schema, overlay.as_ref())
        };
        to_value(SchemaResponse {
            schema: outcome.schema,
            from_cache: outcome.from_cache,
            version: outcome.version,
            changes: outcome.changes,
            grouping,
            own_model_switching: adapter.profile().own_model_switching,
        })
    }
}

impl App {
    fn settings_response(&self) -> SettingsResponse {
        let settings = self.settings();
        let estimate = settings.estimate();
        SettingsResponse {
            describe_ring: estimate.describe_ring(),
            estimate,
            settings,
            analytics_storage_bytes: self.analytics_storage_bytes(),
        }
    }
}

/// Angegebene lokale Pfade, die nicht existieren (PROC-007/AK3): Warnung, kein Abbruch.
fn missing_paths(preset: &ServerPreset) -> Vec<String> {
    let looks_local = |s: &str| s.starts_with('/') || s.starts_with("./") || s.starts_with("~/");
    let mut candidates: Vec<String> = preset.settings.model_ref.iter().cloned().collect();
    candidates.extend(
        preset
            .settings
            .values
            .values()
            .filter_map(|v| v.as_str().map(str::to_string)),
    );
    candidates
        .into_iter()
        .filter(|c| looks_local(c) && !Path::new(c).exists())
        .map(|c| format!("Pfad existiert nicht: {c}"))
        .collect()
}

/// Liegt `dir` echt unterhalb von `root`? Verglichen werden die aufgelösten Pfade, damit
/// weder `..` noch ein Verweis aus dem Verzeichnis der Engines herausführt. Was sich nicht
/// auflösen lässt, gilt als außerhalb.
fn strictly_inside(root: &Path, dir: &Path) -> bool {
    match (std::fs::canonicalize(root), std::fs::canonicalize(dir)) {
        (Ok(root), Ok(dir)) => dir.starts_with(&root) && dir != root,
        _ => false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod engine_dir_tests {
    use super::*;

    /// ENG-014: Entfernt wird nur, was wirklich im Verzeichnis der Engines liegt.
    #[test]
    fn eng_014_entfernen_nur_im_verzeichnis_der_engines() {
        let base = std::env::temp_dir().join(format!("infvr-rm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("engines");
        let inner = root.join("vllm-1");
        let outside = base.join("fremd");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        assert!(strictly_inside(&root, &inner));
        assert!(!strictly_inside(&root, &root));
        assert!(!strictly_inside(&root, &root.join("..").join("fremd")));
        assert!(!strictly_inside(&root, &root.join("vllm-1/../..")));
        assert!(!strictly_inside(&root, &root.join("gibt-es-nicht")));
        std::os::unix::fs::symlink(&outside, root.join("verweis")).unwrap();
        assert!(!strictly_inside(&root, &root.join("verweis")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
