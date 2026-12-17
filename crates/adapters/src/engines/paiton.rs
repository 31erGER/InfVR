//! Adapter für Paiton (ENG-029, Spec v1.10 §3): ein Image mit eigenem Startprogramm, dessen
//! Argumente die Parameter der Engine sind. Paiton läuft nur im Container; das Modell steckt
//! im Image.
//!
//! Geprüft am 13.12.2026 am Startskript `models/Qwen4-35B-A3B/run-qwen4-35b.sh`: kein
//! Entrypoint gesetzt, das Startprogramm lauscht im Container an Port 8000, Argumente folgen
//! dem Image. Ungeprüft: Hilfeausgabe des Startprogramms und der Pfad der
//! Bereitschaftsprüfung (vLLM-Server, `/health` wie bei vLLM angenommen).

use std::collections::BTreeMap;
use std::time::Duration;

use infvr_core::cmdline::ModelArg;
use infvr_core::engine::{AdapterProfile, Delivery, EngineInstallation};
use infvr_core::gateway::ModelNames;
use infvr_core::help_parser::parse_argparse_help;
use infvr_core::schema::{ParamSchema, SchemaSource};

use super::{DetectError, Detection, EngineAdapter, SchemaReadError};
use crate::run::Fingerprint;
use crate::runner::Runner;

const RECIPE: &str = include_str!("../../assets/paiton-recipe.toml");
const TIMEOUT: Duration = Duration::from_secs(60);
/// Kennzeichen der Hilfeausgabe des Startprogramms
const MARK: &str = "--weights";

#[derive(Debug, Clone, Copy, Default)]
pub struct PaitonAdapter;

impl EngineAdapter for PaitonAdapter {
    fn profile(&self) -> AdapterProfile {
        AdapterProfile {
            kind: "paiton".into(),
            title: "Paiton".into(),
            launcher_args: vec![],
            delivery: Delivery::Cli {
                model: ModelArg::None,
                separate_values: false,
            },
            health_path: "/health".into(),
            default_stop_grace_ms: 30_000,
            default_env: BTreeMap::new(),
            // Adresse und Port wählt das Startskript auf dem Rechner; im Container gilt 8000
            host_param: None,
            port_param: None,
            default_host: "127.0.0.1".into(),
            default_port: 8000,
            check_args: vec![],
            config_export: None,
            secret_env_params: vec![],
            model_names: ModelNames::ModelRef,
            own_model_switching: false,
        }
    }

    /// Erkennt das Startprogramm an seiner Hilfeausgabe, sonst am Namen des Images; nur im
    /// Container. Version ist die Marke des Images.
    fn detect_in(&self, run: &dyn Runner) -> Result<Detection, DetectError> {
        if run.local_program().is_some() {
            return Err(DetectError::NotThisEngine {
                program: run.describe(),
                cause: "Paiton läuft nur als Image (Laufzeit „Container“)".into(),
            });
        }
        let name = run.describe();
        let help_ok = run
            .engine(&["--help"], &BTreeMap::new(), TIMEOUT)
            .map(|out| out.stdout.contains(MARK))
            .unwrap_or(false);
        if help_ok || name.contains("paiton") {
            let version = name
                .rsplit_once(':')
                .map(|(_, tag)| tag.to_string())
                .filter(|t| !t.contains('/'))
                .unwrap_or_default();
            return Ok(Detection { version });
        }
        Err(DetectError::NotThisEngine {
            program: name,
            cause: format!("kein Paiton-Image (Hilfeausgabe ohne {MARK})"),
        })
    }

    fn fingerprint(&self, install: &EngineInstallation) -> String {
        Fingerprint::default()
            .with(install.program.as_bytes())
            .hex()
    }

    /// Hauptweg: Hilfeausgabe des Startprogramms; ohne sie greift die Parameterliste des
    /// Rezepts (ENG-029/AK3, im Dienst).
    fn read_schema_in(
        &self,
        run: &dyn Runner,
        env: &BTreeMap<String, String>,
    ) -> Result<ParamSchema, SchemaReadError> {
        let fail = |primary: String| SchemaReadError {
            primary,
            fallback: None,
        };
        let out = run
            .engine(&["--help"], env, TIMEOUT)
            .map_err(|e| fail(e.to_string()))?;
        if !out.success() || !out.stdout.contains(MARK) {
            return Err(fail(format!(
                "--help des Startprogramms nicht auswertbar (Exit-Code {:?}): {}",
                out.code,
                out.last_line()
            )));
        }
        parse_argparse_help(&out.stdout, SchemaSource::HelpOutput).map_err(|e| fail(e.to_string()))
    }

    fn default_recipe(&self) -> Option<&'static str> {
        Some(RECIPE)
    }
}
