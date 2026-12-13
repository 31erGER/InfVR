//! Mitgelieferte Rezepte mit Container-Variante gegen Solldateien (ENG-026/AK5, AK8;
//! ENG-029/AK1, AK3, AK5).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use infvr_adapters::engines::{self, EngineAdapter, PaitonAdapter};
use infvr_core::container::{ContainerFacts, ContainerInstall, Runtime, plan_container_launch};
use infvr_core::engine::{EngineInstallation, InstallOrigin};
use infvr_core::prereq::Recipe;
use infvr_core::recipe::{recipe_schema, warnings};
use infvr_core::schema::SchemaSource;
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

fn soll(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/soll")
        .join(name)
}

/// Vergleicht mit der Solldatei; `INFVR_SOLL_SCHREIBEN=1` schreibt sie neu.
fn compare(name: &str, actual: &str) {
    let path = soll(name);
    if std::env::var("INFVR_SOLL_SCHREIBEN").is_ok_and(|v| v == "1") {
        std::fs::write(&path, format!("{actual}\n")).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Solldatei {} fehlt: {e}", path.display()));
    assert_eq!(
        expected.trim_end(),
        actual,
        "weicht von {} ab",
        path.display()
    );
}

/// Alle mitgelieferten Rezepte mit Container-Variante: (Art, Rezept)
fn container_recipes() -> Vec<(String, Recipe)> {
    engines::all()
        .into_iter()
        .filter_map(|a| {
            let r = Recipe::from_toml(a.default_recipe()?).unwrap();
            r.variants
                .iter()
                .any(|v| v.is_container())
                .then(|| (a.profile().kind, r))
        })
        .collect()
}

fn paiton_install(recipe: &Recipe) -> (EngineInstallation, ContainerInstall) {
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
        inputs,
        previous: None,
    };
    let inst = EngineInstallation {
        id: uuid::Uuid::nil(),
        name: "Paiton".into(),
        kind: "paiton".into(),
        program: image,
        detected_version: "qwen4-35b-a3b-rocm10-vllm029-20261211-r2.3".into(),
        fingerprint: String::new(),
        default_env: BTreeMap::new(),
        origin: InstallOrigin::External,
        runtime: Runtime::Container,
        container: Some(c.clone()),
    };
    (inst, c)
}

fn facts(c: &ContainerInstall) -> ContainerFacts {
    ContainerFacts {
        service: "0123456789ab".into(),
        render: Some("/dev/dri/renderD128".into()),
        gids: BTreeMap::from([
            ("/dev/kfd".into(), 993),
            ("/dev/dri/renderD128".into(), 992),
        ]),
        home: "/home/u".into(),
        inputs: c.inputs.clone(),
        version: String::new(),
        existing: BTreeSet::new(),
    }
}

fn paiton_line() -> String {
    let recipe = Recipe::from_toml(PaitonAdapter.default_recipe().unwrap()).unwrap();
    let (inst, c) = paiton_install(&recipe);
    let v = recipe
        .variants
        .iter()
        .find(|v| v.id == "qwen4-35b")
        .unwrap();
    let schema = recipe_schema(&v.parameters).unwrap();
    let mut s = LaunchSettings::default();
    s.set(ParamPath::top("--weights"), json!("4bit"));
    s.set(ParamPath::top("--max-num-seqs"), json!(8));
    let plan = plan_container_launch(
        &s,
        &schema,
        &inst,
        &c,
        &PaitonAdapter.profile(),
        v.container.as_ref().unwrap(),
        &facts(&c),
        &engines::image_ref(&c),
        &BTreeSet::new(),
        None,
        None,
    )
    .unwrap();
    assert_eq!(plan.endpoint_url, "http://127.0.0.1:8000");
    plan.command.to_shell_line()
}

