//! Wahl der Engine im Einrichtungsassistenten (START-003/AK6, AK7; ENG-032/AK3).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::prereq::{CheckOutcome, DeviceState, HostProbe, PrereqResult, Recipe, evaluate_on};
use infvr_core::setup::{EngineOption, HostForSetup, RecipeForSetup, engine_options};
use infvr_core::syscheck::{CheckStatus, RuntimeFact};
use infvr_core::telemetry::{GpuSample, GpuVendor};

const RADIANCE: &str = r#"
format = 1
engine = "radiance"
title = "Radiance"

[[prerequisites]]
id = "cmake"
title = "CMake"
check = ["cmake"]
needed_for = ["install"]
variants = ["quellcode"]
[prerequisites.hints]
debian = "sudo apt install cmake"
default = "CMake installieren"

[[prerequisites]]
id = "memlock"
title = "Speicher sperren"
check = ["memlock"]
severity = "hint"
needed_for = ["install", "start"]
variants = ["vorgebaut"]
[prerequisites.hints]
default = "Grenze anheben"

[[variants]]
id = "quellcode"
title = "Aus dem Quellcode"
gpu = "amd"
rank = 60
program = "{dir}/radiance"
source = "Codeberg"
steps = [{ title = "Bauen", run = ["true"] }]

[[variants]]
id = "vorgebaut"
title = "Ohne Docker"
gpu = "amd"
rank = 20
program = "{dir}/radiance"
source = "Docker Hub"
steps = [{ title = "Laden", run = ["true"] }]

[[variants]]
id = "docker"
title = "In Docker"
gpu = "amd"
rank = 10
runtime = "container"
source = "Docker Hub"
[variants.container]
image = "stilldeadcode/radiance:1"
"#;

const VLLM: &str = r#"
format = 1
engine = "vllm"
title = "vLLM"

[[variants]]
id = "cuda"
title = "NVIDIA"
gpu = "nvidia"
rank = 30
program = "{dir}/vllm"
source = "PyPI"
steps = [{ title = "Laden", run = ["true"] }]

[[variants]]
id = "cpu"
title = "Nur CPU"
rank = 90
program = "{dir}/vllm"
source = "PyPI"
steps = [{ title = "Laden", run = ["true"] }]
"#;

/// Alles fehlt, was ein Prüfbefehl sucht.
struct Bare;

impl HostProbe for Bare {
    fn command(&self, _check: &[String]) -> CheckOutcome {
        CheckOutcome::NotFound
    }
    fn file(&self, _path: &str) -> Option<String> {
        None
    }
    fn kernel(&self) -> Option<String> {
        None
    }
    fn device(&self, _path: &str) -> DeviceState {
        DeviceState::Missing
    }
    fn in_group(&self, _name: &str) -> Option<bool> {
        None
    }
}

fn recipe(text: &str) -> RecipeForSetup {
    let recipe = Recipe::from_toml(text).unwrap();
    let results: Vec<PrereqResult> = recipe
        .prerequisites
        .iter()
        .map(|p| evaluate_on(p, &Bare, &["debian".to_string()]))
        .collect();
    RecipeForSetup {
        kind: recipe.engine.clone(),
        recipe,
        results,
    }
}

fn gpu(vendor: GpuVendor) -> GpuSample {
    GpuSample {
        index: 0,
        vendor,
        name: "Radeon AI PRO R9700".into(),
        vram_used_bytes: None,
        vram_total_bytes: Some(34_359_738_368),
        utilization_pct: None,
        temperature_c: None,
        power_w: None,
    }
}

fn docker(os: &str) -> RuntimeFact {
    RuntimeFact {
        program: "docker".into(),
        version: Some("29.1.3".into()),
        error: None,
        operating_system: Some(os.into()),
        pending_group: None,
        default_context: None,
    }
}

fn host(gpus: Vec<GpuSample>, runtime: RuntimeFact) -> HostForSetup {
    HostForSetup {
        gpus,
        container: false,
        runtime,
        fix_unavailable: None,
    }
}

fn all(h: &HostForSetup) -> Vec<EngineOption> {
    engine_options(h, &[recipe(VLLM), recipe(RADIANCE)]).options
}

fn ids(options: &[EngineOption]) -> Vec<String> {
    options
        .iter()
        .map(|o| format!("{}/{}", o.kind, o.variant))
        .collect()
}

/// START-003/AK6: Zuerst steht, was zur erkannten GPU passt; genau eine Variante ist
/// empfohlen und nennt den Grund. ENG-032/AK3: Mit erreichbarem Docker ist es die im Container.
#[test]
fn start_003_ak6_eng_032_ak3_passend_zur_gpu() {
    let h = host(vec![gpu(GpuVendor::Amd)], docker("Ubuntu 26.04 LTS"));
    let o = all(&h);
    assert_eq!(
        ids(&o),
        [
            "radiance/docker",
            "radiance/vorgebaut",
            "radiance/quellcode",
            "vllm/cpu",
            "vllm/cuda",
        ]
    );
    let chosen: Vec<&EngineOption> = o.iter().filter(|x| x.recommended).collect();
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0].variant, "docker");
    assert!(chosen[0].reason.contains("AMD") && chosen[0].reason.contains("Docker"));
    assert!(chosen[0].needs.is_empty() && !chosen[0].blocked);
    let cuda = o.last().unwrap();
    assert!(!cuda.fits);
    assert_eq!(cuda.reason, "Für NVIDIA-GPUs; erkannt ist AMD.");
    assert_eq!(
        engine_options(&h, &[]).gpus,
        ["Radeon AI PRO R9700 · 32,0 GiB"]
    );
}

