//! Mitgelieferte Rezepte mit Container-Variante gegen Solldateien (ENG-026/AK5, AK8;
//! ENG-029/AK1, AK3, AK5; ENG-031/AK2, AK5; ENG-032/AK1, AK2, AK4, AK5).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use infvr_adapters::engines::{
    self, EngineAdapter, LlamaCppAdapter, PaitonAdapter, RadianceAdapter, parse_llama_help,
    parse_radiance_help,
};
use infvr_core::container::{ContainerFacts, ContainerInstall, Runtime, plan_container_launch};
use infvr_core::engine::{EngineInstallation, InstallOrigin, LaunchPlan, plan_launch};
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

/// DIST-005/AK1: Die Prüfungen der Rezepte laufen ohne Zutun, sobald sich der Assistent
/// öffnet; keine führt ein Programm aus, das dabei ins Netz greift. curl tut das über
/// OpenLDAP schon bei `--version`.
#[test]
fn dist_005_ak1_pruefungen_ohne_netz() {
    for adapter in infvr_adapters::engines::all() {
        let Some(text) = adapter.default_recipe() else {
            continue;
        };
        let recipe = Recipe::from_toml(text).unwrap();
        for p in &recipe.prerequisites {
            assert!(
                !p.check.first().is_some_and(|c| c == "curl" || c == "wget"),
                "{}: {:?}",
                adapter.profile().kind,
                p.check
            );
        }
    }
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
        card: None,
        parts: BTreeSet::new(),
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
    assert_eq!(
        kinds,
        ["radiance", "paiton", "llamacpp"],
        "neue Container-Variante braucht eine Solldatei"
    );
    compare("paiton-qwen4-35b.befehl.txt", &paiton_line());
    compare(
        "radiance-docker.befehl.txt",
        &radiance_plans().1.command.to_shell_line(),
    );
    for variant in ["vulkan", "rocm"] {
        compare(
            &format!("llamacpp-{variant}.befehl.txt"),
            &llama_plan(variant, LLAMA_MODEL).command.to_shell_line(),
        );
    }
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
}

const RADIANCE_HELP: &str = include_str!("fixtures/radiance-2.7.0-help.txt");
const MODEL: &str = "/home/u/modelle/qwen4-35b-a3b-iq4r-v4-df2.rad";
const CONFIG: &str = "/run/user/1000/infvr/engine.yaml";

/// Dasselbe Preset ohne Docker und im Container.
fn radiance_plans() -> (LaunchPlan, LaunchPlan) {
    let recipe = Recipe::from_toml(RadianceAdapter.default_recipe().unwrap()).unwrap();
    let v = recipe.variants.iter().find(|v| v.id == "docker").unwrap();
    let schema = parse_radiance_help(RADIANCE_HELP).unwrap();
    let mut s = LaunchSettings::default();
    s.set(
        ParamPath::instance("models", "qwen4-35b-a3b", "model"),
        json!(MODEL),
    );
    s.set(
        ParamPath::instance("models", "qwen4-35b-a3b", "max-num-seqs"),
        json!(4),
    );
    s.env.insert("HIP_VISIBLE_DEVICES".into(), "0".into());
    let native = EngineInstallation {
        id: uuid::Uuid::nil(),
        name: "Radiance".into(),
        kind: "radiance".into(),
        program: "/home/u/.local/share/infvr/engines/radiance/radiance".into(),
        detected_version: "2.10.1".into(),
        fingerprint: String::new(),
        default_env: BTreeMap::new(),
        origin: InstallOrigin::External,
        runtime: Runtime::Local,
        container: None,
    };
    let local = plan_launch(
        &s,
        &schema,
        &native,
        &RadianceAdapter.profile(),
        Some(CONFIG),
        None,
    )
    .unwrap();
    let c = ContainerInstall {
        program: "docker".into(),
        image: v
            .container
            .as_ref()
            .unwrap()
            .image
            .replace("{version}", "2.10.1"),
        digest: "stilldeadcode/radiance@sha256:0000000000000000000000000000000000000000000000000000000000000002".into(),
        options: v.id.clone(),
        inputs: BTreeMap::new(),
        previous: None,
    };
    let inst = EngineInstallation {
        program: c.image.clone(),
        runtime: Runtime::Container,
        container: Some(c.clone()),
        ..native
    };
    let mut f = facts(&c);
    f.existing = BTreeSet::from([MODEL.to_string()]);
    let inside = plan_container_launch(
        &s,
        &schema,
        &inst,
        &c,
        &RadianceAdapter.profile(),
        v.container.as_ref().unwrap(),
        &f,
        &engines::image_ref(&c),
        &BTreeSet::new(),
        Some(CONFIG),
        None,
        None,
    )
    .unwrap();
    (local, inside)
}

