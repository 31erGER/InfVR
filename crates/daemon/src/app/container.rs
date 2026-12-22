//! Engines im Container im Dienst (ENG-025 bis ENG-028, Spec v1.10 §2): Startplan aus Rezept
//! und Preset, Prüfung vor dem Start, Registrieren eines Images und Reste früherer Läufe.
//!
//! Gesteuert wird nur über das Kommandozeilenprogramm der Laufzeit (E-009); das Produkt
//! installiert und ändert die Laufzeit nie (ENG-025/AK8).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use infvr_adapters::container::CliRuntime;
use infvr_adapters::engines::{self, EngineAdapter};
use infvr_adapters::runner::InImage;
use infvr_core::container::{
    ContainerFacts, ContainerInstall, ContainerRuntime, ContainerSpec, Runtime, RuntimeEndpoint,
    container_name, devices, fallback_endpoints, gid_paths, parse_context_meta, path_candidates,
    plan_container_launch, remove_leftovers,
};
use infvr_core::engine::{AdapterProfile, EngineInstallation, InstallOrigin, LaunchPlan};
use infvr_core::schema::ParamSchema;
use infvr_core::settings::LaunchSettings;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::{App, ErrorKind, RemoteError, bad, err, io, to_value};
use crate::protocol::{ContainerControl, RegisterResponse};

/// Angaben zum Registrieren eines vorhandenen Images (`engines.register` mit `image`).
#[derive(Debug, Clone, Deserialize)]
pub(super) struct ImageParams {
    pub image: String,
    pub name: String,
    #[serde(default)]
    pub kind: Option<String>,
    /// Kommandozeilenprogramm der Laufzeit, Vorgabe `docker` (ENG-025/AK1)
    #[serde(default)]
    pub container_program: Option<String>,
    /// Variante des Rezepts mit den Startoptionen (ENG-026)
    #[serde(default)]
    pub options: String,
    #[serde(default)]
    pub inputs: BTreeMap<String, String>,
}

/// Was der Start einer Engine im Container zusätzlich braucht.
pub(super) struct ContainerStart {
    pub control: ContainerControl,
    /// Mängel, die den Start verhindern (ENG-025/AK8, ENG-026/AK7, ENG-027/AK3)
    pub blockers: Vec<String>,
    /// Hinweise, die nichts verhindern (ENG-029/AK6)
    pub warnings: Vec<String>,
}

/// Erste Zahl der GPU-Auswahl des Presets; ohne Angabe die erste GPU. Die Zuordnung der
/// Zählung zu den Render-Geräten ist am Zielrechner zu belegen (DEV-007).
fn gpu_index(settings: &LaunchSettings) -> usize {
    infvr_core::container::GPU_SELECT_ENV
        .iter()
        .find_map(|k| settings.env.get(*k))
        .and_then(|v| v.split(',').next()?.trim().parse().ok())
        .unwrap_or(0)
}

/// Neueste Version laut Abfrage des Rezepts (ENG-018/AK1, ENG-022/AK1); der Benutzer hat den
/// Bezug ausgelöst.
fn newest_version(v: &infvr_core::recipe::Variant) -> Result<String, RemoteError> {
    let latest = v
        .latest
        .as_ref()
        .ok_or_else(|| bad("Version (Marke des Images) fehlt"))?;
    crate::updates::lookup(latest).map_err(|e| {
        err(
            ErrorKind::NotAllowed,
            format!("Neueste Version nicht ermittelbar ({}): {e}", latest.source),
        )
    })
}

/// Render-Gerät der gewählten GPU (`{render}`): n-tes `renderD*` unter `<dev>/dri`.
fn render_device(dev_root: &Path, settings: &LaunchSettings) -> Option<String> {
    let mut found: Vec<String> = std::fs::read_dir(dev_root.join("dri"))
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("renderD"))
        .map(|e| e.path().display().to_string())
        .collect();
    found.sort();
    found.get(gpu_index(settings)).cloned()
}

#[cfg(unix)]
fn gid_of(path: &str) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).ok().map(|m| m.gid())
}

#[cfg(not(unix))]
fn gid_of(_path: &str) -> Option<u32> {
    None
}

#[cfg(unix)]
fn accessible(path: &str) -> bool {
    use nix::unistd::{AccessFlags, access};
    access(Path::new(path), AccessFlags::R_OK | AccessFlags::W_OK).is_ok()
}

#[cfg(not(unix))]
fn accessible(_path: &str) -> bool {
    false
}

#[cfg(unix)]
fn group_name(gid: u32) -> Option<String> {
    nix::unistd::Group::from_gid(nix::unistd::Gid::from_raw(gid))
        .ok()
        .flatten()
        .map(|g| g.name)
}

