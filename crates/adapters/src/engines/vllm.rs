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

use infvr_core::catalog::{ModelFormat, hf_folder_format};
use infvr_core::cmdline::ModelArg;
use infvr_core::engine::{AdapterProfile, Delivery, EngineInstallation};
use infvr_core::gateway::ModelNames;
use infvr_core::help_parser::parse_argparse_help;
use infvr_core::schema::{ParamSchema, SchemaSource};
use infvr_core::secrets::secret_ref;
use infvr_core::settings::{LaunchSettings, ParamPath};
use infvr_core::vram::{MaxModelLen, VramInputs, parse_max_model_len};
use serde_json::Value;

use super::{DetectError, Detection, EngineAdapter, SchemaReadError, ThroughputMetric};
use crate::run::{Fingerprint, RunError};
use crate::runner::Runner;

const INTROSPECT: &str = include_str!("vllm_introspect.py");
const MARKER: &str = "@@INFVR_SCHEMA@@";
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

/// Interpreter der Engine: lokal aus der ersten Zeile ihres Startskripts, im Container
/// `python3` des Images (ungeprüft, Spec v1.10 §10).
fn interpreter(run: &dyn Runner) -> Result<Vec<String>, DetectError> {
    match run.local_program() {
        Some(program) => interpreter_of(program),
        None => Ok(vec!["python3".into()]),
    }
}

fn run_python(
    run: &dyn Runner,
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
    run.tool(program, &all, env, timeout)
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
    pub fn schema_from_help(
        &self,
        run: &dyn Runner,
        env: &BTreeMap<String, String>,
    ) -> Result<ParamSchema, String> {
        let out = run
            .engine(&["serve", "--help=all"], env, SCHEMA_TIMEOUT)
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
        run: &dyn Runner,
        env: &BTreeMap<String, String>,
    ) -> Result<ParamSchema, String> {
        let interpreter = interpreter(run).map_err(|e| e.to_string())?;
        let out = run_python(run, &interpreter, &["-c", INTROSPECT], env, SCHEMA_TIMEOUT)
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
            // geprüft an vLLM 0.34.0: `vllm serve --config <datei.yaml>` (load_config_file)
            config_export: Some("model".into()),
            secret_env_params: vec![],
            // Schema 0.34.0: `--served-model-name` nimmt mehrere Namen (GW-003)
            model_names: ModelNames::Param {
                param: ParamPath::top("--served-model-name"),
                comma_separated: false,
            },
            own_model_switching: false,
        }
    }

    fn detect_in(&self, run: &dyn Runner) -> Result<Detection, DetectError> {
        let interpreter = interpreter(run)?;
        let out = run_python(
            run,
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
                program: run.describe(),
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

    fn read_schema_in(
        &self,
        run: &dyn Runner,
        env: &BTreeMap<String, String>,
    ) -> Result<ParamSchema, SchemaReadError> {
        let primary = match self.schema_from_introspection(run, env) {
            Ok(schema) => return Ok(schema),
            Err(e) => format!("strukturiert: {e}"),
        };
        self.schema_from_help(run, env)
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

    fn vram_inputs(
        &self,
        schema: &ParamSchema,
        settings: &LaunchSettings,
    ) -> Result<VramInputs, String> {
        vram_inputs(schema, settings)
    }

    // vLLM 0.34.0, `--help`: „Name or path of the Hugging Face model to use.“ Weitere
    // Formate (etwa GGUF) werden erst gemeldet, wenn sie belegt sind (Spec v1.2 §5).
    fn model_formats(&self) -> Vec<ModelFormat> {
        vec![hf_folder_format()]
    }

    // Belegt an vLLM 0.34.0 (Test-Image Stufe 2, 13.12.2026): `vllm/v1/metrics/loggers.py`
    // legt den Zähler `vllm:generation_tokens` („Number of generation tokens processed.“) mit
    // prometheus_client an; ausgegeben wird er als `vllm:generation_tokens_total` je
    // `engine` und `model_name`, am Server unter `/metrics`.
    fn throughput_metric(&self) -> Option<ThroughputMetric> {
        Some(ThroughputMetric {
            path: "/metrics",
            counter: "vllm:generation_tokens_total",
        })
    }
}

/// Flags, ohne die keine Schätzung möglich ist (RES-004/AK5).
const VRAM_REQUIRED: [&str; 4] = [
    "--max-model-len",
    "--dtype",
    "--kv-cache-dtype",
    "--gpu-memory-utilization",
];

/// Bedeutung der vLLM-Flags für die VRAM-Schätzung (RES-004/AK2). Ungesetzte Flags nehmen
/// den Standard laut Schema. Nachgelesen in vLLM 0.34.0: `--gpu-memory-utilization` ist
/// ohne Angabe 1.0 mit dem „extensible KV cache“ (Standard auf CUDA und ROCm), sonst 0.92.
fn vram_inputs(schema: &ParamSchema, settings: &LaunchSettings) -> Result<VramInputs, String> {
    let missing: Vec<&str> = VRAM_REQUIRED
        .iter()
        .copied()
        .filter(|name| schema.find("", name).is_none())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "Im Schema der Engine fehlen {}",
            missing.join(", ")
        ));
    }
    let value = |name: &str| -> Option<Value> {
        settings
            .get(&ParamPath::top(name))
            .filter(|v| secret_ref(v).is_none())
            .cloned()
            .or_else(|| schema.find("", name).and_then(|p| p.default.clone()))
            .filter(|v| !v.is_null())
    };
    let text = |name: &str| {
        value(name).map(|v| match v {
            Value::String(s) => s,
            other => other.to_string(),
        })
    };
    let number = |name: &str| {
        value(name).and_then(|v| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()))
    };
    let flag = |name: &str| {
        value(name).and_then(|v| v.as_bool().or_else(|| v.as_str().map(|s| s == "true")))
    };
    let count = |name: &str| number(name).map_or(1, |v| v.max(1.0) as u32);
    let extensible = flag("--enable-extensible-kv-cache").unwrap_or(true);
    Ok(VramInputs {
        max_model_len: value("--max-model-len").and_then(|v| parse_max_model_len(&v)),
        dtype: text("--dtype").unwrap_or_else(|| "auto".into()),
        kv_cache_dtype: text("--kv-cache-dtype").unwrap_or_else(|| "auto".into()),
        quantization: text("--quantization"),
        gpu_memory_utilization: number("--gpu-memory-utilization").unwrap_or(if extensible {
            1.0
        } else {
            0.92
        }),
        tensor_parallel_size: count("--tensor-parallel-size"),
        pipeline_parallel_size: count("--pipeline-parallel-size"),
        enforce_eager: flag("--enforce-eager").unwrap_or(false),
        kv_cache_memory_bytes: value("--kv-cache-memory-bytes").and_then(|v| {
            match parse_max_model_len(&v) {
                Some(MaxModelLen::Tokens(bytes)) => Some(bytes),
                _ => None,
            }
        }),
    })
}
