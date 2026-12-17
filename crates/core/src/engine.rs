//! Engine-Installationen, Adapterprofile und Startplan (ENG-004, ENG-005, ENG-009, PROC-009).
//!
//! Ein Adapterprofil beschreibt als Daten, wie eine Engine aufgerufen wird. Die Kernlogik
//! unterscheidet nicht nach Engines; sie wertet nur das Profil aus (ENG-004/AK3).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::cmdline::{BuildError, CliLayout, CommandSpec, ModelArg, build_cli};
use crate::config_file::{ConfigFileLayout, build_config_command, build_config_yaml};
use crate::schema::ParamSchema;
use crate::settings::{LaunchSettings, ParamPath};

/// Herkunft einer Installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum InstallOrigin {
    /// vom Benutzer selbst installiert und registriert (ENG-006)
    External,
    /// über das Produkt bezogen, liegt in eigenem Verzeichnis (ENG-014); `variant` ist die
    /// Variante des Rezepts, nach der aktualisiert wird (ENG-008)
    Managed {
        dir: String,
        #[serde(default)]
        variant: String,
        /// die andere vorgehaltene Version, höchstens eine (ENG-021)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        previous: Option<PreviousVersion>,
        /// Eingaben des Rezepts beim Bezug; eine Aktualisierung verwendet sie wieder
        /// (ENG-016/AK1)
        #[serde(default)]
        inputs: BTreeMap<String, String>,
    },
}

/// Eine vorgehaltene Version einer bezogenen Installation (ENG-021/AK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PreviousVersion {
    pub dir: String,
    pub program: String,
    pub version: String,
    /// Platzbedarf des Verzeichnisses in Bytes
    #[serde(default)]
    pub size_bytes: u64,
}

/// Eine registrierte Engine-Installation (ENG-005, ENG-006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EngineInstallation {
    pub id: Uuid,
    /// frei vergebbare Bezeichnung (ENG-005/AK2)
    pub name: String,
    /// Kennung des Adapters
    pub kind: String,
    /// Programm der Engine
    pub program: String,
    pub detected_version: String,
    /// erkennt Änderungen bei gleicher Version (ENG-007/AK2)
    pub fingerprint: String,
    /// Standard-Umgebungsvariablen der Installation (ENG-005/AK3, ENG-009)
    #[serde(default)]
    pub default_env: BTreeMap<String, String>,
    pub origin: InstallOrigin,
    /// lokal (Vorgabe) oder im Container (ENG-025/AK1); gespeicherte Installationen ohne
    /// das Feld sind lokal
    #[serde(default, skip_serializing_if = "crate::container::Runtime::is_local")]
    #[ts(as = "Option<crate::container::Runtime>", optional)]
    pub runtime: crate::container::Runtime,
    /// Image und Laufzeit, wenn `runtime` „Container“ ist
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub container: Option<crate::container::ContainerInstall>,
}

/// Form der Parameterübergabe (ENG-004/AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum Delivery {
    Cli {
        model: ModelArg,
        /// Die Engine lehnt `--flag=wert` ab; auch negative Werte sind ein eigenes Argument
        /// (ENG-031/AK6)
        #[serde(default)]
        #[ts(as = "Option<bool>", optional)]
        separate_values: bool,
    },
    ConfigFile {
        flag: String,
    },
}

