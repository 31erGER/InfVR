//! Adapter der simulierten Engine (DEV-003/AK3, ENG-004/AK3).
//!
//! Wird wie jeder andere Adapter behandelt; er dient Tests und der Entwicklung ohne GPU.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use infvr_core::catalog::{FormatMatcher, ModelFormat, hf_folder_format};
use infvr_core::cmdline::ModelArg;
use infvr_core::engine::{AdapterProfile, Delivery, EngineInstallation};
use infvr_core::gateway::ModelNames;
use infvr_core::help_parser::parse_argparse_help;
use infvr_core::schema::{ParamSchema, SchemaSource};
use infvr_core::settings::ParamPath;

use super::{DetectError, Detection, EngineAdapter, SchemaReadError, ThroughputMetric};
use crate::run::Fingerprint;
use crate::runner::Runner;

const TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, Default)]
pub struct MockAdapter;

impl EngineAdapter for MockAdapter {
    fn uses_hf_cache(&self) -> bool {
        true
    }

    /// Hugging-Face-Ordner und ein eigenes Dateiformat, damit Formate der Adapter ohne
    /// echte Engine prüfbar sind (Spec v1.2 §10).
    // die simulierte Engine gibt ihn unter `/metrics` aus wie vLLM
    fn throughput_metric(&self) -> Option<ThroughputMetric> {
        Some(ThroughputMetric {
            path: "/metrics",
            counter: "mock:generation_tokens_total",
        })
    }

    fn model_formats(&self) -> Vec<ModelFormat> {
        vec![
            hf_folder_format(),
            ModelFormat {
                id: "mock-datei".into(),
                title: "Mock-Modelldatei".into(),
                matcher: FormatMatcher::Extension(".mockmodel".into()),
            },
        ]
    }

    /// Ein beigesteuerter Modellort aus `MOCK_MODEL_DIR` (MDL-005).
    fn model_sources(&self, env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
        env("MOCK_MODEL_DIR")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .into_iter()
            .collect()
    }

    fn profile(&self) -> AdapterProfile {
        AdapterProfile {
            kind: "mock".into(),
            title: "Simulierte Engine".into(),
            launcher_args: vec!["serve".into()],
            delivery: Delivery::Cli {
                model: ModelArg::Positional,
                separate_values: false,
            },
            health_path: "/health".into(),
            default_stop_grace_ms: 10_000,
            default_env: BTreeMap::new(),
            host_param: Some(ParamPath::top("--host")),
            port_param: Some(ParamPath::top("--port")),
            default_host: "127.0.0.1".into(),
            default_port: 8000,
            check_args: vec![],
            config_export: None,
            secret_env_params: vec![],
            model_names: ModelNames::Param {
                param: ParamPath::top("--served-model-name"),
                comma_separated: false,
            },
            own_model_switching: false,
        }
    }

    fn detect_in(&self, run: &dyn Runner) -> Result<Detection, DetectError> {
        let out = run.engine(&["--version"], &BTreeMap::new(), TIMEOUT)?;
        let line = out
            .stdout
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .to_string();
        match line.strip_prefix("mock-engine ") {
            Some(version) if out.success() && !version.is_empty() => Ok(Detection {
                version: version.to_string(),
            }),
            _ => Err(DetectError::NotThisEngine {
                program: run.describe(),
                cause: format!("keine mock-engine (Ausgabe von --version: {line:?})"),
            }),
        }
    }

    fn fingerprint(&self, install: &EngineInstallation) -> String {
        let env = &install.default_env;
        let mut fp = Fingerprint::default()
            .with(install.program.as_bytes())
            .with_file_meta(Path::new(&install.program))
            .with(env.get("MOCK_VERSION").map_or(&b""[..], |v| v.as_bytes()));
        if let Some(schema) = env.get("MOCK_SCHEMA_FILE") {
            fp = fp.with_file(Path::new(schema));
        }
        fp.hex()
    }

    fn read_schema_in(
        &self,
        run: &dyn Runner,
        env: &BTreeMap<String, String>,
    ) -> Result<ParamSchema, SchemaReadError> {
        let primary = match run.engine(&["introspect"], env, TIMEOUT) {
            Ok(out) if out.success() => {
                ParamSchema::from_json(&out.stdout, SchemaSource::Introspection)
                    .map_err(|e| e.to_string())
            }
            Ok(out) => Err(format!(
                "strukturiert: Exit-Code {:?}: {}",
                out.code,
                out.last_line()
            )),
            Err(e) => Err(e.to_string()),
        };
        let primary_err = match primary {
            Ok(schema) => return Ok(schema),
            Err(e) if e.starts_with("strukturiert") => e,
            Err(e) => format!("strukturiert: {e}"),
        };
        match run.engine(&["serve", "--help"], env, TIMEOUT) {
            Ok(out) if out.success() => {
                parse_argparse_help(&out.stdout, SchemaSource::HelpOutputFallback).map_err(|e| {
                    SchemaReadError {
                        primary: primary_err.clone(),
                        fallback: Some(e.to_string()),
                    }
                })
            }
            Ok(out) => Err(SchemaReadError {
                primary: primary_err,
                fallback: Some(format!("Exit-Code {:?}: {}", out.code, out.last_line())),
            }),
            Err(e) => Err(SchemaReadError {
                primary: primary_err,
                fallback: Some(e.to_string()),
            }),
        }
    }
}

/// Simulierte Engine mit Konfigurationsdatei (DEV-003/AK3): bildet den Weg von Engines
/// wie Radiance ab 2.0 nach – gegliedertes Schema mit wiederholbarem Abschnitt, Übergabe
/// per `--config <datei>`, eigene Prüfung mit `--check`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MockConfigAdapter;

impl EngineAdapter for MockConfigAdapter {
    fn profile(&self) -> AdapterProfile {
        AdapterProfile {
            kind: "mock-config".into(),
            title: "Simulierte Engine (Konfigurationsdatei)".into(),
            launcher_args: vec![],
            delivery: Delivery::ConfigFile {
                flag: "--config".into(),
            },
            health_path: "/health".into(),
            default_stop_grace_ms: 30_000,
            default_env: BTreeMap::new(),
            host_param: Some(ParamPath::section("server", "host")),
            port_param: Some(ParamPath::section("server", "port")),
            default_host: "127.0.0.1".into(),
            default_port: 8000,
            check_args: vec!["--check".into()],
            config_export: None,
            secret_env_params: vec![],
            // wie Radiance: jedes Exemplar von `models` ist ein Modell mit seinem Schlüssel
            model_names: ModelNames::Instances {
                section: "models".into(),
                aliases: None,
                model: None,
            },
            own_model_switching: false,
        }
    }

    fn detect_in(&self, run: &dyn Runner) -> Result<Detection, DetectError> {
        MockAdapter.detect_in(run)
    }

    fn fingerprint(&self, install: &EngineInstallation) -> String {
        MockAdapter.fingerprint(install)
    }

    fn read_schema_in(
        &self,
        run: &dyn Runner,
        env: &BTreeMap<String, String>,
    ) -> Result<ParamSchema, SchemaReadError> {
        let out = run
            .engine(&["introspect", "--sections"], env, TIMEOUT)
            .map_err(|e| SchemaReadError {
                primary: e.to_string(),
                fallback: None,
            })?;
        ParamSchema::from_json(&out.stdout, SchemaSource::HelpOutput).map_err(|e| SchemaReadError {
            primary: e.to_string(),
            fallback: None,
        })
    }
}
