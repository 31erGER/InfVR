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
use deck_core::app_settings::{AppSettings, Setting};
use deck_core::cmdline::{CliLayout, parse_cli};
use deck_core::engine::{Delivery, EngineInstallation, LaunchPlan, plan_launch};
use deck_core::migration::{Resolution, check_settings, resolve};
use deck_core::overlay::group;
use deck_core::prereq::Recipe;
use deck_core::preset::{ServerPreset, group_by_model};
use deck_core::schema::ParamSchema;
use deck_core::settings::ParamPath;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::paths::Paths;
use crate::protocol::{
    ConfigFileSpec, ErrorKind, LaunchRequest, Precheck, PresetGroup, PresetList, Preview,
    RegisterResponse, RemoteError, SchemaResponse, SessionLogSpec, SettingsResponse, StartResponse,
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
}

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
            }),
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

    fn plan(
        &self,
        preset: &ServerPreset,
    ) -> Result<(LaunchPlan, EngineInstallation, ParamSchema), RemoteError> {
        let (inst, adapter) = self.install(preset.engine_id)?;
        let schema = self.schema_of(&inst, adapter.as_ref())?;
        let profile = adapter.profile();
        let config_path =
            matches!(profile.delivery, Delivery::ConfigFile { .. }).then(|| self.config_path());
        let plan = plan_launch(
            &preset.settings,
            &schema,
            &inst,
            &profile,
            config_path.as_deref(),
            self.settings().stop_grace_ms,
        )
        .map_err(bad)?;
        Ok((plan, inst, schema))
    }

    /// Startet ein Preset (CMD-003/AK2). Abweichungen vom Schema verhindern den Start
    /// (FLAG-009/AK4); ein belegter Port ebenso (PROC-007/AK2).
    async fn start_preset(&self, preset: ServerPreset) -> Result<Value, RemoteError> {
        let app = self.clone();
        let p = preset.clone();
        let (plan, check_args) = blocking(move || {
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
            app.plan(&p).map(|(plan, _, _)| (plan, check_args))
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
            "command.preview" => {
                let PresetParam { preset } = params(p)?;
                let app = self.clone();
                blocking(move || {
                    let (plan, _, _) = app.plan(&preset)?;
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
