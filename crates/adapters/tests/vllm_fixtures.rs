//! Schema, Hilfeausgabe und Zuordnungsdatei gegen festgehaltene Daten einer echten
//! vLLM-Installation (0.34.0, erhoben in Stufe 2). Läuft ohne vLLM.
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_adapters::engines::{EngineAdapter, VllmAdapter};
use infvr_core::help_parser::parse_argparse_help;
use infvr_core::overlay::{Overlay, UNCATEGORIZED_ID, group};
use infvr_core::prereq::Recipe;
use infvr_core::recipe::{PlanValues, plan, read_latest};
use infvr_core::schema::{ParamSchema, SchemaSource, ValueType};
use serde_json::json;

const SCHEMA: &str = include_str!("fixtures/vllm-0.34.0-schema.json");
const HELP: &str = include_str!("fixtures/vllm-0.34.0-help-all.txt");

fn schema() -> ParamSchema {
    ParamSchema::from_json(SCHEMA, SchemaSource::Introspection).unwrap()
}

/// ENG-003/AK3 an echten Daten: Name, Aliasse, Typ, Standard, Beschreibung je Flag.
#[test]
fn eng_003_ak3_echtes_vllm_schema() {
    let s = schema();
    assert_eq!(s.param_count(), 327);
    let port = s.find("", "--port").unwrap();
    assert_eq!(port.value_type, ValueType::Integer);
    assert_eq!(port.default, Some(json!(8000)));
    assert!(!port.help.is_empty());
    assert_eq!(
        s.find("", "--enable-prefix-caching").unwrap().value_type,
        ValueType::Bool {
            negation: Some("--disable-prefix-caching".into())
        }
    );
    assert!(matches!(
        s.find("", "--dtype").unwrap().value_type,
        ValueType::Enum { .. }
    ));
    assert_eq!(
        s.find("", "--override-generation-config")
            .unwrap()
            .value_type,
        ValueType::JsonObject
    );
}

/// ENG-003/AK2 an echten Daten: Der Ersatzweg über `--help=all` findet dieselben Flags.
#[test]
fn eng_003_ak2_ersatzweg_mit_echter_hilfe() {
    let full = schema();
    let help = parse_argparse_help(HELP, SchemaSource::HelpOutputFallback).unwrap();
    assert!(help.param_count() >= 320, "{}", help.param_count());
    for p in &help.sections[0].params {
        assert!(
            full.find("", &p.name).is_some(),
            "{} fehlt im Schema",
            p.name
        );
    }
    assert_eq!(
        help.find("", "--enable-prefix-caching").unwrap().value_type,
        ValueType::Bool {
            negation: Some("--disable-prefix-caching".into())
        }
    );
    assert_eq!(
        help.find("", "--dtype").unwrap().value_type,
        full.find("", "--dtype").unwrap().value_type
    );
    assert_eq!(help.find("", "--port").unwrap().default, Some(json!(8000)));
}

/// FLAG-012/AK1, AK4 an echten Daten: Jeder Eintrag der mitgelieferten Zuordnungsdatei
/// kommt im Schema vor; alles andere bleibt unter „Nicht zugeordnet" bedienbar.
#[test]
fn flag_012_ak1_ak4_zuordnung_passt_zu_vllm() {
    let s = schema();
    let overlay = Overlay::from_toml(VllmAdapter.default_overlay().unwrap()).unwrap();
    let grouping = group(&s, Some(&overlay));
    assert!(grouping.warnings.is_empty(), "{:?}", grouping.warnings);
    let total: usize = grouping.groups.iter().map(|g| g.params.len()).sum();
    assert_eq!(total, s.param_count());
    // Die erste Gruppe ist die Server-Gruppe (E-049): Erreichbarkeit und Schlüssel,
    // gültig für den ganzen Prozess, nicht für ein einzelnes Modell.
    assert_eq!(grouping.groups[0].id, "server");
    assert_eq!(grouping.groups[0].title, "Server");
    assert!(!grouping.groups[0].hint.is_empty());
    assert_eq!(grouping.groups[0].params[0].name, "--host");
    assert_eq!(grouping.groups.last().unwrap().id, UNCATEGORIZED_ID);
}

/// Indexseite der ROCm-Pakete von vLLM, gesichert am 09.12.2026.
const ROCM_INDEX: &str = include_str!("fixtures/vllm-rocm-index-2026-12-09.html");