#[cfg(not(unix))]
fn group_name(_gid: u32) -> Option<String> {
    None
}

use infvr_adapters::prereq_check::pending_group;
pub(super) use infvr_adapters::syscheck::free_bytes;

/// Bytes für Menschen: GB mit einer Nachkommastelle
pub(super) fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

impl App {
    /// Kennung des Datenverzeichnisses: Anhang des Containernamens und Wert der Marke, damit
    /// Dienste mit getrennten Datenverzeichnissen einander nicht stören (Spec v1.10 §2.3).
    pub(super) fn service_id(&self) -> String {
        let hex = infvr_adapters::run::Fingerprint::default()
            .with(self.inner.dirs.data.display().to_string().as_bytes())
            .hex();
        hex.chars().take(12).collect()
    }

    /// Entfernt verbliebene Engine-Container dieses Dienstes, bevor er Befehle annimmt
    /// (ENG-025/AK4). Gefragt wird nur, wenn es Installationen im Container gibt.
    pub async fn remove_container_leftovers(&self) -> Vec<String> {
        let app = self.clone();
        super::blocking(move || {
            let programs: BTreeSet<String> = app
                .installations()
                .list()
                .unwrap_or_default()
                .into_iter()
                .filter(|i| !i.runtime.is_local())
                .filter_map(|i| i.container.map(|c| c.program))
                .collect();
            let service = app.service_id();
            let mut removed = Vec::new();
            for program in programs {
                // ENG-033/AK6: alle Endpunkte, damit Reste auch auf einem anderen liegen
                let (_, candidates) = app.endpoint_candidates(&program);
                let mut contexts: Vec<Option<String>> = vec![None];
                contexts.extend(candidates.iter().map(|e| Some(e.name.clone())));
                for context in contexts {
                    if let Ok(names) =
                        remove_leftovers(&CliRuntime::new(&program), &service, context.as_deref())
                    {
                        removed.extend(names);
                    }
                }
            }
            Ok(removed)
        })
        .await
        .unwrap_or_default()
    }

    /// Aktueller Endpunkt und Kandidaten der Selbstheilung (ENG-033/AK1): Bei Docker der
    /// Kontext `default` und die Kontexte aus den Meta-Dateien; der aktive Kontext ist
    /// kein Kandidat. Andere Laufzeitprogramme haben keine Kandidaten.
    pub(super) fn endpoint_candidates(
        &self,
        program: &str,
    ) -> (Option<String>, Vec<RuntimeEndpoint>) {
        if program.rsplit('/').next() != Some("docker") {
            return (None, Vec::new());
        }
        let current = CliRuntime::new(program).active_context();
        let mut others: Vec<RuntimeEndpoint> = Vec::new();
        let meta = self.system_env().docker_contexts_meta;
        if let Ok(entries) = std::fs::read_dir(&meta) {
            for entry in entries.flatten() {
                let path = entry.path().join("meta.json");
                if let Ok(text) = std::fs::read_to_string(&path) {
                    if let Some(ep) = parse_context_meta(&text) {
                        others.push(ep);
                    }
                }
            }
        }
        others.sort_by(|a, b| a.name.cmp(&b.name));
        let mut all = vec![RuntimeEndpoint::default_()];
        all.extend(others);
        let candidates = fallback_endpoints(current.as_deref(), all);
        (current, candidates)
    }

    /// Endpunkt der Container-Laufzeit, auf dem das Image einer Installation liegt
    /// (ENG-033); `None`: der aktive. Für lokale Installationen immer `None`.
    pub(super) fn image_endpoint(&self, inst: &EngineInstallation) -> Option<String> {
        let c = inst.container.as_ref()?;
        if inst.runtime.is_local() {
            return None;
        }
        let program = c.program.clone();
        let image = engines::image_ref(c);
        if CliRuntime::new(&program)
            .image(&image)
            .is_ok_and(|i| i.is_some())
        {
            return None;
        }
        let (_, candidates) = self.endpoint_candidates(&program);
        self.find_image_endpoint(&program, &image, &candidates)
            .map(|e| e.name)
    }

    /// Erster Kandidatenendpunkt, auf dem das Image vorhanden ist (ENG-033/AK2); nicht
    /// erreichbare Endpunkte werden still übersprungen.
    fn find_image_endpoint(
        &self,
        program: &str,
        image: &str,
        candidates: &[RuntimeEndpoint],
    ) -> Option<RuntimeEndpoint> {
        let rt = CliRuntime::new(program);
        candidates
            .iter()
            .find(|ep| matches!(rt.image_in(Some(&ep.name), image), Ok(Some(_))))
            .cloned()
    }