/// ENG-032/AK3: Docker Desktop reicht die GPU nicht durch, ein nicht erreichbares Docker
/// startet nichts; empfohlen ist dann die Variante ohne Docker, und am Container steht der
/// Grund mit Abhilfe. START-003/AK7
#[test]
fn eng_032_ak3_start_003_ak7_ohne_nutzbares_docker() {
    let unreachable = RuntimeFact {
        program: "docker".into(),
        version: None,
        error: Some("permission denied while trying to connect".into()),
        operating_system: None,
        pending_group: None,
        default_context: None,
    };
    for runtime in [docker("Docker Desktop"), unreachable] {
        let o = all(&host(vec![gpu(GpuVendor::Amd)], runtime.clone()));
        let chosen = o.iter().find(|x| x.recommended).unwrap();
        assert_eq!(chosen.variant, "vorgebaut", "{runtime:?}");
        assert!(chosen.reason.contains("Docker"), "{}", chosen.reason);
        let c = o.iter().find(|x| x.variant == "docker").unwrap();
        assert!(c.blocked && c.fits);
        assert_eq!(c.needs.len(), 1);
        assert_eq!(c.needs[0].status, CheckStatus::Error);
        assert!(c.needs[0].fix.is_some() && c.needs[0].remedy.is_some());
    }
    // läuft der Dienst selbst im Container, startet er keine Engine-Container
    let mut h = host(vec![gpu(GpuVendor::Amd)], docker("Debian"));
    h.container = true;
    let o = all(&h);
    assert_eq!(
        o.iter().find(|x| x.recommended).unwrap().variant,
        "vorgebaut"
    );
    assert!(o.iter().find(|x| x.variant == "docker").unwrap().blocked);
}

/// START-003/AK7: Fehlende Voraussetzungen stehen an ihrer Variante, mit Knopf, wo das Rezept
/// einen Befehl für die Distribution nennt; ein Hinweis sperrt nicht.
#[test]
fn start_003_ak7_voraussetzungen_an_der_variante() {
    let o = all(&host(vec![gpu(GpuVendor::Amd)], docker("Debian")));
    let source = o.iter().find(|x| x.variant == "quellcode").unwrap();
    assert!(source.blocked);
    assert_eq!(source.needs.len(), 1);
    assert_eq!(source.needs[0].title, "CMake");
    assert_eq!(source.needs[0].status, CheckStatus::Error);
    let fix = source.needs[0].fix.as_ref().unwrap();
    assert_eq!(
        (fix.engine.as_str(), fix.prereq.as_str()),
        ("radiance", "cmake")
    );
    assert_eq!(fix.command, "sudo apt install cmake");
    let native = o.iter().find(|x| x.variant == "vorgebaut").unwrap();
    assert!(!native.blocked);
    assert_eq!(native.needs[0].status, CheckStatus::Warning);
    assert!(native.needs[0].fix.is_none());
    assert_eq!(native.needs[0].remedy.as_deref(), Some("Grenze anheben"));
}

/// START-003/AK6: Ohne erkannte GPU sagt der Assistent das und zeigt alles; empfohlen ist, was
/// ohne GPU läuft.
#[test]
fn start_003_ak6_ohne_gpu() {
    let h = host(vec![], docker("Debian"));
    let o = all(&h);
    assert!(o.iter().all(|x| x.fits));
    assert_eq!(o[0].variant, "cpu");
    assert!(o[0].recommended);
    assert!(o[0].reason.contains("keine GPU erkannt"), "{}", o[0].reason);
    // auch wenn ihr noch etwas fehlt, geht sie den Varianten für eine GPU vor
    let blocked = VLLM.replace(
        "[[variants]]\nid = \"cuda\"",
        "[[prerequisites]]\nid = \"python\"\ntitle = \"Python\"\ncheck = [\"python3\"]\n\n[[variants]]\nid = \"cuda\"",
    );
    let o = engine_options(&h, &[recipe(&blocked), recipe(RADIANCE)]).options;
    assert!(o[0].variant == "cpu" && o[0].recommended && o[0].blocked);
    // die simulierte GPU der Entwicklung zählt nicht als Hersteller
    let o = all(&host(vec![gpu(GpuVendor::Simulated)], docker("Debian")));
    assert_eq!(o[0].variant, "cpu");
}

/// Mit NVIDIA-GPU ist die CUDA-Fassung empfohlen, auch wenn für AMD kleinere Ränge stehen.
#[test]
fn start_003_ak6_nvidia() {
    let o = all(&host(vec![gpu(GpuVendor::Nvidia)], docker("Debian")));
    assert_eq!(ids(&o)[0], "vllm/cuda");
    assert!(o[0].recommended);
}
