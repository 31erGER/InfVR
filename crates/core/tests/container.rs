//! Startplan für Engines im Container (ENG-025/AK5, ENG-026, ENG-027/AK1; Spec v1.10 §2.4).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};

use infvr_core::cmdline::ModelArg;
use infvr_core::container::{
    ContainerError, ContainerFacts, ContainerInstall, ContainerSpec, Runtime, RuntimeEndpoint,
    capture_args, fallback_endpoints, parse_context_meta, plan_container_launch, wide_open,
};
use infvr_core::engine::{AdapterProfile, Delivery, EngineInstallation, InstallOrigin};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

fn profile() -> AdapterProfile {
    AdapterProfile {
        model_names: Default::default(),
        own_model_switching: false,
        kind: "test".into(),
        title: "Test-Engine".into(),
        launcher_args: vec!["serve".into()],
        delivery: Delivery::Cli {
            model: ModelArg::Positional,
            separate_values: false,
        },
        health_path: "/health".into(),
        default_stop_grace_ms: 12_000,
        default_env: BTreeMap::new(),
        host_param: Some(ParamPath::top("--host")),
        port_param: Some(ParamPath::top("--port")),
        default_host: "127.0.0.1".into(),
        default_port: 8000,
        check_args: vec![],
        config_export: None,
        secret_env_params: vec![],
    }
}

fn container() -> ContainerInstall {
    ContainerInstall {
        program: "docker".into(),
        image: "example/engine:1.2".into(),
        digest: "sha256:abc".into(),
        options: "rocm".into(),
        inputs: BTreeMap::from([("cache".into(), "/home/u/cache".into())]),
        previous: None,
    }
}

fn install() -> EngineInstallation {
    EngineInstallation {
        id: "11111111-2222-3333-4444-555555555555".parse().unwrap(),
        name: "Test im Container".into(),
        kind: "test".into(),
        program: "example/engine:1.2".into(),
        detected_version: "1.2".into(),
        fingerprint: "f".into(),
        default_env: BTreeMap::new(),
        origin: InstallOrigin::External,
        runtime: Runtime::Container,
        container: Some(container()),
    }
}

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: vec![
                ParamDef::new("--host", ValueType::String),
                ParamDef::new("--port", ValueType::Integer).with_default(json!(8000)),
                ParamDef::new("--tokenizer", ValueType::String),
                ParamDef::new("--weights", ValueType::String),
            ],
        }],
    }
}

fn spec() -> ContainerSpec {
    ContainerSpec {
        image: "example/engine:{version}".into(),
        devices: vec!["/dev/kfd".into(), "{render}".into()],
        group_add: vec!["{gid:/dev/kfd}".into(), "{gid:{render}}".into()],
        ipc: Some("host".into()),
        container_port: Some(8000),
        volumes: vec!["{cache}:/models/cache".into()],
        ..ContainerSpec::default()
    }
}

fn facts() -> ContainerFacts {
    ContainerFacts {
        service: "a1b2c3".into(),
        render: Some("/dev/dri/renderD128".into()),
        gids: BTreeMap::from([
            ("/dev/kfd".into(), 993),
            ("/dev/dri/renderD128".into(), 992),
        ]),
        home: "/home/u".into(),
        inputs: container().inputs,
        version: "1.2".into(),
        existing: BTreeSet::from(["/srv/modelle/m".into(), "/srv/tok".into()]),
        card: None,
        parts: BTreeSet::new(),
    }
}

fn plan(
    settings: &LaunchSettings,
    spec: &ContainerSpec,
    facts: &ContainerFacts,
    secrets: &[&str],
) -> Result<infvr_core::engine::LaunchPlan, ContainerError> {
    let names: BTreeSet<String> = secrets.iter().map(|s| s.to_string()).collect();
    plan_container_launch(
        settings,
        &schema(),
        &install(),
        &container(),
        &profile(),
        spec,
        facts,
        "example/engine@sha256:abc",
        &names,
        None,
        None,
        None,
    )
}

