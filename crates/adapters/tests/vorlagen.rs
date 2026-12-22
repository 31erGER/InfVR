//! Mitgelieferte Preset-Vorlagen gegen Solldateien (CMD-009; Spec v1.10 §6): Radiance gegen
//! das hinterlegte Schema der Hilfeausgabe 2.7.0, Paiton gegen die Parameterliste des Rezepts.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use infvr_adapters::assets::{RECOMMENDATIONS, TEMPLATES};
use infvr_adapters::engines::{
    self, EngineAdapter, LlamaCppAdapter, PaitonAdapter, parse_llama_help, parse_radiance_help,
};
use infvr_adapters::guardrail_store::BUNDLED;
use infvr_core::config_file::build_config_yaml;
use infvr_core::container::{ContainerFacts, ContainerInstall, Runtime, plan_container_launch};
use infvr_core::engine::{EngineInstallation, InstallOrigin, plan_launch};
use infvr_core::migration::DeviationKind;
use infvr_core::prereq::Recipe;
use infvr_core::recipe::recipe_schema;
use infvr_core::recommend::{RecommendationList, local_path};
use infvr_core::schema::ParamSchema;
use infvr_core::settings::{LaunchSettings, ParamPath};
use infvr_core::template::{PresetTemplate, TemplateFacts, instantiate};
use serde_json::json;

const HELP: &str = include_str!("fixtures/radiance-2.7.0-help.txt");
const LLAMA_HELP: &str = include_str!("fixtures/llama-server-1.2.0-help.txt");

fn soll(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/soll")
        .join(name)
}

/// Vergleicht mit der Solldatei; `INFVR_SOLL_SCHREIBEN=1` schreibt sie neu.
fn compare(name: &str, actual: &str) {
    let path = soll(name);
    if std::env::var("INFVR_SOLL_SCHREIBEN").is_ok_and(|v| v == "1") {
        std::fs::write(&path, format!("{}\n", actual.trim_end())).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Solldatei {} fehlt: {e}", path.display()));
    assert_eq!(
        expected.trim_end(),
        actual.trim_end(),
        "weicht von {} ab",
        path.display()
    );
}

fn templates() -> Vec<PresetTemplate> {
    TEMPLATES
        .iter()
        .flat_map(|(file, text)| PresetTemplate::all_from_toml(text, file).unwrap())
        .collect()
}

fn list() -> RecommendationList {
    RecommendationList::from_toml(RECOMMENDATIONS, "empfehlungen.toml").unwrap()
}

fn paiton_schema() -> (Recipe, ParamSchema) {
    let recipe = Recipe::from_toml(PaitonAdapter.default_recipe().unwrap()).unwrap();
    let v = recipe
        .variants
        .iter()
        .find(|v| v.id == "qwen4-35b")
        .unwrap();
    let schema = recipe_schema(&v.parameters).unwrap();
    (recipe, schema)
}

/// Befehl wie in `rezepte_container.rs`: feste Tatsachen, gepinntes Image.
fn paiton_line(settings: &LaunchSettings) -> String {
    let (recipe, schema) = paiton_schema();
    let v = recipe
        .variants
        .iter()
        .find(|v| v.id == "qwen4-35b")
        .unwrap();
    let inputs: BTreeMap<String, String> = v
        .inputs
        .iter()
        .map(|i| (i.id.clone(), i.default.replace("{home}", "/home/u")))
        .collect();
    let image = v
        .container
        .as_ref()
        .unwrap()
        .image
        .replace("{tag}", &inputs["tag"]);
    let c = ContainerInstall {
        program: "docker".into(),
        image: image.clone(),
        digest: "ghcr.io/eliovp/paiton-vllm-plugin@sha256:0000000000000000000000000000000000000000000000000000000000000001".into(),
        options: v.id.clone(),
        inputs: inputs.clone(),
        previous: None,
    };
    let inst = EngineInstallation {
        id: uuid::Uuid::nil(),
        name: "Paiton".into(),
        kind: "paiton".into(),
        program: image,
        detected_version: String::new(),
        fingerprint: String::new(),
        default_env: BTreeMap::new(),
        origin: InstallOrigin::External,
        runtime: Runtime::Container,
        container: Some(c.clone()),
    };
    let facts = ContainerFacts {
        service: "0123456789ab".into(),
        render: Some("/dev/dri/renderD128".into()),
        gids: BTreeMap::from([
            ("/dev/kfd".into(), 993),
            ("/dev/dri/renderD128".into(), 992),
        ]),
        home: "/home/u".into(),
        inputs,
        version: String::new(),
        existing: BTreeSet::new(),
        card: None,
        parts: BTreeSet::new(),
    };
    plan_container_launch(
        settings,
        &schema,
        &inst,
        &c,
        &PaitonAdapter.profile(),
        v.container.as_ref().unwrap(),
        &facts,
        &engines::image_ref(&c),
        &BTreeSet::new(),
        None,
        None,
        None,
    )
    .unwrap()
    .command
    .to_shell_line()
}

/// Befehl eines lokal installierten `llama-server`.
fn llama_line(settings: &LaunchSettings, schema: &ParamSchema) -> String {
    let inst = EngineInstallation {
        id: uuid::Uuid::nil(),
        name: "llama.cpp".into(),
        kind: "llamacpp".into(),
        program: "/opt/llama-server".into(),
        detected_version: "1.2.0".into(),
        fingerprint: String::new(),
        default_env: BTreeMap::new(),
        origin: InstallOrigin::External,
        runtime: Runtime::Local,
        container: None,
    };
    plan_launch(
        settings,
        schema,
        &inst,
        &LlamaCppAdapter.profile(),
        None,
        None,
    )
    .unwrap()
    .command
    .to_shell_line()
}

/// CMD-009/AK1, AK8, AK11, AK12: Jede Vorlage nennt Engine, Zweck, Quelle und Prüfstand;
/// Eintrag und Regelsatz, wo genannt, gibt es. Eine ohne Eintrag setzt höchstens das Modell.
#[test]
fn cmd_009_ak1_ak8_mitgelieferte_vorlagen() {
    let list = list();
    let guards: Vec<&str> = BUNDLED.iter().map(|(id, _)| *id).collect();
    let ts = templates();
    let ids: BTreeSet<&str> = ts.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), ts.len(), "Kennung doppelt");
    for t in &ts {
        // ungeprüft ist alles, was eigene Werte setzt
        let sets = t.values.keys().any(|k| k != "model");
        assert_eq!(
            t.checked, !sets,
            "{}: auf dem Zielrechner noch ungeprüft",
            t.id
        );
        assert!(!t.source.is_empty());
        assert!(
            t.purpose.as_ref().is_some_and(|p| p.ends_with('.')),
            "{}: Zweck fehlt",
            t.id
        );
        if let Some(entry) = t.entry.as_deref() {
            assert!(
                list.entry(entry).is_some(),
                "{}: Eintrag {entry} fehlt",
                t.id
            );
        }
        // Regelsatz nur, wo es einen für das Modell gibt
        assert_eq!(t.guard.is_some(), t.id.contains("qwen4"), "{}", t.id);
        if let Some(guard) = t.guard.as_deref() {
            assert!(
                guards.iter().any(|g| g.contains(guard)),
                "{}: Regelsatz {guard}",
                t.id
            );
        }
        assert!(engines::by_kind(&t.engine).is_some());
        assert!(
            soll(&format!("vorlage-{}.txt", t.id)).is_file(),
            "Solldatei für {} fehlt",
            t.id
        );
    }
}

