//! Export als Shell-Skript, systemd-Benutzerdienst und Konfigurationsdatei der Engine
//! (CMD-006, CMD-007).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use deck_core::cmdline::{CommandSpec, Segment, SegmentKind};
use deck_core::engine::LaunchPlan;
use deck_core::export::{export_engine_config, export_shell, export_systemd, slug};
use deck_core::secrets::{mask_placeholder, secret_value};
use deck_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

fn plan(config: Option<&str>) -> LaunchPlan {
    let mut args = vec![
        "serve".to_string(),
        "org/model".into(),
        "--api-key".into(),
        mask_placeholder("api_key"),
    ];
    args.extend(["--host".into(), "a b $x 'q' 100%".into()]);
    if config.is_some() {
        args.extend(["--config".into(), "/run/deck/server.yaml".into()]);
    }
    let env = BTreeMap::from([
        ("HF_TOKEN".to_string(), mask_placeholder("hf_token")),
        ("PLAIN".to_string(), "x y".to_string()),
    ]);
    let program = "/opt/venv/bin/vllm".to_string();
    let mut segments: Vec<Segment> = env
        .iter()
        .map(|(k, v)| Segment {
            kind: SegmentKind::Env,
            text: format!("{k}={v}"),
        })
        .collect();
    segments.push(Segment {
        kind: SegmentKind::Program,
        text: program.clone(),
    });
    segments.extend(args.iter().map(|a| Segment {
        kind: SegmentKind::Raw,
        text: a.clone(),
    }));
    LaunchPlan {
        command: CommandSpec {
            env,
            program,
            args,
            segments,
        },
        config_file: config.map(|c| c.to_string()),
        health_url: String::new(),
        endpoint_url: String::new(),
        stop_grace_ms: 12_500,
    }
}

