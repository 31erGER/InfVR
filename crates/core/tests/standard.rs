//! Standard-Templates je Modell (CMD-010) und Vorlagen mit mehreren Fassungen (CMD-009/AK12).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};

use infvr_core::preset::ServerPreset;
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::settings::ParamPath;
use infvr_core::standard::{StandardPreset, give_names, matching, standard_id};
use infvr_core::template::{PresetTemplate, TemplateFacts, instantiate};
use serde_json::json;
use uuid::Uuid;

const GROUP: &str = r#"
id = "gross"
title = "Großes Modell"
purpose = "Für mehrere Agenten gleichzeitig."
engine = "mock"
entry = "eintrag"
model_name = "gross"
checked = false
source = "Modellkarte"
provisional = ["parallel"]

[values]
platz = "disk"

[[variants]]
when = "display_on_gpu"
values = { parallel = 4 }

[[variants]]
when = "gpu_headless"
values = { parallel = 8 }

[[alternatives]]
id = "eine-sitzung"
title = "Großes Modell – eine Sitzung"
purpose = "Für eine einzelne lange Unterhaltung."
model_name = "gross-lang"
values = { parallel = 1 }

[[alternatives]]
id = "ram"
title = "Großes Modell – im Arbeitsspeicher"
values = { platz = "ram" }
"#;

fn schema() -> ParamSchema {
    ParamSchema {
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: vec![
                ParamDef::new("--platz", ValueType::String),
                ParamDef::new("--parallel", ValueType::Integer),
                ParamDef::new("--model", ValueType::String),
            ],
        }],
        source: SchemaSource::HelpOutput,
    }
}

/// CMD-009/AK12: Jede Fassung ist eine eigene Vorlage; ihre Werte gehen denen der Vorlage und
/// den Fassungen nach Bildschirm vor.
#[test]
fn cmd_009_ak12_fassungen() {
    let all = PresetTemplate::all_from_toml(GROUP, "gross.toml").unwrap();
    let ids: Vec<&str> = all.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["gross", "gross-eine-sitzung", "gross-ram"]);
    assert_eq!(
        all[1].purpose.as_deref(),
        Some("Für eine einzelne lange Unterhaltung.")
    );
    assert_eq!(all[1].model_name.as_deref(), Some("gross-lang"));
    assert_eq!(all[2].model_name.as_deref(), Some("gross"));
    assert_eq!(all[2].entry.as_deref(), Some("eintrag"));

    let facts = TemplateFacts {
        display_on_gpu: Some(true),
        display_detail: "Bildschirm".into(),
        model_path: None,
    };
    let values = |t: &PresetTemplate| {
        let r = instantiate(t, &facts, &schema());
        assert!(r.deviations.is_empty(), "{:?}", r.deviations);
        (
            r.settings.values[&ParamPath::top("--platz")].clone(),
            r.settings.values[&ParamPath::top("--parallel")].clone(),
        )
    };
    assert_eq!(values(&all[0]), (json!("disk"), json!(4)));
    assert_eq!(values(&all[1]), (json!("disk"), json!(1)));
    assert_eq!(values(&all[2]), (json!("ram"), json!(4)));
    // vorläufig bleibt vorläufig; ohne Bildschirmangabe bleibt der feste Wert gesetzt
    let r = instantiate(&all[1], &TemplateFacts::default(), &schema());
    assert_eq!(r.settings.values[&ParamPath::top("--parallel")], json!(1));
    assert_eq!(r.provisional, [ParamPath::top("--parallel")]);
    assert!(r.unset.is_empty());
}

/// CMD-009/AK12: fehlerhafte Fassungen mit Datei und Grund
#[test]
fn cmd_009_ak12_fassungen_geprueft() {
    for (from, to, why) in [
        ("id = \"ram\"", "id = \"eine-sitzung\"", "doppelt"),
        ("id = \"ram\"", "id = \"Im RAM\"", "a–z"),
        ("values = { platz = \"ram\" }", "values = {}", "keine Werte"),
        (
            "title = \"Großes Modell – im Arbeitsspeicher\"",
            "title = \" \"",
            "title",
        ),
    ] {
        let e = PresetTemplate::all_from_toml(&GROUP.replace(from, to), "gross.toml").unwrap_err();
        assert!(e.contains("gross.toml") && e.contains(why), "{why}: {e}");
    }
}