/// ENG-026/AK5: Für jedes mitgelieferte Rezept mit Container-Variante gibt es eine Solldatei;
/// der gebildete Befehl stimmt mit ihr überein. ENG-026/AK8: keine weit öffnende Option.
#[test]
fn eng_026_ak5_ak8_solldateien_der_mitgelieferten_rezepte() {
    let recipes = container_recipes();
    let kinds: Vec<&str> = recipes.iter().map(|(k, _)| k.as_str()).collect();
    // Radiance im Container folgt, wenn die Compose-Dateien gelesen sind (Spec v1.10 §4)
    assert_eq!(
        kinds,
        ["paiton"],
        "neue Container-Variante braucht eine Solldatei"
    );
    for (kind, r) in &recipes {
        assert!(warnings(r).is_empty(), "{kind}: {:?}", warnings(r));
        for v in r.variants.iter().filter(|v| v.is_container()) {
            assert!(
                soll(&format!("{kind}-{}.befehl.txt", v.id)).is_file(),
                "Solldatei für {kind}/{} fehlt",
                v.id
            );
        }
    }
    compare("paiton-qwen4-35b.befehl.txt", &paiton_line());
}

/// Wörter eines Befehls ohne die erlaubten Abweichungen (ENG-029/AK5, Spec v1.10 §3): Name,
/// Marke des Dienstes, Terminal-Option, `--pull never` und die Reihenfolge gleichartiger
/// Optionen; das Image ohne Marke bzw. Kennung.
fn normalized(line: &str) -> Vec<String> {
    let words = plain(line);
    let image = words
        .iter()
        .position(|w| w.starts_with("ghcr.io/"))
        .expect("Image im Befehl");
    let (head, tail) = words.split_at(image + 1);
    // Argumente des Startprogramms als Paare aus Option und Wert, sortiert
    let mut pairs: Vec<String> = Vec::new();
    for w in tail {
        match pairs.last_mut() {
            Some(last) if !w.starts_with("--") => {
                last.push(' ');
                last.push_str(w);
            }
            _ => pairs.push(w.clone()),
        }
    }
    pairs.sort();
    head.iter().cloned().chain(pairs).collect()
}

fn plain(line: &str) -> Vec<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        match words[i] {
            "--name" | "--label" | "--pull" => i += 2,
            "-it" | "-t" | "-i" => i += 1,
            w if w.starts_with("ghcr.io/") => {
                let repo = w.split(['@', ':']).next().unwrap();
                out.push(repo.to_string());
                i += 1;
            }
            w => {
                out.push(w.to_string());
                i += 1;
            }
        }
    }
    out
}

/// ENG-029/AK5: Der gebildete Befehl stimmt mit der hinterlegten Ausgabe des Startskripts
/// (`--dry-run`) in Image, Geräten, Gruppen, Optionen, Einhängepunkten und Argumenten überein.
#[test]
fn eng_029_ak5_wie_das_startskript() {
    let dry = std::fs::read_to_string(soll("paiton-qwen4-35b.dry-run.txt")).unwrap();
    let script = dry
        .lines()
        .find(|l| l.starts_with("docker run"))
        .expect("Befehlszeile der Ausgabe");
    assert_eq!(normalized(&paiton_line()), normalized(script));
}

/// ENG-029/AK1, AK3: Das Rezept ist gültig, ohne weitere Angaben startbar (alle Eingaben mit
/// Vorgabe); die Parameterliste trägt den Vermerk „aus dem Rezept“ mit Stand.
#[test]
fn eng_029_ak1_ak3_rezept_und_parameterliste() {
    let recipe = Recipe::from_toml(PaitonAdapter.default_recipe().unwrap()).unwrap();
    let v = recipe
        .variants
        .iter()
        .find(|v| v.id == "qwen4-35b")
        .unwrap();
    assert!(v.is_container());
    assert!(v.inputs.iter().all(|i| !i.default.is_empty()));
    assert!(!v.checked.is_empty());
    let schema = recipe_schema(&v.parameters).unwrap();
    assert_eq!(schema.source, SchemaSource::Recipe);
    let weights = schema.find("", "--weights").unwrap();
    assert_eq!(weights.default, Some(json!("3bit")));
    assert!(
        weights
            .help
            .contains("aus dem Rezept, nicht aus der Engine ermittelt")
    );
    assert!(weights.help.contains("Stand: "));
    assert_eq!(schema.param_count(), 11);
}

