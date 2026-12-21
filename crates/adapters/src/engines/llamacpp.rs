//! Adapter für llama.cpp (ENG-031, Spec v1.12 §8): `llama-server` mit GGUF-Modellen.
//!
//! Geprüft am 17.12.2026 am Image `ghcr.io/ggml-org/llama.cpp:server-vulkan-v1.2.0`, ohne GPU:
//! - Modell über `--model`, Bereitschaft über `/health` (503 beim Laden, dann 200)
//! - `--version` endet mit 0 und schreibt auf die Fehlerausgabe: `version: 1.2.0-dev (build
//!   13368, commit …)` und `built with …`
//! - `--help` schreibt auf die Standardausgabe; ihre Form liest [`parse_llama_help`]
//! - `--flag=wert` wird abgelehnt, `--flag -1` angenommen
//! - eine Anfrage wird unter jedem Modellnamen beantwortet; `--alias` nimmt mehrere mit Komma
//! - SIGTERM beendet den Server in gut 1 s

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use infvr_core::catalog::ModelFormat;
use infvr_core::cmdline::ModelArg;
use infvr_core::engine::{AdapterProfile, Delivery, EngineInstallation};
use infvr_core::gateway::ModelNames;
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::{Value, json};

use super::{DetectError, Detection, EngineAdapter, SchemaReadError, ThroughputMetric};
use crate::run::Fingerprint;
use crate::runner::Runner;

const OVERLAY: &str = include_str!("../../assets/llamacpp-overlay.toml");
const RECIPE: &str = include_str!("../../assets/llamacpp-recipe.toml");
const TIMEOUT: Duration = Duration::from_secs(60);
/// Das Format in `modelldateien.toml`
const GGUF: &str = "gguf";

#[derive(Debug, Clone, Copy, Default)]
pub struct LlamaCppAdapter;

impl EngineAdapter for LlamaCppAdapter {
    fn profile(&self) -> AdapterProfile {
        AdapterProfile {
            kind: "llamacpp".into(),
            title: "llama.cpp".into(),
            launcher_args: vec![],
            delivery: Delivery::Cli {
                model: ModelArg::Flag("--model".into()),
                separate_values: true,
            },
            health_path: "/health".into(),
            default_stop_grace_ms: 10_000,
            default_env: BTreeMap::new(),
            host_param: Some(ParamPath::top("--host")),
            port_param: Some(ParamPath::top("--port")),
            default_host: "127.0.0.1".into(),
            default_port: 9931,
            check_args: vec![],
            config_export: None,
            secret_env_params: vec![],
            model_names: ModelNames::Param {
                param: ParamPath::top("--alias"),
                comma_separated: true,
            },
            own_model_switching: false,
        }
    }

    fn detect_in(&self, run: &dyn Runner) -> Result<Detection, DetectError> {
        let out = run.engine(&["--version"], &BTreeMap::new(), TIMEOUT)?;
        let text = format!("{}\n{}", out.stderr, out.stdout);
        let line = |start: &str| text.lines().find_map(|l| l.trim().strip_prefix(start));
        let (Some(version), Some(_)) = (line("version: "), line("built with ")) else {
            return Err(DetectError::NotThisEngine {
                program: run.describe(),
                cause: format!(
                    "keine Versionsangabe von llama.cpp (letzte Zeile: {:?})",
                    out.last_line()
                ),
            });
        };
        // Das Image nennt in der Marke die veröffentlichte Version, das Programm hängt „-dev“ an.
        let tagged = run
            .local_program()
            .is_none()
            .then(|| run.describe())
            .and_then(|image| {
                let (_, tag) = image.rsplit_once(':')?;
                let (_, version) = tag.rsplit_once("-v")?;
                infvr_core::prereq::extract_version(version)
            });
        let version = tagged.unwrap_or_else(|| {
            version
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string()
        });
        Ok(Detection { version })
    }