/// Engine-spezifisches Wissen eines Adapters als Daten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct AdapterProfile {
    pub kind: String,
    pub title: String,
    /// feste Argumente nach dem Programm, z. B. `serve`
    pub launcher_args: Vec<String>,
    pub delivery: Delivery,
    /// Bereitschafts-Endpunkt (PROC-003/AK2)
    pub health_path: String,
    /// Frist bis SIGKILL, nicht kürzer als die der Engine selbst (PROC-002/AK5)
    pub default_stop_grace_ms: u64,
    pub default_env: BTreeMap<String, String>,
    #[ts(as = "Option<String>")]
    pub host_param: Option<ParamPath>,
    #[ts(as = "Option<String>")]
    pub port_param: Option<ParamPath>,
    pub default_host: String,
    pub default_port: u16,
    /// Argumente für die eigene Prüfung der Engine, an den Startbefehl angehängt (PROC-007/AK4)
    #[serde(default)]
    pub check_args: Vec<String>,
    /// Liest die Engine eine Konfigurationsdatei mit den Flag-Namen als Schlüsseln, steht
    /// hier der Schlüssel für das Modell (CMD-007); sonst gibt es diesen Export nicht.
    #[serde(default)]
    pub config_export: Option<String>,
    /// Geheime Werte, die die Engine über eine Umgebungsvariable liest: Parameter des
    /// Werts und Parameter, der den Namen der Variablen nimmt (ENG-012/AK4)
    #[serde(default)]
    #[ts(as = "Vec<(String, String)>")]
    pub secret_env_params: Vec<(ParamPath, ParamPath)>,
    /// Wie die Engine Modellnamen annimmt (GW-003)
    #[serde(default)]
    #[ts(as = "Option<crate::gateway::ModelNames>", optional)]
    pub model_names: crate::gateway::ModelNames,
    /// Die Engine lädt und entlädt mehrere Modelle eines Servers selbst; „Nur ein Modell
    /// gleichzeitig“ ist wählbar (GW-013)
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub own_model_switching: bool,
}

/// Alles, was der Dienst zum Starten braucht.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LaunchPlan {
    pub command: CommandSpec,
    /// Inhalt der zu schreibenden Konfigurationsdatei (ENG-012)
    pub config_file: Option<String>,
    pub health_url: String,
    pub endpoint_url: String,
    pub stop_grace_ms: u64,
}

fn effective(
    settings: &LaunchSettings,
    schema: &ParamSchema,
    param: Option<&ParamPath>,
) -> Option<Value> {
    let path = param?;
    settings.get(path).cloned().or_else(|| {
        schema
            .find(&path.section, &path.name)
            .and_then(|d| d.default.clone())
    })
}

/// Baut Befehl, Konfigurationsdatei und Adressen. Umgebung: Adapter, dann Installation,
/// dann Preset; spätere überschreiben frühere (ENG-009/AK1).
pub fn plan_launch(
    settings: &LaunchSettings,
    schema: &ParamSchema,
    install: &EngineInstallation,
    profile: &AdapterProfile,
    config_path: Option<&str>,
    stop_grace_override_ms: Option<u64>,
) -> Result<LaunchPlan, BuildError> {
    let mut merged = settings.clone();
    merged.env = profile.default_env.clone();
    merged.env.extend(install.default_env.clone());
    merged.env.extend(settings.env.clone());

    let launcher: Vec<String> = std::iter::once(install.program.clone())
        .chain(profile.launcher_args.iter().cloned())
        .collect();

    let (command, config_file) = match &profile.delivery {
        Delivery::Cli {
            model,
            separate_values,
        } => {
            let layout = CliLayout {
                launcher,
                model: model.clone(),
                separate_values: *separate_values,
            };
            (build_cli(&merged, schema, &layout)?, None)
        }
        Delivery::ConfigFile { flag } => {
            let path = config_path.ok_or(BuildError::MissingConfigPath)?;
            let yaml = build_config_yaml(&merged, schema)?;
            let layout = ConfigFileLayout {
                launcher,
                config_flag: flag.clone(),
            };
            (build_config_command(&merged, &layout, path)?, Some(yaml))
        }
    };

    let host = effective(settings, schema, profile.host_param.as_ref())
        .and_then(|v| v.as_str().map(str::to_string))
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| profile.default_host.clone());
    let port = effective(settings, schema, profile.port_param.as_ref())
        .and_then(|v| v.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .unwrap_or(profile.default_port);
    let probe_host = match host.as_str() {
        "0.0.0.0" | "::" | "[::]" => "127.0.0.1".to_string(),
        h if h.contains(':') && !h.starts_with('[') => format!("[{h}]"),
        h => h.to_string(),
    };
    let shown_host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host
    };

    Ok(LaunchPlan {
        command,
        config_file,
        health_url: format!("http://{probe_host}:{port}{}", profile.health_path),
        endpoint_url: format!("http://{shown_host}:{port}"),
        stop_grace_ms: stop_grace_override_ms.unwrap_or(profile.default_stop_grace_ms),
    })
}