/// CMD-009/AK9 (E-030): Radiance ist die Vorgabe für das Ziel des festen Modellnamens, bis
/// Paiton auf dem Zielrechner stabil läuft; nur die Vorlagen für Radiance sind Standard-Ziel.
#[test]
fn cmd_009_ak9_radiance_ist_standard_ziel() {
    for t in templates() {
        let wanted = t.engine == "radiance";
        assert_eq!(t.default_target == Some(true), wanted, "{}", t.id);
    }
}

/// CMD-009/AK7, AK2, AK3: Für jede mitgelieferte Vorlage stimmt die erzeugte
/// Konfigurationsdatei bzw. der Befehl mit der Solldatei überein; alle Werte passen zum
/// Schema; die Fassung `display_on_gpu` gab den Ausschlag.
#[test]
fn cmd_009_ak7_solldateien() {
    let list = list();
    let radiance = parse_radiance_help(HELP).unwrap();
    for t in templates() {
        let entry = t.entry.as_deref().map(|e| list.entry(e).unwrap());
        let facts = TemplateFacts {
            display_on_gpu: Some(true),
            display_detail: "Bildschirm an card1 (DP-1)".into(),
            model_path: match entry {
                Some(e) => local_path(e, "/daten/modelle"),
                None => Some("/daten/modelle/Beispiel-7B".into()),
            },
        };
        let text = match t.engine.as_str() {
            "radiance" => {
                let r = instantiate(&t, &facts, &radiance);
                assert!(r.deviations.is_empty(), "{}: {:?}", t.id, r.deviations);
                // nur Vorlagen mit Fassungen entscheiden nach dem Bildschirm
                let decided = (!t.variants.is_empty()).then_some("Bildschirm an card1 (DP-1)");
                assert_eq!(r.decided_by.as_deref(), decided, "{}", t.id);
                build_config_yaml(&r.settings, &radiance).unwrap()
            }
            "paiton" => {
                let (_, schema) = paiton_schema();
                let r = instantiate(&t, &facts, &schema);
                assert!(r.deviations.is_empty(), "{}: {:?}", t.id, r.deviations);
                paiton_line(&r.settings)
            }
            // das Modell steht im Aufruf; die Vorlage setzt nichts
            "vllm" => {
                assert!(t.values.is_empty() && t.variants.is_empty(), "{}", t.id);
                "keine Werte".into()
            }
            // ENG-031/AK3: alles auf der GPU, deshalb ohne Hinweis
            "llamacpp" => {
                let schema = parse_llama_help(LLAMA_HELP).unwrap();
                let mut r = instantiate(&t, &facts, &schema);
                assert!(r.deviations.is_empty(), "{}: {:?}", t.id, r.deviations);
                assert_eq!(
                    LlamaCppAdapter.start_hints(&r.settings),
                    Vec::<String>::new()
                );
                r.settings.model_ref = facts.model_path.clone();
                llama_line(&r.settings, &schema)
            }
            other => panic!("keine Solldatei-Form für {other}"),
        };
        compare(&format!("vorlage-{}.txt", t.id), &text);
    }
}