/// ENG-018/AK1: Die Vorlage für vLLM nennt je Variante die Abfrage der neuesten Version,
/// woher die Auskunft stammt und wo die Änderungen stehen. ENG-022/AK1, AK2: Jede
/// Variante setzt die Version in ihren Bezugsbefehl ein. Das Muster der ROCm-Variante
/// liest die echte Indexseite und lässt Vorabstände aus.
#[test]
fn eng_018_ak1_eng_022_ak2_vorlage_fuer_vllm() {
    let recipe = Recipe::from_toml(VllmAdapter.default_recipe().unwrap()).unwrap();
    assert_eq!(recipe.variants.len(), 3);
    let values = PlanValues {
        version: Some("0.34.0".into()),
        ..PlanValues::default()
    };
    for v in &recipe.variants {
        let latest = v
            .latest
            .as_ref()
            .unwrap_or_else(|| panic!("Variante {} nennt keine Abfrage", v.id));
        assert!(
            !latest.run.is_empty() && !latest.source.is_empty(),
            "{latest:?}"
        );
        assert!(latest.changes.starts_with("https://"), "{latest:?}");
        assert!(v.takes_version(), "Variante {} ohne Versionsangabe", v.id);
        let planned = plan(&recipe, &v.id, "/ziel", false, &values).unwrap();
        assert_eq!(planned.version.as_deref(), Some("0.34.0"));
        assert!(
            planned
                .steps
                .iter()
                .any(|s| s.line.contains("vllm==0.34.0")),
            "{planned:?}"
        );
    }

    let rocm = recipe.variants.iter().find(|v| v.id == "rocm").unwrap();
    let extract = &rocm.latest.as_ref().unwrap().extract;
    assert_eq!(read_latest(extract, ROCM_INDEX).unwrap(), "0.35.0");
    let with_newer_preview = format!(
        "{ROCM_INDEX}\n<a href=\"x\">vllm-0.36.0rc1.dev7%2Bgabc.rocm101-cp314-cp314-manylinux_2_34_x86_64.whl</a>"
    );
    assert_eq!(
        read_latest(extract, &with_newer_preview).unwrap(),
        "0.35.0",
        "Vorabstände zählen nicht"
    );
    assert!(read_latest(extract, "<html>Wartung</html>").is_err());

    // Eingaben der ROCm-Variante: Paketstand und dazu passende Python-Version
    let planned = plan(&recipe, "rocm", "/ziel", false, &values).unwrap();
    let lines: Vec<&str> = planned.steps.iter().map(|s| s.line.as_str()).collect();
    assert!(lines[0].contains("--python 3.14"), "{lines:?}");
    assert!(
        lines[1].contains("https://wheels.vllm.ai/rocm/0.34.0/rocm101"),
        "{lines:?}"
    );
    let older = PlanValues {
        version: Some("0.18.0".into()),
        inputs: [("rocm", "rocm700"), ("python", "3.12")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    };
    let planned = plan(&recipe, "rocm", "/ziel", false, &older).unwrap();
    assert!(planned.steps[0].line.contains("--python 3.12"));
    assert!(
        planned.steps[1]
            .line
            .contains("vllm==0.18.0 --extra-index-url https://wheels.vllm.ai/rocm/0.18.0/rocm700")
    );
}

/// GW-003 (Details, Spec v1.6 §13.1): vLLM nimmt Modellnamen über `--served-model-name`;
/// am Schema von 0.34.0 belegt: Der Parameter nimmt mehrere Werte („If multiple names are
/// provided, the server will respond to any of the provided names“).
#[test]
fn gw_003_namensparameter_von_vllm() {
    use infvr_core::gateway::ModelNames;
    use infvr_core::settings::ParamPath;
    let profile = VllmAdapter.profile();
    let ModelNames::Param { param, .. } = &profile.model_names else {
        panic!("{:?}", profile.model_names)
    };
    assert_eq!(param, &ParamPath::top("--served-model-name"));
    let def = schema().find("", "--served-model-name").unwrap().clone();
    assert_eq!(def.value_type, ValueType::StringList);
    assert!(def.help.contains("multiple names"));
    assert!(!profile.own_model_switching);
    assert!(
        VllmAdapter
            .single_model_values(&Default::default())
            .is_empty()
    );
}
