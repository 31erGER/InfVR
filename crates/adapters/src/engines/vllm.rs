//! Adapter für vLLM (ENG-004).
//!
//! Geprüft an vLLM 0.34.0 (Container-Umgebung Stufe 2):
//! - Startbefehl `vllm serve <modell> [flags]`, Bereitschaft über `/health`
//! - `--shutdown-timeout` steht standardmäßig auf 0 s; 10 s Frist sind nicht kürzer
//! - Das Programm ist ein Python-Startskript (`#!…/python`); die Version steht in den
//!   Paketmetadaten und lässt sich ohne Laden von vLLM lesen (0,4 s statt 30 s)
//! - Schema: argparse-Objekt aus `make_arg_parser` (Skript `vllm_introspect.py`),
//!   ersatzweise `vllm serve --help=all`

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use deck_core::cmdline::ModelArg;
use deck_core::engine::{AdapterProfile, Delivery, EngineInstallation};
use deck_core::help_parser::parse_argparse_help;
use deck_core::schema::{ParamSchema, SchemaSource};
use deck_core::settings::ParamPath;

use super::{DetectError, Detection, EngineAdapter, SchemaReadError};
use crate::run::{Fingerprint, RunError, run_capture};

const INTROSPECT: &str = include_str!("vllm_introspect.py");
const MARKER: &str = "@@VLLM_DECK_SCHEMA@@";
const OVERLAY: &str = include_str!("../../assets/vllm-overlay.toml");
const RECIPE: &str = include_str!("../../assets/vllm-recipe.toml");
const DETECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Der Aufbau des Parsers lädt vLLM samt torch; ohne GPU dauerte das bis zu 50 s.
const SCHEMA_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, Default)]
pub struct VllmAdapter;

/// Interpreter aus der Shebang-Zeile des Startskripts, z. B. `["/opt/venv/bin/python"]`
/// oder `["/usr/bin/env", "python3"]`.
pub fn interpreter_of(program: &Path) -> Result<Vec<String>, DetectError> {
    let name = program.display().to_string();
    let bytes = std::fs::read(program).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => DetectError::Run(RunError::NotFound(name.clone())),
        _ => DetectError::NotThisEngine {
            program: name.clone(),
            cause: format!("nicht lesbar: {e}"),
        },
    })?;
    let first = bytes.split(|b| *b == b'\n').next().unwrap_or_default();
    let line = String::from_utf8_lossy(first);
    match line.strip_prefix("#!") {
        Some(rest) if rest.contains("python") => {
            Ok(rest.split_whitespace().map(str::to_string).collect())
        }
        _ => Err(DetectError::NotThisEngine {
            program: name,
            cause: "kein Python-Startskript von vLLM (erwartet wird z. B. <venv>/bin/vllm)".into(),
        }),
    }
}

fn run_python(
    interpreter: &[String],
    args: &[&str],
    env: &BTreeMap<String, String>,
    timeout: Duration,
) -> Result<crate::run::Captured, RunError> {
    let Some((program, fixed)) = interpreter.split_first() else {
        return Err(RunError::NotFound("Python-Interpreter".into()));
    };
    let mut all: Vec<&str> = fixed.iter().map(String::as_str).collect();
    all.extend_from_slice(args);
    run_capture(Path::new(program), &all, env, timeout)
}

/// `RECORD` der installierten vLLM-Distribution in der Umgebung des Interpreters.
fn record_file(interpreter: &[String]) -> Option<PathBuf> {
    let python = PathBuf::from(interpreter.first()?);
    let prefix = python.parent()?.parent()?.to_path_buf();
    let mut lib_dirs = Vec::new();
    for lib in ["lib", "lib64"] {
        let Ok(entries) = std::fs::read_dir(prefix.join(lib)) else {
            continue;
        };
        for e in entries.flatten() {
            lib_dirs.push(e.path().join("site-packages"));
            lib_dirs.push(e.path().join("dist-packages"));
        }
    }
    lib_dirs.into_iter().find_map(|dir| {
        std::fs::read_dir(&dir).ok()?.flatten().find_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (name.starts_with("vllm-") && name.ends_with(".dist-info"))
                .then(|| e.path().join("RECORD"))
                .filter(|p| p.is_file())
        })
    })
}

