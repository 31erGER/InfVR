//! Anwendungslogik hinter beiden Kanälen (DEV-002/AK1): Unix-Socket der ausgelieferten App
//! und HTTP/WebSocket des Entwicklungsservers rufen dieselbe [`App::dispatch`] auf.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use deck_adapters::engines::{self, EngineAdapter};
use deck_adapters::files::{DataDirs, write_atomic};
use deck_adapters::overlay_file::group_with_file;
use deck_adapters::prereq_check::check_recipe;
use deck_adapters::preset_store::PresetStore;
use deck_adapters::registry::InstallationStore;
use deck_adapters::schema_cache::SchemaCache;
use deck_adapters::secrets::{KeyringStore, SecretStore};
use deck_adapters::telemetry::{SystemSource, TelemetrySource};
use deck_core::app_settings::{AppSettings, Setting};
use deck_core::cmdline::{CliLayout, parse_cli};
use deck_core::engine::{Delivery, EngineInstallation, LaunchPlan, plan_launch};
use deck_core::export::{ExportKind, export_engine_config, export_shell, export_systemd};
use deck_core::migration::{Resolution, check_settings, resolve};
use deck_core::overlay::group;
use deck_core::prereq::Recipe;
use deck_core::preset::{ServerPreset, group_by_model};
use deck_core::schema::ParamSchema;
use deck_core::secrets::{
    mask_placeholder, referenced_secrets, resolve_secrets, valid_secret_name,
};
use deck_core::settings::{LaunchSettings, ParamPath};
use deck_core::state::ServerState;
use deck_core::telemetry::{Telemetry, Throttle};
use deck_core::vram::{GpuBudget, ModelArch, estimate};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::paths::Paths;
use crate::protocol::{
    ConfigFileSpec, ErrorKind, LaunchRequest, Precheck, PresetGroup, PresetList, Preview,
    RegisterResponse, RemoteError, SchemaResponse, SecretInfo, SecretList, SessionLogSpec,
    SettingsResponse, StartResponse, VramResponse,
};
use crate::supervisor::Supervisor;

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
    /// Ablage geheimer Werte (MDL-002); Werte stehen nie in Dateien des Produkts.
    secrets: Box<dyn SecretStore>,
    /// GPU-Telemetrie, nur auf Anfrage der Oberfläche (RES-003/AK7)
    telemetry: Mutex<TelemetryState>,
    started: std::time::Instant,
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