    fn fingerprint(&self, install: &EngineInstallation) -> String {
        Fingerprint::default()
            .with(install.program.as_bytes())
            .with_file_meta(Path::new(&install.program))
            .hex()
    }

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
        if !out.success() {
            return Err(fail(format!(
                "--help endete mit Exit-Code {:?}: {}",
                out.code,
                out.last_line()
            )));
        }
        let schema = parse_llama_help(&out.stdout).map_err(fail)?;
        // llama-cli und die übrigen Programme von llama.cpp haben dieselbe Form der Hilfe
        if schema.find("", "--port").is_none() {
            return Err(fail(
                "die Hilfeausgabe kennt --port nicht – gebraucht wird das Programm llama-server"
                    .into(),
            ));
        }
        Ok(schema)
    }

    fn default_overlay(&self) -> Option<&'static str> {
        Some(OVERLAY)
    }

    fn default_recipe(&self) -> Option<&'static str> {
        Some(RECIPE)
    }

    // README: „LLM inference of F16 and quantized models“ im Format GGUF. Dieselbe Angabe wie
    // in `modelldateien.toml`, damit der Katalog jedes Modell einmal zählt (ENG-031/AK4).
    fn model_formats(&self) -> Vec<ModelFormat> {
        crate::catalog::known_files()
            .iter()
            .filter(|k| k.id == GGUF)
            .map(|k| k.model_format())
            .collect()
    }

    // Belegt an tools/server/README.md (gelesen 21.12.2026): `GET /slots` meldet
    // `n_ctx` je Slot – auch, wenn `--fit` die Länge ohne gesetztes `--ctx-size`
    // bestimmt hat. Der Endpunkt ist voreingestellt, `--no-slots` schaltet ihn ab.
    fn context_path(&self) -> Option<&'static str> {
        Some("/slots")
    }

    // Belegt am Image: Zähler unter `/metrics`, nur mit `--metrics`.
    fn throughput_metric(&self) -> Option<ThroughputMetric> {
        Some(ThroughputMetric {
            path: "/metrics",
            counter: "llamacpp:tokens_predicted_total",
        })
    }

    fn start_hints(&self, settings: &LaunchSettings) -> Vec<String> {
        offload_hints(settings)
    }
}

/// Einstellungen, mit denen ein Teil des Modells auf der CPU rechnen kann (ENG-031/AK3).
/// Bedeutung nach der Hilfeausgabe 1.2.0: `--n-gpu-layers` nimmt eine Zahl, `auto` (Vorgabe)
/// oder `all`.
fn offload_hints(settings: &LaunchSettings) -> Vec<String> {
    let value = |name: &str| settings.get(&ParamPath::top(name));
    let text = |name: &str| {
        value(name).map(|v| match v {
            Value::String(s) => s.trim().to_string(),
            other => other.to_string(),
        })
    };
    let above_zero = |name: &str| {
        text(name)
            .and_then(|t| t.parse::<i64>().ok())
            .is_some_and(|n| n > 0)
    };
    let mut hints = Vec::new();
    if text("--device").as_deref() == Some("none") {
        return vec!["--device none: Das ganze Modell rechnet auf der CPU".into()];
    }
    let layers = text("--n-gpu-layers");
    match layers.as_deref() {
        Some("all") => {}
        Some("0") => {
            return vec!["--n-gpu-layers 0: Das ganze Modell rechnet auf der CPU".into()];
        }
        Some(n) if n.parse::<u32>().is_ok() => hints.push(format!(
            "--n-gpu-layers {n}: Hat das Modell mehr Schichten, rechnet der Rest auf der CPU; „all“ lagert alle auf die GPU aus"
        )),
        _ => hints.push(
            "--n-gpu-layers nicht auf „all“: llama.cpp lagert nur so viele Schichten auf die GPU aus, wie in den freien Speicher passen; der Rest rechnet auf der CPU".into(),
        ),
    }
    if value("--cpu-moe") == Some(&Value::Bool(true)) {
        hints.push("--cpu-moe: Die Gewichte der Experten (MoE) bleiben auf der CPU".into());
    }
    for (name, what) in [
        ("--n-cpu-moe", "der Experten (MoE)"),
        ("--n-cpu-ffn", "der FFN"),
    ] {
        if above_zero(name) {
            hints.push(format!(
                "{name}: Die Gewichte {what} der ersten Schichten bleiben auf der CPU"
            ));
        }
    }
    if value("--kv-offload") == Some(&Value::Bool(false)) {
        hints.push("--no-kv-offload: Der KV-Cache bleibt im Arbeitsspeicher".into());
    }
    hints
}

// --- Hilfeausgabe -------------------------------------------------------------------------

/// Spalte, ab der der Hilfetext steht; ein längerer Aufruf steht allein auf seiner Zeile
/// (`common_arg::to_string` in `common/arg.cpp`).
const HELP_COLUMN: usize = 40;