/// CMD-009/AK3: Ohne Bildschirm gilt `gpu_headless`; ist die Tatsache nicht ermittelbar,
/// bleiben die betroffenen Werte ungesetzt. AK4: vorläufige Werte; AK5: Regelsatz
/// eingetragen, abgeschaltet.
#[test]
fn cmd_009_ak3_ak4_ak5_fassung_vorlaeufig_regelsatz() {
    let radiance = parse_radiance_help(HELP).unwrap();
    let t = templates()
        .into_iter()
        .find(|t| t.id == "radiance-qwen4-iq4r")
        .unwrap();
    let seqs = ParamPath::instance("models", "qwen4-35b-a3b", "max-num-seqs");
    let headless = instantiate(
        &t,
        &TemplateFacts {
            display_on_gpu: Some(false),
            display_detail: "kein Bildschirm an card1".into(),
            model_path: Some("/m.rad".into()),
        },
        &radiance,
    );
    assert_eq!(headless.settings.values[&seqs], json!(8));
    assert_eq!(
        headless.decided_by.as_deref(),
        Some("kein Bildschirm an card1")
    );
    assert!(headless.provisional.contains(&seqs));
    let guard = headless.guard.unwrap();
    assert_eq!(guard.id, "qwen4-denken");
    assert!(!guard.enabled);

    let unknown = instantiate(
        &t,
        &TemplateFacts {
            display_on_gpu: None,
            display_detail: String::new(),
            model_path: Some("/m.rad".into()),
        },
        &radiance,
    );
    assert!(!unknown.settings.values.contains_key(&seqs));
    assert_eq!(unknown.unset, ["max-num-seqs"]);
    assert_eq!(unknown.decided_by, None);
    assert_eq!(
        unknown.settings.values[&ParamPath::instance("models", "qwen4-35b-a3b", "tp")],
        json!(1)
    );
}

/// CMD-009/AK2: Unbekannte Parameter und unzulässige Werte sind gekennzeichnet, nicht
/// verworfen.
#[test]
fn cmd_009_ak2_unbekanntes_wird_gekennzeichnet() {
    let (_, schema) = paiton_schema();
    let shipped = TEMPLATES
        .iter()
        .find(|(f, _)| *f == "paiton-qwen4-4bit.toml");
    let text = shipped.unwrap().1.replace(
        "weights = \"4bit\"",
        "weights = \"2bit\"\ngibt-es-nicht = 1",
    );
    let t = PresetTemplate::from_toml(&text, "x.toml").unwrap();
    let r = instantiate(&t, &TemplateFacts::default(), &schema);
    assert_eq!(
        r.settings.values[&ParamPath::top("gibt-es-nicht")],
        json!(1)
    );
    assert_eq!(
        r.settings.values[&ParamPath::top("--weights")],
        json!("2bit")
    );
    let kinds: Vec<(String, &DeviationKind)> = r
        .deviations
        .iter()
        .map(|d| (d.path.to_string(), &d.kind))
        .collect();
    assert_eq!(kinds.len(), 2, "{kinds:?}");
    assert!(kinds.iter().any(|(p, _)| p == "gibt-es-nicht"));
    assert!(kinds.iter().any(|(p, _)| p == "--weights"));
}