#[derive(Deserialize)]
struct IdParam {
    id: Uuid,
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
        App {
            inner: Arc::new(AppInner {
                dirs,
                paths,
                supervisor,
                settings: Mutex::new(settings),
                last_preset: Mutex::new(None),
                secrets,
                telemetry: Mutex::new(TelemetryState {
                    source: Box::new(SystemSource::detect()),
                    throttle: Throttle::new(TELEMETRY_INTERVAL_MS),
                    samples: 0,
                    last: None,
                }),
                started: std::time::Instant::now(),
            }),
        }
    }

    /// Ersetzt die Quelle der Telemetrie (z. B. simuliert, RES-003/AK6).
    pub fn set_telemetry_source(&self, source: Box<dyn TelemetrySource>) {
        if let Ok(mut t) = self.inner.telemetry.lock() {
            t.source = source;
            t.last = None;
        }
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
        let hub = deck_adapters::models::hf_hub_cache_dir(&|k| std::env::var(k).ok());
        let Some(dir) = deck_adapters::models::model_dir(&model, hub.as_deref()) else {
            return none(format!(
                "Konfiguration von {model} nicht gefunden (lokaler Ordner oder Hugging-Face-Cache)"
            ));
        };
        let Some(config) = deck_adapters::models::read_model_config(&dir) else {
            return none(format!(
                "config.json in {} fehlt oder ist unlesbar",
                dir.display()
            ));
        };
        let arch = match ModelArch::from_config(&config) {
            Ok(a) => a,
            Err(reason) => return none(reason),
        };
        let checkpoint = deck_adapters::models::checkpoint_bytes(&dir);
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

    pub fn supervisor(&self) -> &Supervisor {
        &self.inner.supervisor
    }

    fn settings(&self) -> AppSettings {
        self.inner
            .settings
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    fn installations(&self) -> InstallationStore {
        InstallationStore::new(self.inner.dirs.installations())
    }

    fn presets(&self) -> PresetStore {
        PresetStore::new(self.inner.dirs.presets())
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
            .ok_or_else(|| bad(format!("Installation {id} ist nicht registriert")))?;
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
        self.cache()
            .get(adapter, inst, false)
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
        // MDL-002/AK2: ein hinterlegtes Zugangstoken erhält jeder Start als HF_TOKEN.
        if !settings.env.contains_key("HF_TOKEN")
            && !settings.secret_env.contains_key("HF_TOKEN")
            && self.secret_names().iter().any(|n| n == HF_TOKEN_SECRET)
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
    ) -> Result<(LaunchPlan, Vec<String>, ParamSchema), RemoteError> {
        let (inst, adapter) = self.install(preset.engine_id)?;
        let schema = self.schema_of(&inst, adapter.as_ref())?;
        let profile = adapter.profile();
        let config_path =
            matches!(profile.delivery, Delivery::ConfigFile { .. }).then(|| self.config_path());
        let (settings, secret_values) = self.resolved(&preset.settings, reveal)?;
        let plan = plan_launch(
            &settings,
            &schema,
            &inst,
            &profile,
            config_path.as_deref(),
            self.settings().stop_grace_ms,
        )
        .map_err(bad)?;
        Ok((plan, secret_values, schema))
    }

    /// Startet ein Preset (CMD-003/AK2). Abweichungen vom Schema verhindern den Start
    /// (FLAG-009/AK4); ein belegter Port ebenso (PROC-007/AK2).
    async fn start_preset(&self, preset: ServerPreset) -> Result<Value, RemoteError> {
        let app = self.clone();
        let p = preset.clone();
        let (plan, check_args, display, mask) = blocking(move || {
            let (inst, adapter) = app.install(p.engine_id)?;
            let schema = app.schema_of(&inst, adapter.as_ref())?;
            let deviations = check_settings(&p.settings, &schema);
            if !deviations.is_empty() {
                return Err(err(
                    ErrorKind::NotAllowed,
                    format!(
                        "Preset passt nicht zum Schema der Engine ({} Abweichungen); erst entscheiden",
                        deviations.len()
                    ),
                ));
            }
            let check_args = adapter.profile().check_args;
            let (display, _, _) = app.plan(&p, Reveal::Mask)?;
            let (plan, mask, _) = app.plan(&p, Reveal::Real)?;
            Ok((plan, check_args, display, mask))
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
        let warnings = missing_paths(&preset);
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
            }),
            display: Some(display.command),
            mask,
        };
        let state = self.inner.supervisor.start(req).await?;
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
                    app.installations()
                        .remove(id)
                        .map_err(io)
                        .and_then(to_value)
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
                    let listing = app.presets().list();
                    let groups = group_by_model(&listing.presets)
                        .into_iter()
                        .map(|(model, ps)| PresetGroup {
                            model,
                            presets: ps.into_iter().cloned().collect(),
                        })
                        .collect();
                    to_value(PresetList {
                        groups,
                        errors: listing.errors,
                    })
                })
                .await
            }
            "presets.save" => {
                let PresetParam { preset } = params(p)?;
                let app = self.clone();
                blocking(move || app.presets().save(&preset).map_err(io).and_then(to_value)).await
            }
            "presets.delete" => {
                let IdParam { id } = params(p)?;
                let app = self.clone();
                blocking(move || app.presets().delete(id).map_err(io).and_then(to_value)).await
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
                }
                fn default_max_tokens() -> u32 {
                    128
                }
                let P { prompt, max_tokens } = params(p)?;
                let ServerState::Ready { endpoint_url, .. } = sup.state() else {
                    return Err(err(
                        ErrorKind::NotAllowed,
                        "Der Smoke-Test braucht einen bereiten Server",
                    ));
                };
                let result = deck_adapters::smoke::run_smoke(
                    &endpoint_url,
                    &prompt,
                    max_tokens,
                    std::time::Duration::from_secs(120),
                )
                .await
                .map_err(|e| err(ErrorKind::Io, e.to_string()))?;
                to_value(result)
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
            "models.list" => {
                // MDL-001: allein aus dem Dateisystem, ohne Netzverbindung (AK3).
                blocking(|| {
                    to_value(deck_adapters::models::list_models(&engines::all(), &|k| {
                        std::env::var(k).ok()
                    }))
                })
                .await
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
                    let (plan, _, _) = app.plan(&preset, Reveal::Mask)?;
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
                    let names = app.secret_names();
                    let list: Vec<SecretInfo> = names
                        .into_iter()
                        .map(|name| {
                            let stored = matches!(app.inner.secrets.get(&name), Ok(Some(_)));
                            SecretInfo { name, stored }
                        })
                        .collect();
                    to_value(SecretList {
                        store: app.inner.secrets.describe().to_string(),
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
                    let (plan, _, _) = app.plan(&preset, mode)?;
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
                    let Delivery::Cli { model } = profile.delivery else {
                        return Err(bad("diese Engine wird per Konfigurationsdatei gesteuert"));
                    };
                    let layout = CliLayout {
                        launcher: std::iter::once(inst.program.clone())
                            .chain(profile.launcher_args)
                            .collect(),
                        model,
                    };
                    parse_cli(&line, &schema, &layout)
                        .map_err(bad)
                        .and_then(to_value)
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
                        .ok_or_else(|| bad("kein Preset für den Neustart"))?,
                };
                if sup.state().has_process() {
                    sup.stop().await?;
                }
                self.start_preset(preset).await
            }

            "settings.get" => to_value(settings_response(self.settings())),
            "settings.set" | "settings.reset" => {
                let SettingParams { key, value } = params(p)?;
                let setting = Setting::from_key(&key)
                    .ok_or_else(|| bad(format!("unbekannte Einstellung {key:?}")))?;
                let updated = {
                    let mut guard = self.inner.settings.lock().map_err(io)?;
                    let mut next = guard.clone();
                    if method == "settings.set" {
                        next.set(setting, &value).map_err(bad)?;
                    } else {
                        next.reset(setting);
                    }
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
                to_value(settings_response(updated))
            }

            other => Err(bad(format!("unbekannte Methode {other:?}"))),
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
                    });
                }
                Err(e) => causes.push(format!("{}: {e}", adapter.profile().title)),
            }
        }
        Err(err(
            ErrorKind::BadRequest,
            format!("nicht registriert – {}", causes.join("; ")),
        ))
    }

    fn schema(&self, id: Uuid, refresh: bool) -> Result<Value, RemoteError> {
        let (mut inst, adapter) = self.install(id)?;
        let outcome = self
            .cache()
            .get(adapter.as_ref(), &inst, refresh)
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
                .and_then(|t| deck_core::overlay::Overlay::from_toml(t).ok());
            group(&outcome.schema, overlay.as_ref())
        };
        to_value(SchemaResponse {
            schema: outcome.schema,
            from_cache: outcome.from_cache,
            version: outcome.version,
            changes: outcome.changes,
            grouping,
        })
    }
}

fn settings_response(settings: AppSettings) -> SettingsResponse {
    let estimate = settings.estimate();
    SettingsResponse {
        describe_ring: estimate.describe_ring(),
        estimate,
        settings,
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