    /// Startoptionen einer Installation: der Abschnitt `container` ihrer Rezept-Variante,
    /// ohne Variante nur das Image (ENG-026/AK1).
    pub(super) fn container_spec(
        &self,
        adapter: &dyn EngineAdapter,
        c: &ContainerInstall,
    ) -> Result<ContainerSpec, RemoteError> {
        if c.options.is_empty() {
            return Ok(ContainerSpec {
                image: c.image.clone(),
                ..ContainerSpec::default()
            });
        }
        let recipe = self.recipe(adapter).ok_or_else(|| {
            bad(format!(
                "kein Rezept für {} – die Startoptionen {:?} sind nicht bestimmbar",
                adapter.profile().title,
                c.options
            ))
        })?;
        recipe
            .variants
            .iter()
            .find(|v| v.id == c.options && v.is_container())
            .and_then(|v| v.container.clone())
            .ok_or_else(|| {
                bad(format!(
                    "das Rezept von {} hat keine Container-Variante {:?}",
                    adapter.profile().title,
                    c.options
                ))
            })
    }

    /// Tatsachen des Rechners für die Platzhalter (DEV-007/AK1).
    fn container_facts(
        &self,
        spec: &ContainerSpec,
        c: &ContainerInstall,
        inst: &EngineInstallation,
        settings: &LaunchSettings,
    ) -> ContainerFacts {
        let env = self.system_env();
        let existing: BTreeSet<String> = path_candidates(settings)
            .into_iter()
            .filter(|p| Path::new(p).exists())
            .collect();
        let mut facts = ContainerFacts {
            service: self.service_id(),
            render: render_device(&env.dev_root, settings),
            card: infvr_adapters::syscheck::card_of_render(&env, gpu_index(settings))
                .map(|(card, _)| env.dev_root.join("dri").join(card).display().to_string()),
            gids: BTreeMap::new(),
            home: std::env::var("HOME").unwrap_or_default(),
            inputs: c.inputs.clone(),
            version: inst.detected_version.clone(),
            parts: existing
                .iter()
                .flat_map(|p| infvr_adapters::catalog::existing_parts(Path::new(p)))
                .collect(),
            existing,
        };
        let mut paths: Vec<String> = devices(spec, &facts).unwrap_or_default();
        paths.extend(gid_paths(spec, &facts));
        for p in paths {
            if let Some(gid) = gid_of(&p) {
                facts.gids.insert(p, gid);
            }
        }
        facts
    }