/// Wie [`plan`], mit dem gewählten Endpunkt der Laufzeit (ENG-033/AK5)
fn plan_ctx(
    settings: &LaunchSettings,
    spec: &ContainerSpec,
    facts: &ContainerFacts,
    secrets: &[&str],
    context: Option<&str>,
) -> Result<infvr_core::engine::LaunchPlan, ContainerError> {
    let names: BTreeSet<String> = secrets.iter().map(|s| s.to_string()).collect();
    plan_container_launch(
        settings,
        &schema(),
        &install(),
        &container(),
        &profile(),
        spec,
        facts,
        "example/engine@sha256:abc",
        &names,
        None,
        None,
        context,
    )
}

/// ENG-026/AK1, AK3, ENG-025/AK5: feste Reihenfolge nach Spec v1.10 §2.4; Platzhalter des
/// Rechners eingesetzt; beschreibbar nur der Einhängepunkt des Rezepts; veröffentlicht an der
/// Adresse des Presets, die Engine lauscht im Container an allen Adressen.
#[test]
fn eng_026_ak1_ak3_reihenfolge_und_platzhalter() {
    let mut s = LaunchSettings {
        model_ref: Some("/srv/modelle/m".into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--weights"), json!("4bit"));
    let p = plan(&s, &spec(), &facts(), &[]).unwrap();
    let args: Vec<&str> = p.command.args.iter().map(String::as_str).collect();
    assert_eq!(p.command.program, "docker");
    assert_eq!(
        args,
        [
            "run",
            "--rm",
            "--pull",
            "never",
            "--name",
            "infvr-engine-a1b2c3",
            "--label",
            "infvr.dienst=a1b2c3",
            "--device",
            "/dev/kfd",
            "--device",
            "/dev/dri/renderD128",
            "--group-add",
            "993",
            "--group-add",
            "992",
            "--ipc",
            "host",
            "-p",
            "127.0.0.1:8000:8000",
            "-v",
            "/home/u/cache:/models/cache",
            "-v",
            "/srv/modelle/m:/srv/modelle/m:ro",
            "example/engine@sha256:abc",
            "serve",
            "/srv/modelle/m",
            "--host",
            "0.0.0.0",
            "--port",
            "8000",
            "--weights",
            "4bit",
        ]
    );
    // ENG-025/AK5: Bereitschaft an der Adresse des Presets auf dem Rechner
    assert_eq!(p.endpoint_url, "http://127.0.0.1:8000");
    assert_eq!(p.health_url, "http://127.0.0.1:8000/health");
    // ENG-026/AK3: genau ein beschreibbarer Einhängepunkt
    let writable: Vec<&str> = args
        .windows(2)
        .filter(|w| w[0] == "-v" && !w[1].ends_with(":ro"))
        .map(|w| w[1])
        .collect();
    assert_eq!(writable, ["/home/u/cache:/models/cache"]);
}

/// ENG-025/AK5: anderer Port und andere Adresse des Presets; der Port im Container bleibt
/// der des Rezepts.
#[test]
fn eng_025_ak5_nur_an_der_adresse_des_presets() {
    let mut s = LaunchSettings::default();
    s.set(ParamPath::top("--host"), json!("::1"));
    s.set(ParamPath::top("--port"), json!(18001));
    let p = plan(&s, &spec(), &facts(), &[]).unwrap();
    let line = p.command.to_shell_line();
    assert!(line.contains(" -p '[::1]:18001:8000' "), "{line}");
    assert!(line.contains(" --host 0.0.0.0 --port 8000"), "{line}");
    assert_eq!(p.endpoint_url, "http://[::1]:18001");
}

/// ENG-026/AK2: Pfade des Presets, die existieren, nur lesend unter demselben Pfad; nicht
/// existierende nicht; die erzeugte Konfigurationsdatei ebenso nur lesend.
#[test]
fn eng_026_ak2_pfade_des_presets_nur_lesend() {
    let mut s = LaunchSettings {
        model_ref: Some("org/modell".into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--tokenizer"), json!("/srv/tok"));
    s.set(ParamPath::top("--weights"), json!("/gibt/es/nicht"));
    let p = plan(&s, &spec(), &facts(), &[]).unwrap();
    let mounts: Vec<&String> = p
        .command
        .args
        .windows(2)
        .filter(|w| w[0] == "-v")
        .map(|w| &w[1])
        .collect();
    assert_eq!(
        mounts,
        ["/home/u/cache:/models/cache", "/srv/tok:/srv/tok:ro"]
    );
    // Werte des Presets unverändert
    assert!(p.command.args.ends_with(&[
        "--tokenizer".into(),
        "/srv/tok".into(),
        "--weights".into(),
        "/gibt/es/nicht".into()
    ]));

    let mut cfg = profile();
    cfg.delivery = Delivery::ConfigFile {
        flag: "--config".into(),
    };
    let p = plan_container_launch(
        &s,
        &schema(),
        &install(),
        &container(),
        &cfg,
        &spec(),
        &facts(),
        "example/engine@sha256:abc",
        &BTreeSet::new(),
        Some("/var/lib/infvr/engine.yaml"),
        None,
        None,
    )
    .unwrap();
    let line = p.command.to_shell_line();
    assert!(
        line.contains("-v /var/lib/infvr/engine.yaml:/var/lib/infvr/engine.yaml:ro"),
        "{line}"
    );
    assert!(
        line.ends_with("--config /var/lib/infvr/engine.yaml"),
        "{line}"
    );
    assert!(p.config_file.is_some());
}

/// ENG-026/AK4, FLAG-011: Ein Geheimnis erscheint im Befehl nur mit seinem Namen; den Wert
/// erhält der Prozess der Laufzeit in seiner Umgebung. Übrige Umgebung mit Wert.
#[test]
fn eng_026_ak4_geheimnis_nur_mit_namen() {
    let mut s = LaunchSettings::default();
    s.env.insert("HF_TOKEN".into(), "hf_geheim".into());
    s.env.insert("VLLM_LOGGING_LEVEL".into(), "DEBUG".into());
    let p = plan(&s, &spec(), &facts(), &["HF_TOKEN"]).unwrap();
    let line = p.command.to_shell_line();
    assert!(!line.contains("hf_geheim"), "{line}");
    assert!(line.contains(" -e HF_TOKEN "), "{line}");
    assert!(line.contains(" -e VLLM_LOGGING_LEVEL=DEBUG "), "{line}");
    assert_eq!(
        p.command.env,
        BTreeMap::from([("HF_TOKEN".into(), "hf_geheim".into())])
    );
    // Umgebung steht vor dem Image
    let image = line.find("example/engine@").unwrap();
    assert!(line.find(" -e HF_TOKEN").unwrap() < image);
}

/// ENG-026/AK6: Jedes Argument einzeln; ein Wert eines Platzhalters kann keine weitere
/// Option einschleusen.
#[test]
fn eng_026_ak6_kein_wert_schleust_optionen_ein() {
    let mut f = facts();
    f.inputs
        .insert("cache".into(), "/tmp/x --privileged".into());
    let err = plan(&LaunchSettings::default(), &spec(), &f, &[]).unwrap_err();
    assert!(matches!(err, ContainerError::Unsafe { .. }), "{err}");

    let mut f = facts();
    f.render = Some("/dev/dri/renderD128 -v /:/host".into());
    assert!(matches!(
        plan(&LaunchSettings::default(), &spec(), &f, &[]).unwrap_err(),
        ContainerError::Unsafe { .. }
    ));

    // unbekannter Platzhalter und fehlendes Render-Gerät werden benannt
    let mut sp = spec();
    sp.volumes = vec!["{gibtsnicht}:/x".into()];
    let err = plan(&LaunchSettings::default(), &sp, &facts(), &[]).unwrap_err();
    assert!(err.to_string().contains("{gibtsnicht}"), "{err}");
    let mut f = facts();
    f.render = None;
    let err = plan(&LaunchSettings::default(), &spec(), &f, &[]).unwrap_err();
    assert!(err.to_string().contains("Render-Gerät"), "{err}");

    // ein Wert mit Leerzeichen im Preset bleibt ein einziges Argument
    let mut s = LaunchSettings::default();
    s.set(ParamPath::top("--weights"), json!("4bit --privileged"));
    let p = plan(&s, &spec(), &facts(), &[]).unwrap();
    assert_eq!(p.command.args.last().unwrap(), "4bit --privileged");
    assert!(!p.command.args.iter().any(|a| a == "--privileged"));
}

/// ENG-026/AK8: Optionen, die den Container weit öffnen, werden als Warnung erkannt.
#[test]
fn eng_026_ak8_weit_offen_ist_warnung() {
    assert!(wide_open(&spec()).is_empty());
    let mut sp = spec();
    sp.options = vec!["--privileged".into(), "--network=host".into()];
    sp.volumes
        .push("/var/run/docker.sock:/var/run/docker.sock".into());
    let w = wide_open(&sp);
    assert_eq!(w.len(), 3, "{w:?}");
    assert!(w[0].contains("privilegiert"));
    assert!(w[2].contains("Socket"));
}

/// ENG-027/AK1: Schema und Version in einem kurzlebigen Container ohne Geräte und ohne Netz.
#[test]
fn eng_027_ak1_kurzlebig_ohne_geraete_und_netz() {
    let args = capture_args(
        "example/engine@sha256:abc",
        None,
        &[],
        &["serve".into(), "--help".into()],
    );
    assert_eq!(
        args,
        [
            "run",
            "--rm",
            "--pull",
            "never",
            "--network",
            "none",
            "example/engine@sha256:abc",
            "serve",
            "--help"
        ]
    );
    assert!(!args.iter().any(|a| a == "--device" || a.starts_with("-p")));
}

/// ENG-025/AK1: gespeicherte Installationen ohne Laufzeit sind lokal; die Vorgabe des
/// Laufzeitprogramms ist `docker`.
#[test]
fn eng_025_ak1_laufzeit_der_installation() {
    let old = r#"{"id":"11111111-2222-3333-4444-555555555555","name":"x","kind":"vllm",
        "program":"/opt/vllm/bin/vllm","detected_version":"0.1","fingerprint":"",
        "default_env":{},"origin":{"kind":"external"}}"#;
    let inst: EngineInstallation = serde_json::from_str(old).unwrap();
    assert_eq!(inst.runtime, Runtime::Local);
    assert!(inst.container.is_none());
    // lokal wird ohne die neuen Felder gespeichert
    let text = serde_json::to_string(&inst).unwrap();
    assert!(!text.contains("runtime"), "{text}");

    let c: ContainerInstall = serde_json::from_str(r#"{"image":"a/b:1"}"#).unwrap();
    assert_eq!(c.program, "docker");
    let inst = install();
    let text = serde_json::to_string(&inst).unwrap();
    assert!(text.contains(r#""runtime":"container""#), "{text}");
}

/// ENG-026/AK9: Die Variable der Geräteauswahl zählt im Container ab 0, wenn das Rezept das
/// Render-Gerät der gewählten GPU hineinreicht; ohne `{render}` bleibt sie unverändert.
#[test]
fn eng_026_ak9_geraeteauswahl_im_container_ab_null() {
    let mut s = LaunchSettings::default();
    s.env.insert("HIP_VISIBLE_DEVICES".into(), "1".into());
    s.env.insert("ROCR_VISIBLE_DEVICES".into(), "1".into());
    s.env.insert("VLLM_LOGGING_LEVEL".into(), "DEBUG".into());
    let mut f = facts();
    f.render = Some("/dev/dri/renderD129".into());
    f.gids.insert("/dev/dri/renderD129".into(), 992);
    let line = plan(&s, &spec(), &f, &[]).unwrap().command.to_shell_line();
    assert!(line.contains("--device /dev/dri/renderD129"), "{line}");
    assert!(line.contains(" -e HIP_VISIBLE_DEVICES=0 "), "{line}");
    assert!(line.contains(" -e ROCR_VISIBLE_DEVICES=0 "), "{line}");
    assert!(line.contains(" -e VLLM_LOGGING_LEVEL=DEBUG "), "{line}");
    // Rezept ohne Render-Gerät: Wert bleibt
    let mut ohne = spec();
    ohne.devices = vec!["/dev/kfd".into()];
    ohne.group_add = vec!["{gid:/dev/kfd}".into()];
    let line = plan(&s, &ohne, &f, &[]).unwrap().command.to_shell_line();
    assert!(line.contains(" -e HIP_VISIBLE_DEVICES=1 "), "{line}");
}

/// ENG-031/AK2, ENG-026/AK1: `{card}` ist das Card-Gerät der gewählten GPU; ohne Zuordnung
/// nennt der Fehler den Platzhalter.
#[test]
fn eng_031_ak2_platzhalter_card() {
    let s = LaunchSettings::default();
    let spec = ContainerSpec {
        devices: vec!["{render}".into(), "{card}".into()],
        group_add: vec![],
        ..spec()
    };
    let mut f = facts();
    f.card = Some("/dev/dri/card1".into());
    let line = plan(&s, &spec, &f, &[]).unwrap().command.to_shell_line();
    assert!(
        line.contains("--device /dev/dri/renderD128 --device /dev/dri/card1"),
        "{line}"
    );
    f.card = None;
    let e = plan(&s, &spec, &f, &[]).unwrap_err().to_string();
    assert!(e.contains("{card}"), "{e}");
}

/// ENG-031/AK5: Die weiteren Teile eines geteilten Modells sind nur lesend eingehängt.
#[test]
fn eng_031_ak5_alle_teile_eingehaengt() {
    let mut s = LaunchSettings::default();
    s.set(
        ParamPath::top("--weights"),
        json!("/srv/g-00001-of-00002.gguf"),
    );
    let mut f = facts();
    f.existing = BTreeSet::from(["/srv/g-00001-of-00002.gguf".into()]);
    f.parts = BTreeSet::from([
        "/srv/g-00001-of-00002.gguf".into(),
        "/srv/g-00002-of-00002.gguf".into(),
    ]);
    let args = plan(&s, &spec(), &f, &[]).unwrap().command.args;
    for n in ["1", "2"] {
        let mount = format!("/srv/g-0000{n}-of-00002.gguf:/srv/g-0000{n}-of-00002.gguf:ro");
        assert_eq!(args.iter().filter(|a| **a == mount).count(), 1, "{args:?}");
    }
}

/// ENG-033/AK1: Meta-Dateien eines Kontexts liefern den Namen; die Kandidaten enthalten
/// den aktuellen Endpunkt nicht und keine Duplikate.
#[test]
fn eng_033_ak1_meta_und_kandidaten() {
    let meta = r#"{"Name":"desktop-linux","Metadata":{},"Endpoints":{"docker":{"Host":"unix:///home/u/.docker/desktop/docker.sock","SkipTLSVerify":false}}}"#;
    assert_eq!(
        parse_context_meta(meta).as_ref().map(|e| e.name.as_str()),
        Some("desktop-linux")
    );
    assert_eq!(parse_context_meta(r#"{"Name":""}"#), None);
    assert_eq!(parse_context_meta("kein json"), None);

    let endpoints = vec![
        RuntimeEndpoint::default_(),
        RuntimeEndpoint {
            name: "desktop-linux".into(),
        },
        RuntimeEndpoint {
            name: "other".into(),
        },
        RuntimeEndpoint {
            name: "desktop-linux".into(),
        },
    ];
    let candidates = fallback_endpoints(Some("desktop-linux"), endpoints);
    assert_eq!(
        candidates
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["default", "other"]
    );
}

/// ENG-033/AK2, AK4: Der gewählte Endpunkt steht vor `run` in der Befehlszeile; ohne
/// gewählten Endpunkt bleibt die Befehlszeile wie bisher (kein `--context`).
#[test]
fn eng_033_ak2_ak4_befehl_mit_und_ohne_endpunkt() {
    let s = LaunchSettings {
        model_ref: Some("/srv/modelle/m".into()),
        ..Default::default()
    };
    let ohne = plan(&s, &spec(), &facts(), &[]).unwrap();
    let line = ohne.command.to_shell_line();
    assert!(!line.contains("--context"), "{line}");

    let mit = plan_ctx(&s, &spec(), &facts(), &[], Some("default")).unwrap();
    let line = mit.command.to_shell_line();
    assert!(line.starts_with("docker --context default run "), "{line}");
    let args = mit.command.args;
    let i = args
        .iter()
        .position(|a| a == "--context")
        .expect("--context");
    assert_eq!(args[i + 1], "default");
    assert_eq!(args[i + 2], "run");
}