impl VllmAdapter {
    /// Ersatzweg: Schema aus `vllm serve --help=all` (ENG-003/AK2).
    pub fn schema_from_help(&self, install: &EngineInstallation) -> Result<ParamSchema, String> {
        let out = run_capture(
            Path::new(&install.program),
            &["serve", "--help=all"],
            &install.default_env,
            SCHEMA_TIMEOUT,
        )
        .map_err(|e| e.to_string())?;
        if !out.success() {
            return Err(format!("Exit-Code {:?}: {}", out.code, out.last_line()));
        }
        parse_argparse_help(&out.stdout, SchemaSource::HelpOutputFallback)
            .map_err(|e| e.to_string())
    }

    /// Hauptweg: argparse-Objekt auslesen (ENG-003/AK1).
    pub fn schema_from_introspection(
        &self,
        install: &EngineInstallation,
    ) -> Result<ParamSchema, String> {
        let interpreter = interpreter_of(Path::new(&install.program)).map_err(|e| e.to_string())?;
        let out = run_python(
            &interpreter,
            &["-c", INTROSPECT],
            &install.default_env,
            SCHEMA_TIMEOUT,
        )
        .map_err(|e| e.to_string())?;
        let line = out
            .stdout
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix(MARKER))
            .ok_or_else(|| {
                format!(
                    "kein Ergebnis (Exit-Code {:?}): {}",
                    out.code,
                    out.last_line()
                )
            })?;
        ParamSchema::from_json(line, SchemaSource::Introspection).map_err(|e| e.to_string())
    }
}

impl EngineAdapter for VllmAdapter {
    fn profile(&self) -> AdapterProfile {
        AdapterProfile {
            kind: "vllm".into(),
            title: "vLLM".into(),
            launcher_args: vec!["serve".into()],
            delivery: Delivery::Cli {
                model: ModelArg::Positional,
            },
            health_path: "/health".into(),
            default_stop_grace_ms: 10_000,
            default_env: BTreeMap::new(),
            host_param: Some(ParamPath::top("--host")),
            port_param: Some(ParamPath::top("--port")),
            default_host: "127.0.0.1".into(),
            default_port: 8000,
            check_args: vec![],
            // geprüft an vLLM 0.34.0: `vllm serve --config <datei.yaml>` (load_config_file)
            config_export: Some("model".into()),
        }
    }

    fn detect(&self, program: &Path) -> Result<Detection, DetectError> {
        let interpreter = interpreter_of(program)?;
        let out = run_python(
            &interpreter,
            &[
                "-c",
                "import importlib.metadata as m; print(m.version('vllm'))",
            ],
            &BTreeMap::new(),
            DETECT_TIMEOUT,
        )?;
        let version = out.stdout.trim().to_string();
        if out.success() && !version.is_empty() {
            Ok(Detection { version })
        } else {
            Err(DetectError::NotThisEngine {
                program: program.display().to_string(),
                cause: format!(
                    "vLLM ist in der Umgebung von {} nicht installiert ({})",
                    interpreter.join(" "),
                    out.last_line()
                ),
            })
        }
    }

    fn fingerprint(&self, install: &EngineInstallation) -> String {
        let program = Path::new(&install.program);
        let fp = Fingerprint::default().with(install.program.as_bytes());
        match interpreter_of(program)
            .ok()
            .as_deref()
            .and_then(record_file)
        {
            Some(record) => fp.with_file(&record),
            None => fp.with_file_meta(program),
        }
        .hex()
    }

    fn read_schema(&self, install: &EngineInstallation) -> Result<ParamSchema, SchemaReadError> {
        let primary = match self.schema_from_introspection(install) {
            Ok(schema) => return Ok(schema),
            Err(e) => format!("strukturiert: {e}"),
        };
        self.schema_from_help(install)
            .map_err(|fallback| SchemaReadError {
                primary,
                fallback: Some(fallback),
            })
    }

    fn default_overlay(&self) -> Option<&'static str> {
        Some(OVERLAY)
    }

    // vLLM lädt Modelle über huggingface_hub (in 0.34.0 als Abhängigkeit installiert).
    fn uses_hf_cache(&self) -> bool {
        true
    }

    fn default_recipe(&self) -> Option<&'static str> {
        Some(RECIPE)
    }
}