/// ENG-032/AK1: Optionen der Anleitung. ENG-032/AK2: Nur der Port des Presets an seiner
/// Adresse ist offen, und nur die gewählte GPU wird hineingereicht.
#[test]
fn eng_032_ak1_ak2_optionen_der_anleitung() {
    let line = radiance_plans().1.command.to_shell_line();
    for part in [
        " --init ",
        " --ulimit memlock=-1 ",
        " --security-opt seccomp=unconfined ",
        " --device /dev/kfd --device /dev/dri/renderD128 ",
        " --group-add 993 --group-add 992 ",
        " -p 127.0.0.1:8000:8000 ",
        &format!(" -v {MODEL}:{MODEL}:ro "),
        &format!(" -v {CONFIG}:{CONFIG}:ro "),
        &format!(" --config {CONFIG}"),
    ] {
        assert!(format!("{line} ").contains(part), "{part} fehlt: {line}");
    }
    assert!(!line.contains("--network"), "{line}");
    assert!(!line.contains("--device /dev/dri "), "{line}");
}

/// ENG-032/AK5: Ein Preset für Radiance gilt unverändert für beide Varianten; die
/// Konfigurationsdatei unterscheidet sich nur in der Adresse, an der die Engine lauscht.
#[test]
fn eng_032_ak5_gleiches_preset_beider_varianten() {
    let (local, inside) = radiance_plans();
    let lines = |p: &LaunchPlan| -> Vec<String> {
        p.config_file
            .clone()
            .unwrap()
            .lines()
            .filter(|l| {
                let l = l.trim();
                !l.starts_with("host:") && !l.starts_with("port:") && l != "server:"
            })
            .map(str::to_string)
            .collect()
    };
    assert_eq!(lines(&local), lines(&inside));
    assert!(inside.config_file.unwrap().contains("0.0.0.0"));
    assert_eq!(local.endpoint_url, inside.endpoint_url);
}

/// ENG-032/AK4: Nur die Varianten ohne Docker nennen die Grenze für gesperrten Speicher, als
/// Hinweis mit Abhilfe und Quelle.
#[test]
fn eng_032_ak4_grenze_fuer_gesperrten_speicher() {
    use infvr_core::prereq::Severity;
    use infvr_core::recipe::Purpose;
    let recipe = Recipe::from_toml(RadianceAdapter.default_recipe().unwrap()).unwrap();
    for (variant, named) in [("docker", false), ("vorgebaut", true), ("quellcode", true)] {
        for purpose in [Purpose::Install, Purpose::Start] {
            let found = recipe
                .prerequisites_for_variant(purpose, variant)
                .find(|p| p.id == "memlock");
            assert_eq!(found.is_some(), named, "{variant}");
            if let Some(p) = found {
                assert_eq!(p.severity, Severity::Hint);
                assert!(p.hints.contains_key("default") && !p.source.is_empty());
            }
        }
    }
}