    /// Startplan einer Engine im Container (ENG-025, ENG-026). Geheime Werte der Umgebung
    /// erscheinen im Befehl nur mit Namen (FLAG-011).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn container_plan(
        &self,
        settings: &LaunchSettings,
        schema: &ParamSchema,
        inst: &EngineInstallation,
        adapter: &dyn EngineAdapter,
        profile: &AdapterProfile,
        config_path: Option<&str>,
        secret_names: &BTreeSet<String>,
        // gewählter Endpunkt der Laufzeit; `None`: der aktive (ENG-033/AK5)
        context: Option<&str>,
    ) -> Result<LaunchPlan, RemoteError> {
        let c = inst
            .container
            .as_ref()
            .ok_or_else(|| bad("Installation im Container ohne Angabe des Images"))?;
        let spec = self.container_spec(adapter, c)?;
        let facts = self.container_facts(&spec, c, inst, settings);
        plan_container_launch(
            settings,
            schema,
            inst,
            c,
            profile,
            &spec,
            &facts,
            &engines::image_ref(c),
            secret_names,
            config_path,
            self.settings().stop_grace_ms,
            context,
        )
        .map_err(bad)
    }

    /// Prüfung vor dem Start einer Engine im Container (Spec v1.10 §2.4): Laufzeit
    /// erreichbar, Image vorhanden, Gerätedateien vorhanden und zugänglich, Platz.
    pub(super) fn container_start(
        &self,
        inst: &EngineInstallation,
        adapter: &dyn EngineAdapter,
        settings: &LaunchSettings,
    ) -> Result<Option<ContainerStart>, RemoteError> {
        let Some(c) = inst.container.as_ref().filter(|_| !inst.runtime.is_local()) else {
            return Ok(None);
        };
        let mut control = ContainerControl {
            program: c.program.clone(),
            name: container_name(&self.service_id()),
            context: None,
        };
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();
        let rt = CliRuntime::new(&c.program);
        // ENG-025/AK8
        if let Err(e) = rt.version() {
            blockers.push(format!(
                "{e} – das Produkt installiert und ändert die Container-Laufzeit nicht; sie nach der Anleitung der Distribution einrichten und dem Benutzer Zugriff geben"
            ));
            return Ok(Some(ContainerStart {
                control,
                blockers,
                warnings,
            }));
        }
        // ENG-027/AK3, ENG-028/AK4
        let image = engines::image_ref(c);
        match rt.image(&image) {
            Ok(Some(_)) => {}
            // ENG-033/AK2: Image liegt in einem anderen lokalen Endpunkt derselben Laufzeit
            Ok(None) => {
                let (current, candidates) = self.endpoint_candidates(&c.program);
                match self.find_image_endpoint(&c.program, &image, &candidates) {
                    Some(ep) => {
                        control.context = Some(ep.name.clone());
                    warnings.push(format!(
                        "das Image {} ist im aktiven Endpunkt („{}“) der Container-Laufzeit nicht vorhanden; es wird im Endpunkt „{}“ gestartet, wo es vorhanden ist. Die Laufzeit-Konfiguration wurde nicht verändert",
                        if image == c.image {
                            c.image.clone()
                        } else {
                            format!("{} ({image})", c.image)
                        },
                        current.unwrap_or_else(|| "Standard".into()),
                        ep.name
                    ));
                }
                    None => blockers.push(format!(
                        "das Image {} ist bei der Container-Laufzeit nicht vorhanden – zuerst unter „Engines“ oder „Modelle“ laden; von selbst lädt InfVR nichts",
                        if image == c.image {
                            c.image.clone()
                        } else {
                            format!("{} ({image})", c.image)
                        }
                    )),
                }
            }
            Err(e) => blockers.push(e),
        }
        let spec = self.container_spec(adapter, c)?;
        let facts = self.container_facts(&spec, c, inst, settings);
        // ENG-026/AK7
        match devices(&spec, &facts) {
            Ok(list) => {
                for d in list {
                    if !Path::new(&d).exists() {
                        blockers.push(format!(
                            "Gerätedatei {d} fehlt – Treiber und Kernelmodul der GPU prüfen; ohne sie startet die Engine im Container nicht"
                        ));
                    } else if !accessible(&d) {
                        let group = gid_of(&d)
                            .and_then(group_name)
                            .unwrap_or_else(|| "<Gruppe der Datei>".into());
                        // START-008/AK10: schon eingetragen, gilt nur noch nicht
                        blockers.push(match pending_group(&group) {
                            Some(p) => format!("kein Zugriff auf {d} – {}. {}", p.detail(), p.remedy()),
                            None => format!(
                                "kein Zugriff auf {d} – Benutzer in die Gruppe {group} aufnehmen (sudo usermod -aG {group} $USER), danach den Rechner neu starten"
                            ),
                        });
                    }
                }
            }
            Err(e) => blockers.push(e.to_string()),
        }
        // ENG-029/AK6: Platzbedarf laut Rezept und freier Platz des Ziels
        for need in &spec.needs_space {
            let Ok(path) = infvr_core::container::expand(&need.path, &facts) else {
                continue;
            };
            let free = free_bytes(Path::new(&path));
            let line = format!(
                "Platzbedarf laut Rezept {} in {path}{}; frei: {}",
                gb(need.bytes),
                if need.why.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", need.why)
                },
                free.map_or_else(|| "unbekannt".into(), gb)
            );
            warnings.push(line);
        }
        Ok(Some(ContainerStart {
            control,
            blockers,
            warnings,
        }))
    }

    /// Voraussetzungen „für den Start“ (ENG-030/AK6): Mängel, die den Start verweigern, und
    /// Hinweise. Gilt für jede Laufzeit.
    pub(super) fn start_prerequisites(
        &self,
        inst: &EngineInstallation,
        adapter: &dyn EngineAdapter,
    ) -> (Vec<String>, Vec<String>) {
        let Some(recipe) = self.recipe(adapter) else {
            return (Vec::new(), Vec::new());
        };
        let variant = match (&inst.origin, &inst.container) {
            (_, Some(c)) if !inst.runtime.is_local() => c.options.clone(),
            (InstallOrigin::Managed { variant, .. }, _) => variant.clone(),
            _ => String::new(),
        };
        let mut blockers = Vec::new();
        let mut hints = Vec::new();
        for r in infvr_adapters::prereq_check::check_recipe_for(
            &recipe,
            infvr_core::recipe::Purpose::Start,
            &variant,
        ) {
            if !r.status.blocks() {
                continue;
            }
            let mut line = format!("Voraussetzung „{}“", r.title);
            if let Some(found) = &r.found {
                line.push_str(&format!(", gefunden {found}"));
            }
            if let Some(required) = &r.required {
                line.push_str(&format!(", verlangt {required}"));
            }
            if let Some(hint) = &r.hint {
                line.push_str(&format!(" – {hint}"));
            }
            if !r.checked {
                line.push_str(" (Angabe ungeprüft)");
            }
            if r.blocking {
                blockers.push(line);
            } else {
                hints.push(line);
            }
        }
        (blockers, hints)
    }

    /// Vorgaben der Eingaben einer Container-Variante, `{home}` eingesetzt (Spec v1.10 §2.4)
    pub(super) fn input_defaults(
        &self,
        adapter: &dyn EngineAdapter,
        variant: &str,
    ) -> Vec<(String, String)> {
        let home = std::env::var("HOME").unwrap_or_default();
        self.recipe(adapter)
            .and_then(|r| r.variants.into_iter().find(|v| v.id == variant))
            .map(|v| {
                v.inputs
                    .into_iter()
                    .filter(|i| !i.default.is_empty())
                    .map(|i| (i.id, i.default.replace("{home}", &home)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Schema aus der Parameterliste der Rezept-Variante, wenn die Engine keine auswertbare
    /// Hilfe ausgibt (ENG-029/AK3).
    pub(super) fn recipe_fallback(
        &self,
        inst: &EngineInstallation,
        adapter: &dyn EngineAdapter,
    ) -> Option<ParamSchema> {
        let c = inst.container.as_ref()?;
        let variant = self
            .recipe(adapter)?
            .variants
            .into_iter()
            .find(|v| v.id == c.options)?;
        if variant.parameters.is_empty() {
            return None;
        }
        infvr_core::recipe::recipe_schema(&variant.parameters).ok()
    }

    /// Registriert ein vorhandenes Image als Installation (ENG-025/AK1, ENG-027): Version und
    /// Schema stammen aus dem Image, ohne den Server zu starten.
    pub(super) fn register_image(&self, p: ImageParams) -> Result<Value, RemoteError> {
        let program = p
            .container_program
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| infvr_core::container::DEFAULT_PROGRAM.into());
        let rt = CliRuntime::new(&program);
        rt.version().map_err(|e| err(ErrorKind::NotAllowed, e))?;
        // ENG-033/AK2: das Image kann in einem anderen lokalen Endpunkt derselben
        // Laufzeit vorhanden sein; gefunden wird es ohne Netz, gewählt wird der erste Treffer
        let (context, notice, info) = match rt.image(&p.image) {
            Ok(Some(info)) => (None, None, info),
            Ok(None) => {
                let (_, candidates) = self.endpoint_candidates(&program);
                let ep = self
                    .find_image_endpoint(&program, &p.image, &candidates)
                    .ok_or_else(|| {
                        err(
                            ErrorKind::NotAllowed,
                            format!(
                                "das Image {} ist bei der Container-Laufzeit nicht vorhanden – zuerst laden; von selbst lädt InfVR nichts",
                                p.image
                            ),
                        )
                    })?;
                let info = rt
                    .image_in(Some(&ep.name), &p.image)
                    .map_err(io)?
                    .ok_or_else(|| {
                        err(
                            ErrorKind::NotAllowed,
                            format!(
                                "das Image {} ist im Endpunkt „{}“ nicht vorhanden",
                                p.image, ep.name
                            ),
                        )
                    })?;
                (
                    Some(ep.name.clone()),
                    Some(format!(
                        "das Image {} ist im aktiven Endpunkt nicht vorhanden; es wurde im Endpunkt „{}“ gefunden und wird dort verwendet. Die Laufzeit-Konfiguration wurde nicht verändert",
                        p.image, ep.name
                    )),
                    info,
                )
            }
            Err(e) => return Err(io(e)),
        };
        let candidates: Vec<Box<dyn EngineAdapter>> = match p.kind.as_deref() {
            Some(k) => engines::by_kind(k).into_iter().collect(),
            None => engines::all(),
        };
        let mut causes = Vec::new();
        for adapter in candidates {
            let mut container = ContainerInstall {
                program: program.clone(),
                image: p.image.clone(),
                digest: engines::pinned(&p.image, &info),
                options: p.options.clone(),
                inputs: p.inputs.clone(),
                previous: None,
            };
            if !container.options.is_empty() {
                if let Err(e) = self.container_spec(adapter.as_ref(), &container) {
                    causes.push(format!("{}: {}", adapter.profile().title, e.message));
                    continue;
                }
                // ENG-029/AK1: Eingaben ohne Angabe nach den Vorgaben der Variante
                for (id, default) in self.input_defaults(adapter.as_ref(), &container.options) {
                    container.inputs.entry(id).or_insert(default);
                }
            }
            let runner = InImage {
                program: program.clone(),
                image: engines::image_ref(&container),
                entrypoint: self
                    .container_spec(adapter.as_ref(), &container)
                    .ok()
                    .and_then(|s| s.entrypoint),
                label: p.image.clone(),
                context: context.clone(),
            };
            match adapter.detect_in(&runner) {
                Ok(detection) => {
                    let mut inst = EngineInstallation {
                        id: Uuid::new_v4(),
                        name: p.name.clone(),
                        kind: adapter.profile().kind,
                        program: p.image.clone(),
                        detected_version: detection.version,
                        fingerprint: String::new(),
                        default_env: BTreeMap::new(),
                        origin: InstallOrigin::External,
                        runtime: Runtime::Container,
                        container: Some(container),
                    };
                    inst.fingerprint = engines::install_fingerprint(adapter.as_ref(), &inst);
                    self.installations().add(&mut inst).map_err(io)?;
                    let prerequisites = self
                        .recipe(adapter.as_ref())
                        .map(|r| infvr_adapters::prereq_check::check_recipe(&r))
                        .unwrap_or_default();
                    return to_value(RegisterResponse {
                        installation: inst,
                        prerequisites,
                        notice,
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
}

/// Image ohne Marke und Kennung: `repo:tag` → `repo`, `repo@sha256:…` → `repo`.
fn repository(image: &str) -> &str {
    let base = image.rsplit_once('@').map_or(image, |(r, _)| r);
    match base.rsplit_once(':') {
        Some((repo, tag)) if !tag.contains('/') => repo,
        _ => base,
    }
}

impl App {
    /// Auftrag `docker pull` mit der Befehlsvorlage der Empfehlungsliste (Spec v1.10 §2.6).
    fn pull_task(
        &self,
        entry: String,
        title: String,
        image: &str,
        after: super::downloads::After,
    ) -> super::downloads::Task {
        let program = self.container_program();
        let (list, _, _) = self.recommendation_list();
        let args: Vec<String> = list
            .actions
            .get(infvr_core::recommend::ActionKind::DockerPull.key())
            .map(|a| a.run.iter().map(|w| w.replace("{image}", image)).collect())
            .unwrap_or_else(|| vec!["pull".into(), image.to_string()]);
        // Größe aus der Liste, wenn sie das Image führt
        let size = list
            .entries
            .iter()
            .find(|e| e.image.as_deref() == Some(image))
            .and_then(|e| e.disk_bytes)
            .unwrap_or(0);
        let root = CliRuntime::new(&program).root_dir();
        let line = std::iter::once(program.as_str())
            .chain(args.iter().map(String::as_str))
            .map(infvr_core::shell::quote)
            .collect::<Vec<_>>()
            .join(" ");
        let target = match &root {
            Some(r) => format!("Ablage von {program} ({r})"),
            None => format!("Ablage von {program}"),
        };
        super::downloads::Task {
            job: super::downloads::new_job(&entry, &title, &line, &target),
            kind: infvr_core::recommend::ActionKind::DockerPull,
            program,
            args,
            env: BTreeMap::new(),
            secrets: Vec::new(),
            dir: None,
            target: None,
            space_dir: root.map(PathBuf::from),
            disk_bytes: size,
            after,
        }
    }

    /// Bezug einer Container-Variante als Download-Auftrag; danach wird die Installation
    /// eingetragen (ENG-028/AK1). `None`, wenn die Variante keine Container-Variante ist.
    pub(super) fn container_install(
        &self,
        kind: &str,
        variant: &str,
        version: Option<String>,
        inputs: BTreeMap<String, String>,
    ) -> Result<Option<infvr_core::recommend::DownloadJob>, RemoteError> {
        let Some(adapter) = engines::by_kind(kind) else {
            return Ok(None);
        };
        let Some(recipe) = self.recipe(adapter.as_ref()) else {
            return Ok(None);
        };
        let Some(v) = recipe.variants.iter().find(|v| v.id == variant) else {
            return Ok(None);
        };
        let Some(spec) = v.container.clone().filter(|_| v.is_container()) else {
            return Ok(None);
        };
        // ENG-014/AK2, ENG-032/AK3, E-044: vor dem Laden eines Images prüfen, ob die
        // Container-Laufzeit nutzbar ist (etwa kein Docker Desktop) und alle blockierenden
        // Voraussetzungen erfüllt sind.
        let host = self.host_for_setup();
        if let Some(need) = infvr_core::setup::runtime_need(&host) {
            let remedy = need.remedy.map(|r| format!(" — {r}")).unwrap_or_default();
            return Err(err(
                ErrorKind::NotAllowed,
                format!("{}: {}{remedy}", need.title, need.detail),
            ));
        }
        let missing: Vec<String> =
            super::check_recipe_for(&recipe, infvr_core::recipe::Purpose::Install, variant)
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
        let mut inputs = inputs;
        for (id, default) in self.input_defaults(adapter.as_ref(), variant) {
            inputs.entry(id).or_insert(default);
        }
        let mut image = spec.image.clone();
        for (k, val) in &inputs {
            image = image.replace(&format!("{{{k}}}"), val);
        }
        if image.contains("{version}") {
            let version = match version.filter(|v| !v.trim().is_empty()) {
                Some(v) => v,
                None => newest_version(v)?,
            };
            image = image.replace("{version}", &version);
        }
        if image.contains('{') || !infvr_core::recipe::safe_value(&image) {
            return Err(bad(format!(
                "Image „{image}“ ist unvollständig oder unzulässig"
            )));
        }
        let program = self.container_program();
        let title = format!("{} – {} (Image)", recipe.title, v.title);
        let task = self.pull_task(
            format!("engine:{kind}/{variant}"),
            title,
            &image,
            super::downloads::After::Register(ImageParams {
                image: image.clone(),
                name: recipe.title.clone(),
                kind: Some(kind.to_string()),
                container_program: Some(program),
                options: variant.to_string(),
                inputs,
            }),
        );
        self.enqueue(task).map(Some)
    }

    /// Wie ein geladenes Image der Empfehlungsliste einzutragen ist (ENG-028/AK1): nach der
    /// Container-Variante seiner Engine mit demselben Repository, sonst nach deren einziger.
    /// `None`, wenn es keine gibt oder das Image schon eingetragen ist.
    pub(super) fn register_after_pull(&self, kind: &str, image: &str) -> Option<ImageParams> {
        let known = self.installations().list().unwrap_or_default();
        if known
            .iter()
            .any(|i| i.container.as_ref().is_some_and(|c| c.image == image))
        {
            return None;
        }
        let adapter = engines::by_kind(kind)?;
        let recipe = self.recipe(adapter.as_ref())?;
        let containers: Vec<_> = recipe
            .variants
            .iter()
            .filter(|v| v.is_container())
            .collect();
        let v = containers
            .iter()
            .find(|v| {
                v.container
                    .as_ref()
                    .is_some_and(|c| repository(&c.image) == repository(image))
            })
            .or_else(|| containers.first().filter(|_| containers.len() == 1))?;
        Some(ImageParams {
            image: image.to_string(),
            name: recipe.title.clone(),
            kind: Some(kind.to_string()),
            container_program: Some(self.container_program()),
            options: v.id.clone(),
            inputs: self
                .input_defaults(adapter.as_ref(), &v.id)
                .into_iter()
                .collect(),
        })
    }

    /// Aktualisierung einer Container-Installation: lädt das Image (mit neuer Marke, sonst
    /// dieselbe bewegliche Marke) als Auftrag (ENG-028/AK3). Aktualisiert wird nie selbsttätig.
    pub(super) fn container_upgrade(
        &self,
        inst: &EngineInstallation,
        version: Option<String>,
    ) -> Result<infvr_core::recommend::DownloadJob, RemoteError> {
        let c = inst
            .container
            .as_ref()
            .ok_or_else(|| bad("keine Container-Installation"))?;
        // ENG-022/AK1: ohne Angabe die neueste, wenn das Rezept die Marke nach der Version wählt
        let newest = || -> Result<Option<String>, RemoteError> {
            engines::by_kind(&inst.kind)
                .and_then(|a| self.recipe(a.as_ref()))
                .and_then(|r| r.variants.into_iter().find(|v| v.id == c.options))
                .filter(|v| v.takes_version())
                .map(|v| newest_version(&v))
                .transpose()
        };
        let version = match version.filter(|v| !v.trim().is_empty()) {
            Some(v) => Some(v),
            None => newest()?,
        };
        let image = match version {
            Some(v) => format!("{}:{v}", repository(&c.image)),
            None => c.image.clone(),
        };
        if !infvr_core::recipe::safe_value(&image) {
            return Err(bad(format!("Image „{image}“ ist unzulässig")));
        }
        let task = self.pull_task(
            format!("engine:{}/{}", inst.kind, inst.id),
            format!("{} aktualisieren ({image})", inst.name),
            &image,
            super::downloads::After::Upgrade {
                id: inst.id,
                image: image.clone(),
            },
        );
        self.enqueue(task)
    }

    /// Nach dem Laden: auf das neue Image umstellen, das vorige als Vorversion behalten
    /// (ENG-028/AK3, AK4).
    pub(super) fn container_upgrade_finish(
        &self,
        id: Uuid,
        image: &str,
    ) -> Result<String, RemoteError> {
        let (mut inst, adapter) = self.install(id)?;
        let mut c = inst
            .container
            .clone()
            .ok_or_else(|| bad("keine Container-Installation"))?;
        let rt = CliRuntime::new(&c.program);
        let info = rt.image(image).map_err(io)?.ok_or_else(|| {
            err(
                ErrorKind::NotAllowed,
                format!("{image} fehlt nach dem Laden"),
            )
        })?;
        let digest = engines::pinned(image, &info);
        if digest == c.digest {
            return Ok("schon aktuell: das Image ist unverändert".into());
        }
        let old_size = rt
            .image(&engines::image_ref(&c))
            .ok()
            .flatten()
            .map_or(0, |i| i.size);
        let spec = self.container_spec(adapter.as_ref(), &c).ok();
        let runner = InImage {
            program: c.program.clone(),
            image: digest.clone(),
            entrypoint: spec.and_then(|s| s.entrypoint),
            label: image.to_string(),
            context: None,
        };
        let version = adapter.detect_in(&runner).map(|d| d.version).map_err(|e| {
            err(
                ErrorKind::NotAllowed,
                format!("neues Image nicht erkannt: {e}"),
            )
        })?;
        c.previous = Some(infvr_core::container::PreviousImage {
            image: c.image.clone(),
            digest: c.digest.clone(),
            version: inst.detected_version.clone(),
            size_bytes: old_size,
        });
        c.image = image.to_string();
        c.digest = digest;
        inst.program = image.to_string();
        inst.detected_version = version.clone();
        inst.container = Some(c);
        inst.fingerprint = engines::install_fingerprint(adapter.as_ref(), &inst);
        self.installations().update(&inst).map_err(io)?;
        Ok(format!(
            "aktualisiert auf {version}; das vorige Image bleibt als Vorversion"
        ))
    }

    /// Zur Vorversion des Images wechseln (ENG-021/AK2 für Container, ENG-028/AK3).
    pub(super) fn container_rollback(
        &self,
        mut inst: EngineInstallation,
    ) -> Result<EngineInstallation, RemoteError> {
        let adapter = engines::by_kind(&inst.kind).ok_or_else(|| bad("kein Adapter"))?;
        let mut c = inst
            .container
            .clone()
            .ok_or_else(|| bad("keine Container-Installation"))?;
        let prev = c.previous.take().ok_or_else(|| {
            err(
                ErrorKind::NotAllowed,
                "Für diese Installation ist keine andere Version vorgehalten",
            )
        })?;
        let size = CliRuntime::new(&c.program)
            .image(&engines::image_ref(&c))
            .ok()
            .flatten()
            .map_or(0, |i| i.size);
        c.previous = Some(infvr_core::container::PreviousImage {
            image: c.image.clone(),
            digest: c.digest.clone(),
            version: inst.detected_version.clone(),
            size_bytes: size,
        });
        c.image = prev.image.clone();
        c.digest = prev.digest;
        inst.program = prev.image;
        inst.detected_version = prev.version;
        inst.container = Some(c);
        inst.fingerprint = engines::install_fingerprint(adapter.as_ref(), &inst);
        self.installations().update(&inst).map_err(io)?;
        Ok(inst)
    }

    /// Vorversion des Images bei der Laufzeit entfernen; der frei werdende Platz steht vorher
    /// an der Vorversion (ENG-028/AK3).
    pub(super) fn container_remove_previous(
        &self,
        mut inst: EngineInstallation,
    ) -> Result<EngineInstallation, RemoteError> {
        let mut c = inst
            .container
            .clone()
            .ok_or_else(|| bad("keine Container-Installation"))?;
        let prev = c.previous.take().ok_or_else(|| {
            err(
                ErrorKind::NotAllowed,
                "Für diese Installation ist keine andere Version vorgehalten",
            )
        })?;
        let reference = if prev.digest.is_empty() {
            prev.image.clone()
        } else {
            prev.digest.clone()
        };
        CliRuntime::new(&c.program)
            .remove_image(&reference)
            .map_err(|e| err(ErrorKind::NotAllowed, e))?;
        inst.container = Some(c);
        self.installations().update(&inst).map_err(io)?;
        Ok(inst)
    }
}