/// CMD-009/AK11: ohne Modellnamen der Vorlage gilt der aus der Modellangabe, auch als Name des
/// Abschnitts, in dem die Engine das Modell führt
#[test]
fn cmd_009_ak11_name_aus_der_modellangabe() {
    let t = PresetTemplate::from_toml(
        "id = \"allgemein\"\ntitle = \"Vorgaben\"\nengine = \"mock\"\nchecked = true\nsource = \"-\"\n[values]\nmodel = \"{model_path}\"\n",
        "allgemein.toml",
    )
    .unwrap();
    let mut s = schema();
    s.sections[0].params.pop();
    s.sections.push(SectionDef {
        key: "models".into(),
        repeatable: true,
        params: vec![ParamDef::new("model", ValueType::String)],
    });
    let facts = TemplateFacts {
        model_path: Some("/m/Klein-7B.rad".into()),
        ..TemplateFacts::default()
    };
    let r = instantiate(&t, &facts, &s);
    assert_eq!(
        r.settings.values[&ParamPath::instance("models", "klein-7b", "model")],
        json!("/m/Klein-7B.rad")
    );
}

/// CMD-010/AK1: Vorlagen zum Eintrag des Modells; die ohne Eintrag nur, wenn es keine gibt.
#[test]
fn cmd_010_ak1_passende_vorlagen() {
    let mut all = PresetTemplate::all_from_toml(GROUP, "gross.toml").unwrap();
    let plain = |id: &str, engine: &str| {
        PresetTemplate::from_toml(
            &format!("id = \"{id}\"\ntitle = \"T\"\nengine = \"{engine}\"\nchecked = true\nsource = \"-\"\n"),
            "t.toml",
        )
        .unwrap()
    };
    all.push(plain("allgemein", "mock"));
    all.push(plain("andere", "vllm"));
    let ids = |engine: &str, entries: &[&str]| -> Vec<String> {
        let entries: BTreeSet<String> = entries.iter().map(|e| e.to_string()).collect();
        matching(&all, engine, &entries)
            .into_iter()
            .map(|t| t.id.clone())
            .collect()
    };
    assert_eq!(
        ids("mock", &["eintrag", "x"]),
        ["gross", "gross-eine-sitzung", "gross-ram"]
    );
    assert_eq!(ids("mock", &[]), ["allgemein"]);
    assert_eq!(ids("vllm", &["eintrag"]), ["andere"]);
    assert!(ids("radiance", &[]).is_empty());
}

/// CMD-010/AK2: dieselbe Kennung bei jedem Aufruf, eine andere je Vorlage, Installation, Modell
#[test]
fn cmd_010_ak2_feste_kennung() {
    let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let id = standard_id("gross", a, "/m/x.rad");
    assert_eq!(id, standard_id("gross", a, "/m/x.rad"));
    for other in [
        standard_id("gross-ram", a, "/m/x.rad"),
        standard_id("gross", b, "/m/x.rad"),
        standard_id("gross", a, "/m/y.rad"),
        standard_id("gross", a, ""),
    ] {
        assert_ne!(id, other);
    }
}

/// CMD-010/AK4: Der Modellname gilt für das erste Standard-Preset und nie gegen ein eigenes.
#[test]
fn cmd_010_ak4_eigene_namen_gehen_vor() {
    let standard = |name: &str, model_name: &str| StandardPreset {
        preset: ServerPreset::new(standard_id(name, Uuid::nil(), ""), name, Uuid::nil()),
        model: "M".into(),
        model_name: model_name.into(),
        taken_by: None,
        purpose: None,
        checked: false,
        source: "-".into(),
        notes: vec![],
    };
    let mut list = vec![
        standard("A", "klein"),
        standard("B", "gross"),
        standard("C", "gross"),
        standard("D", ""),
    ];
    give_names(
        &mut list,
        &BTreeMap::from([("klein".to_string(), "Mein Klein".to_string())]),
    );
    let names: Vec<&[String]> = list.iter().map(|s| s.preset.aliases.as_slice()).collect();
    assert!(names[0].is_empty() && names[2].is_empty() && names[3].is_empty());
    assert_eq!(names[1], ["gross"]);
    assert_eq!(list[0].taken_by.as_deref(), Some("Mein Klein"));
    assert_eq!(list[1].taken_by, None);
    assert_eq!(list[2].taken_by.as_deref(), Some("B"));
    assert_eq!(list[3].taken_by, None);
}