/// ENG-032/AK3, START-003/AK6: Jede Variante der mitgelieferten Rezepte nennt ihren Rang; für
/// eine AMD-GPU steht Radiance in Docker vorn, für NVIDIA vLLM mit CUDA.
#[test]
fn eng_032_ak3_start_003_ak6_raenge_der_mitgelieferten_rezepte() {
    use infvr_core::setup::{HostForSetup, RecipeForSetup, engine_options};
    use infvr_core::syscheck::RuntimeFact;
    use infvr_core::telemetry::{GpuSample, GpuVendor};
    let recipes: Vec<RecipeForSetup> = engines::all()
        .into_iter()
        .filter_map(|a| {
            let recipe = Recipe::from_toml(a.default_recipe()?).unwrap();
            Some(RecipeForSetup {
                kind: a.profile().kind,
                recipe,
                results: Vec::new(),
            })
        })
        .collect();
    let mut ranks = BTreeSet::new();
    for r in &recipes {
        for v in &r.recipe.variants {
            assert!(
                v.rank < 100 && ranks.insert(v.rank),
                "{}/{}: eigener Rang fehlt",
                r.kind,
                v.id
            );
        }
    }
    for (vendor, kind, variant) in [
        (GpuVendor::Amd, "radiance", "docker"),
        (GpuVendor::Nvidia, "vllm", "cuda"),
    ] {
        let host = HostForSetup {
            gpus: vec![GpuSample {
                index: 0,
                vendor,
                name: "GPU".into(),
                vram_used_bytes: None,
                vram_total_bytes: None,
                utilization_pct: None,
                temperature_c: None,
                power_w: None,
            }],
            container: false,
            runtime: RuntimeFact {
                program: "docker".into(),
                version: Some("29".into()),
                error: None,
                operating_system: None,
                pending_group: None,
                default_context: None,
            },
            fix_unavailable: None,
        };
        let first = engine_options(&host, &recipes).options.remove(0);
        assert_eq!(
            (first.kind.as_str(), first.variant.as_str()),
            (kind, variant)
        );
    }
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
            card: None,
            parts: BTreeSet::new(),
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

const LLAMA_HELP: &str = include_str!("fixtures/llama-server-1.2.0-help.txt");
const LLAMA_MODEL: &str = "/home/u/modelle/Qwen3-8B-Q4_K_M.gguf";

/// Das mitgelieferte Template in einer Variante des Rezepts, GPU mit renderD128 und card1.
fn llama_plan(variant: &str, model: &str) -> LaunchPlan {
    let recipe = Recipe::from_toml(LlamaCppAdapter.default_recipe().unwrap()).unwrap();
    let v = recipe.variants.iter().find(|v| v.id == variant).unwrap();
    let spec = v.container.as_ref().unwrap();
    let schema = parse_llama_help(LLAMA_HELP).unwrap();
    let mut s = LaunchSettings {
        model_ref: Some(model.into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--n-gpu-layers"), json!("all"));
    s.set(ParamPath::top("--metrics"), json!(true));
    s.set(ParamPath::top("--port"), json!(8001));
    let image = spec.image.replace("{version}", "1.2.0");
    let c = ContainerInstall {
        program: "docker".into(),
        image: image.clone(),
        digest: "ghcr.io/ggml-org/llama.cpp@sha256:0000000000000000000000000000000000000000000000000000000000000001".into(),
        options: v.id.clone(),
        inputs: BTreeMap::new(),
        previous: None,
    };
    let inst = EngineInstallation {
        id: uuid::Uuid::nil(),
        name: "llama.cpp".into(),
        kind: "llamacpp".into(),
        program: image,
        detected_version: "1.2.0".into(),
        fingerprint: String::new(),
        default_env: BTreeMap::new(),
        origin: InstallOrigin::External,
        runtime: Runtime::Container,
        container: Some(c.clone()),
    };
    let facts = ContainerFacts {
        card: Some("/dev/dri/card1".into()),
        existing: BTreeSet::from([model.into()]),
        ..facts(&c)
    };
    plan_container_launch(
        &s,
        &schema,
        &inst,
        &c,
        &LlamaCppAdapter.profile(),
        spec,
        &facts,
        &engines::image_ref(&c),
        &BTreeSet::new(),
        None,
        None,
        None,
    )
    .unwrap()
}

/// ENG-031/AK2: Beide Varianten sind Container mit veröffentlichtem Image; Vulkan ist die
/// empfohlene, die Empfehlung über alle Engines bleibt Radiance (E-030, E-040). Nur der Port
/// des Presets ist offen, das Modell nur lesend eingehängt.
#[test]
fn eng_031_ak2_vulkan_vor_rocm() {
    let recipe = Recipe::from_toml(LlamaCppAdapter.default_recipe().unwrap()).unwrap();
    let mut order: Vec<_> = recipe.variants.iter().map(|v| (v.rank, &v.id)).collect();
    order.sort();
    let ids: Vec<&str> = order.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(ids, ["vulkan", "rocm"]);
    let radiance = Recipe::from_toml(RadianceAdapter.default_recipe().unwrap()).unwrap();
    let best = radiance.variants.iter().map(|v| v.rank).min().unwrap();
    for v in &recipe.variants {
        assert!(v.is_container() && v.latest.is_some(), "{}", v.id);
        assert!(v.rank > best, "{}", v.id);
        let plan = llama_plan(&v.id, LLAMA_MODEL);
        assert_eq!(plan.endpoint_url, "http://127.0.0.1:8001");
        assert_eq!(plan.health_url, "http://127.0.0.1:8001/health");
        let line = plan.command.to_shell_line();
        assert!(line.contains("-p 127.0.0.1:8001:8080"), "{line}");
        assert!(line.contains(&format!("{LLAMA_MODEL}:{LLAMA_MODEL}:ro")));
        assert!(line.contains("--host 0.0.0.0"), "{line}");
        assert!(line.contains("--port 8080"), "{line}");
    }
}