/// Argumente, die nur etwas ausgeben und keinen Server starten
const PRINT_ONLY: [&str; 5] = [
    "--usage",
    "--version",
    "--cache-list",
    "--completion-bash",
    "--list-devices",
];

/// Wörter nach „default:“, die keinen Wert nennen
const NO_VALUE: [&str; 8] = [
    "none", "unused", "unset", "disabled", "enabled", "random", "same", "empty",
];

/// Liest die Hilfeausgabe von `llama-server` (Form in Spec v1.12 §8).
pub fn parse_llama_help(text: &str) -> Result<ParamSchema, String> {
    let mut blocks: Vec<(String, Vec<String>)> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if line.starts_with("-----") {
            open = false;
        } else if line.starts_with('-') {
            let chars: Vec<char> = line.chars().collect();
            let gap = chars.get(HELP_COLUMN - 3..HELP_COLUMN);
            let (call, help) = if gap.is_some_and(|g| g.iter().all(|c| *c == ' ')) {
                let (call, help) = chars.split_at(HELP_COLUMN);
                (call.iter().collect(), vec![help.iter().collect()])
            } else {
                (line.to_string(), Vec::new())
            };
            blocks.push((call, help));
            open = true;
        } else if open && let Some((_, help)) = blocks.last_mut() {
            help.push(line.trim().to_string());
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    let params: Vec<ParamDef> = blocks
        .iter()
        .filter_map(|(call, help)| param(call, help))
        .filter(|p| {
            let names: Vec<String> = p.spellings().map(str::to_string).collect();
            !names.iter().any(|n| seen.contains(n)) && {
                seen.extend(names);
                true
            }
        })
        .collect();
    if params.is_empty() {
        return Err("die Ausgabe enthält keine erkennbaren Parameter".into());
    }
    let schema = ParamSchema {
        source: SchemaSource::HelpOutput,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params,
        }],
    };
    schema.validate().map_err(|e| e.to_string())?;
    Ok(schema)
}

/// Schreibweisen und Werthinweis eines Aufrufs: `-c,    --ctx-size N`.
fn spellings(call: &str) -> (Vec<&str>, &str) {
    let mut names = Vec::new();
    let mut rest = call.trim();
    while rest.starts_with('-') {
        let end = rest
            .find(|c: char| c == ',' || c.is_whitespace())
            .unwrap_or(rest.len());
        let (name, tail) = rest.split_at(end);
        names.push(name);
        let Some(more) = tail.strip_prefix(',') else {
            rest = tail.trim();
            break;
        };
        rest = more.trim();
    }
    (names, rest)
}

/// Trennt die verneinten Schreibweisen ab: Sie stehen hinter den übrigen, kurze zuerst
/// (`-kvo, --kv-offload, -nkvo, --no-kv-offload`).
fn split_negations<'a>(names: &[&'a str]) -> (Vec<&'a str>, Vec<&'a str>) {
    let long = |n: &&str| n.starts_with("--");
    let Some(first) = names
        .iter()
        .position(|n| n.starts_with("--no-"))
        .filter(|i| names.iter().take(*i).any(long))
    else {
        return (names.to_vec(), Vec::new());
    };
    let short = names
        .iter()
        .take(first)
        .rev()
        .take_while(|n| !long(n))
        .count();
    let (yes, no) = names.split_at(first - short);
    (yes.to_vec(), no.to_vec())
}

fn param(call: &str, help: &[String]) -> Option<ParamDef> {
    let (names, hint) = spellings(call);
    let text = help.join("\n").trim().to_string();
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.starts_with("the argument has been removed")
        || names.iter().any(|n| PRINT_ONLY.contains(n))
    {
        return None;
    }
    let (yes, no) = split_negations(&names);
    // common/preset.cpp: „use the last arg as the main arg (i.e. --long-form)“
    let (name, aliases) = yes.split_last()?;
    let stated = stated_default(&flat);
    let value_type = value_type(hint, help, stated.as_deref(), no.last().copied());
    let default = stated.and_then(|d| typed_default(&value_type, &d));
    let mut def = ParamDef::new(*name, value_type)
        .with_aliases(aliases)
        .with_help(text);
    def.default = default;
    def.deprecated = flat.to_lowercase().starts_with("deprecated");
    Some(def)
}