/// CMD-006/AK3: Kein geheimer Wert im Export; stattdessen ein Verweis, den der Benutzer
/// füllt, und ein Hinweis darauf.
#[test]
fn cmd_006_ak3_skript_ohne_geheimnisse() {
    let export = export_shell("Qwen lang", &plan(None), "/run/deck/server.yaml");
    assert_eq!(export.files.len(), 1);
    let script = &export.files[0];
    assert_eq!(script.name, "qwen-lang.sh");
    assert!(script.executable);
    let text = &script.content;
    assert!(text.starts_with("#!/bin/sh\n"));
    assert!(text.contains(r#": "${HF_TOKEN:?"#), "{text}");
    assert!(text.contains(r#": "${VLLM_DECK_API_KEY:?"#), "{text}");
    assert!(text.contains(r#""${VLLM_DECK_API_KEY}""#), "{text}");
    assert!(text.contains("export PLAIN='x y'"));
    assert!(
        !text.contains("‹geheim"),
        "keine Platzhalter im Skript: {text}"
    );
    assert!(!text.contains("HF_TOKEN=‹"));
    assert!(
        export
            .notes
            .iter()
            .any(|n| n.contains("HF_TOKEN") && n.contains("VLLM_DECK_API_KEY"))
    );
}

/// CMD-006/AK1 (Form): Mit Konfigurationsdatei schreibt das Skript die Datei neben sich und
/// übergibt diesen Ort.
#[test]
fn cmd_006_ak1_skript_mit_konfigurationsdatei() {
    let export = export_shell(
        "x",
        &plan(Some(
            "server:\n  key: \"‹geheim:api_key›\"\n  cost: \"$5 `id`\"\n",
        )),
        "/run/deck/server.yaml",
    );
    let text = &export.files[0].content;
    assert!(
        text.contains(r#"CONFIG="$(dirname "$0")/x.yaml""#),
        "{text}"
    );
    assert!(
        text.contains(r#""--config" "$CONFIG""#) || text.contains(r#"--config "$CONFIG""#),
        "{text}"
    );
    assert!(text.contains("key: \"${VLLM_DECK_API_KEY}\""), "{text}");
    assert!(text.contains(r#"cost: "\$5 \`id\`""#), "{text}");
}

/// Wörter einer ExecStart-Zeile nach den Regeln von systemd zerlegen (nur für den Test).
fn systemd_words(line: &str, env: &BTreeMap<&str, &str>) -> Vec<String> {
    let mut words = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ' ' {
            continue;
        }
        assert_eq!(c, '"', "jedes Wort ist gequotet: {line}");
        let mut w = String::new();
        loop {
            match chars.next().unwrap() {
                '"' => break,
                '\\' => w.push(chars.next().unwrap()),
                '$' if chars.peek() == Some(&'$') => {
                    chars.next();
                    w.push('$');
                }
                '$' if chars.peek() == Some(&'{') => {
                    chars.next();
                    let name: String = chars.by_ref().take_while(|c| *c != '}').collect();
                    w.push_str(env[name.as_str()]);
                }
                '%' => {
                    assert_eq!(chars.next(), Some('%'));
                    w.push('%');
                }
                other => w.push(other),
            }
        }
        words.push(w);
    }
    words
}

/// CMD-006/AK3 und Form der Dienstdatei (zu AK2): dieselben Argumente; geheime Werte
/// kommen aus einer Umgebungsdatei, die der Benutzer füllt.
#[test]
fn cmd_006_ak2_ak3_systemd_dienst() {
    let p = plan(None);
    let export = export_systemd("Qwen lang", &p, "/run/deck/server.yaml");
    let unit = export
        .files
        .iter()
        .find(|f| f.name == "vllm-deck-qwen-lang.service")
        .unwrap();
    let text = &unit.content;
    assert!(
        text.contains("[Service]")
            && text.contains("[Install]")
            && text.contains("WantedBy=default.target")
    );
    assert!(text.contains("EnvironmentFile=%h/.config/vllm-deck/export/qwen-lang.env"));
    assert!(text.contains("Environment=\"PLAIN=x y\""));
    assert!(text.contains("TimeoutStopSec=13"));
    assert!(!text.contains("‹geheim"));
    let exec = text
        .lines()
        .find_map(|l| l.strip_prefix("ExecStart="))
        .unwrap();
    let env = BTreeMap::from([("VLLM_DECK_API_KEY", "sk-1")]);
    let words = systemd_words(exec, &env);
    let mut expected = vec![p.command.program.clone()];
    expected.extend(p.command.args.iter().map(|a| {
        if a == &mask_placeholder("api_key") {
            "sk-1".to_string()
        } else {
            a.clone()
        }
    }));
    assert_eq!(words, expected);
    let example = export
        .files
        .iter()
        .find(|f| f.name == "qwen-lang.env.example")
        .unwrap();
    assert_eq!(
        example
            .content
            .lines()
            .filter(|l| !l.starts_with('#'))
            .collect::<Vec<_>>(),
        vec!["HF_TOKEN=", "VLLM_DECK_API_KEY="]
    );
}

/// CMD-007/AK1 (Form): Konfigurationsdatei im Format von `vllm serve --config`.
#[test]
fn cmd_007_ak1_konfigurationsdatei_der_engine() {
    let mut s = LaunchSettings {
        model_ref: Some("Qwen/Qwen3-8B".into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--port"), json!(8001));
    s.set(ParamPath::top("--enable-prefix-caching"), json!(false));
    s.set(ParamPath::top("--allowed-origins"), json!(["a", "b c"]));
    s.set(
        ParamPath::top("--override-generation-config"),
        json!({"temperature": 0.5}),
    );
    s.set(ParamPath::top("--api-key"), secret_value("api_key"));
    let export = export_engine_config("Qwen lang", &s, &cli_schema(), Some("model")).unwrap();
    assert_eq!(export.files[0].name, "qwen-lang.yaml");
    assert_eq!(
        export.files[0].content,
        concat!(
            "model: \"Qwen/Qwen3-8B\"\n",
            "allowed-origins: [\"a\", \"b c\"]\n",
            "enable-prefix-caching: false\n",
            "override-generation-config: \"{\\\"temperature\\\":0.5}\"\n",
            "port: 8001\n",
        )
    );
    assert!(
        export.notes.iter().any(|n| n.contains("--api-key")),
        "geheime Werte nicht enthalten"
    );
}

#[test]
fn dateinamen() {
    assert_eq!(slug("Qwen3 8B (lang) – ROCm"), "qwen3-8b-lang-rocm");
    assert_eq!(slug("..."), "preset");
}

fn cli_schema() -> deck_core::schema::ParamSchema {
    use deck_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: vec![
                ParamDef::new("--port", ValueType::Integer),
                ParamDef::new(
                    "--enable-prefix-caching",
                    ValueType::Bool {
                        negation: Some("--disable-prefix-caching".into()),
                    },
                ),
                ParamDef::new("--allowed-origins", ValueType::StringList),
                ParamDef::new("--override-generation-config", ValueType::JsonObject),
                ParamDef::new("--api-key", ValueType::String),
            ],
        }],
    }
}