/// ENG-027/AK4: Die Adapter für vLLM und Radiance liefern Befehl und Konfiguration für beide
/// Laufzeiten unverändert; im Container steht vor den Argumenten der Engine nur der Aufruf der
/// Laufzeit, Adresse und Port im Container sind die des Rezepts.
#[test]
fn eng_027_ak4_gleicher_befehl_beider_laufzeiten() {
    use infvr_core::schema::{ParamDef, ParamSchema, SectionDef, ValueType};
    for kind in ["vllm", "radiance"] {
        let adapter = engines::by_kind(kind).unwrap();
        let profile = adapter.profile();
        let host = profile.host_param.clone().unwrap();
        let port = profile.port_param.clone().unwrap();
        let mut sections: BTreeMap<String, Vec<ParamDef>> = BTreeMap::new();
        sections
            .entry(host.section.clone())
            .or_default()
            .push(ParamDef::new(&host.name, ValueType::String));
        sections
            .entry(port.section.clone())
            .or_default()
            .push(ParamDef::new(&port.name, ValueType::Integer));
        let schema = ParamSchema {
            source: SchemaSource::Introspection,
            sections: sections
                .into_iter()
                .map(|(key, params)| SectionDef {
                    key,
                    repeatable: false,
                    params,
                })
                .collect(),
        };
        let mut s = LaunchSettings {
            model_ref: Some("/srv/modelle/m".into()),
            ..LaunchSettings::default()
        };
        s.set(host.clone(), json!("0.0.0.0"));
        s.set(port.clone(), json!(8000));
        let config = Some("/run/infvr/engine.yaml");
        let local_inst = EngineInstallation {
            id: "11111111-2222-3333-4444-555555555555".parse().unwrap(),
            name: kind.into(),
            kind: kind.into(),
            program: "/opt/engine/bin/engine".into(),
            detected_version: "1.0".into(),
            fingerprint: "f".into(),
            default_env: BTreeMap::new(),
            origin: InstallOrigin::External,
            runtime: Runtime::Local,
            container: None,
        };
        let local =
            infvr_core::engine::plan_launch(&s, &schema, &local_inst, &profile, config, None)
                .unwrap();
        let ctr = ContainerInstall {
            program: "docker".into(),
            image: "example/engine:1".into(),
            digest: "example/engine@sha256:1".into(),
            options: String::new(),
            inputs: BTreeMap::new(),
            previous: None,
        };
        let inst = EngineInstallation {
            program: ctr.image.clone(),
            runtime: Runtime::Container,
            container: Some(ctr.clone()),
            ..local_inst.clone()
        };
        let spec = infvr_core::container::ContainerSpec {
            container_port: Some(8000),
            ..Default::default()
        };
        let facts = ContainerFacts {
            service: "a1".into(),
            render: None,
            gids: BTreeMap::new(),
            home: "/home/u".into(),
            inputs: BTreeMap::new(),
            version: "1.0".into(),
            existing: BTreeSet::new(),
        };
        let inside = plan_container_launch(
            &s,
            &schema,
            &inst,
            &ctr,
            &profile,
            &spec,
            &facts,
            &ctr.digest,
            &BTreeSet::new(),
            config,
            None,
        )
        .unwrap();
        let args = &inside.command.args;
        let at = args.iter().position(|a| *a == ctr.digest).unwrap();
        assert_eq!(&args[at + 1..], &local.command.args[..], "{kind}");
        assert_eq!(inside.config_file, local.config_file, "{kind}");
        assert_eq!(inside.command.program, "docker");
    }
}