/// Der Wert nach `default:`, sofern er aus einem Wort besteht.
fn stated_default(flat: &str) -> Option<String> {
    flat.split("default:").skip(1).find_map(|tail| {
        let tail = tail.trim_start();
        let end = tail
            .find(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')'))
            .unwrap_or(tail.len());
        let (word, after) = tail.split_at(end);
        let word = word.trim_matches(['\'', '"']);
        let single = after.is_empty() || after.starts_with([')', ';']);
        (!word.is_empty() && (single || word.parse::<f64>().is_ok())).then(|| word.to_string())
    })
}

fn choices_of(hint: &str, help: &[String]) -> Option<Vec<String>> {
    let split = |inner: &str, by: char| -> Option<Vec<String>> {
        let items: Vec<String> = inner.split(by).map(|s| s.trim().to_string()).collect();
        (items.len() > 1
            && items
                .iter()
                .all(|i| !i.is_empty() && !i.contains(char::is_whitespace)))
        .then_some(items)
    };
    let inner = |open: char, close: char| hint.strip_prefix(open)?.strip_suffix(close);
    if let Some(i) = inner('{', '}') {
        return split(i, ',');
    }
    if let Some(i) = inner('[', ']')
        .or_else(|| inner('<', '>'))
        .filter(|i| i.contains('|'))
    {
        return split(i, '|');
    }
    // „allowed values: a, b,“ bis zur nächsten Klammer
    let start = help.iter().position(|l| l.starts_with("allowed values:"))?;
    let listed: String = help
        .iter()
        .skip(start)
        .take_while(|l| !l.starts_with('('))
        .map(|l| l.trim_start_matches("allowed values:"))
        .collect::<Vec<_>>()
        .join(" ");
    split(&listed, ',')
}

/// Werte einer Aufzählung `- name: Erklärung`
fn bullets(help: &[String]) -> Vec<String> {
    help.iter()
        .filter_map(|l| {
            let (name, _) = l.strip_prefix("- ")?.split_once(": ")?;
            let name = name.trim_end_matches(" (default)");
            (!name.contains(char::is_whitespace)).then(|| name.to_string())
        })
        .collect()
}

fn value_type(
    hint: &str,
    help: &[String],
    stated: Option<&str>,
    negation: Option<&str>,
) -> ValueType {
    if hint.is_empty() {
        return ValueType::Bool {
            negation: negation.map(str::to_string),
        };
    }
    if let Some(choices) = choices_of(hint, help) {
        return ValueType::Enum { choices };
    }
    if matches!(hint, "TYPE" | "MODE" | "FORMAT") {
        // nur, wenn die Aufzählung vollständig wirkt: Die Vorgabe steht darin
        let choices = bullets(help);
        if choices.len() > 1 && stated.is_none_or(|d| choices.iter().any(|c| c == d)) {
            return ValueType::Enum { choices };
        }
        return ValueType::String;
    }
    let upper = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_uppercase());
    let words: Vec<&str> = hint.split(' ').collect();
    if words.len() > 1 && words.iter().all(|w| upper(w)) {
        // zwei Argumente: `--control-vector-layer-range START END`
        return ValueType::StringList;
    }
    if matches!(hint, "F" | "P") {
        return ValueType::Float;
    }
    if !hint.contains(',')
        && let Some(d) = stated
    {
        if d.parse::<i64>().is_ok() {
            return ValueType::Integer;
        }
        if d.parse::<f64>().is_ok_and(f64::is_finite) {
            return ValueType::Float;
        }
    }
    // Zahl ohne genannte Vorgabe, oder auch ein Wort (`--n-gpu-layers N`: „auto“, „all“)
    if matches!(hint, "N" | "L" | "INDEX" | "SEED" | "SECONDS") {
        return ValueType::Any;
    }
    ValueType::String
}

fn typed_default(value_type: &ValueType, stated: &str) -> Option<Value> {
    match value_type {
        ValueType::Bool { .. } => match stated {
            "enabled" | "true" => Some(json!(true)),
            "disabled" | "false" => Some(json!(false)),
            _ => None,
        },
        ValueType::Integer => stated.parse::<i64>().ok().map(Value::from),
        ValueType::Float => stated
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number),
        ValueType::Enum { choices } => choices
            .iter()
            .find(|c| *c == stated)
            .map(|c| Value::String(c.clone())),
        ValueType::StringList | ValueType::JsonObject => None,
        ValueType::String | ValueType::Any => {
            (!NO_VALUE.contains(&stated)).then(|| Value::String(stated.to_string()))
        }
    }
}
