//! Modell-Endpunkt ohne E/A (Spec v1.6): Standard-Preset und Namen, Lesen und Ersetzen des
//! Felds `model`, Steuerung der Wechsel mit Zeit von außen.

// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use infvr_core::app_settings::{AppSettings, Setting};
use infvr_core::gateway::{
    Action, FixedConflict, FixedNames, ModelField, ModelNames, Observed, Rejection, Resolution,
    Route, SchedConfig, Scheduler, StopReason, defaults_to_clear, fill_names, fixed_name_conflicts,
    is_listed, name_conflicts, preset_names, read_model, replace_model, resolve_name, routes, slug,
    suggest_name, with_model_names,
};
use infvr_core::preset::ServerPreset;
use infvr_core::settings::ParamPath;
use proptest::prelude::*;
use serde_json::json;
use uuid::Uuid;

/// Eindeutige Kennung je Aufruf (ohne Zufall)
fn id() -> Uuid {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    Uuid::from_u128(u128::from(
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
    ))
}

fn preset(name: &str, model: &str) -> ServerPreset {
    let mut p = ServerPreset::new(id(), name, Uuid::nil());
    p.settings.model_ref = Some(model.into());
    p
}

fn served() -> ModelNames {
    ModelNames::Param {
        param: ParamPath::top("--served-model-name"),
        comma_separated: false,
    }
}

// --- Standard-Preset (CMD-008) --------------------------------------------------------

/// CMD-008/AK5: Markierung und Namen stehen in der Preset-Datei und überstehen eine Kopie.
#[test]
fn cmd_008_ak5_markierung_in_der_datei() {
    let mut p = preset("schnell", "/modelle/qwen");
    p.default_for_model = true;
    p.aliases = vec!["qwen".into(), "coder".into()];
    p.single_model = true;
    let text = p.to_toml().unwrap();
    assert!(text.contains("default_for_model = true"), "{text}");
    let copy = ServerPreset::from_toml(&text.clone()).unwrap();
    assert_eq!(copy, p);
    // ohne Markierung bleibt die Datei wie bisher
    let plain = preset("x", "m").to_toml().unwrap();
    assert!(!plain.contains("default_for_model"));
    assert!(!plain.contains("aliases"));
    assert!(ServerPreset::from_toml(&plain).unwrap().aliases.is_empty());
}

/// CMD-008/AK1: Je Modell höchstens ein Standard; das Markieren hebt die bisherige
/// Markierung desselben Modells auf, andere Modelle bleiben.
#[test]
fn cmd_008_ak1_hoechstens_ein_standard() {
    let mut a = preset("a", "/m/eins");
    a.default_for_model = true;
    let mut b = preset("b", "/m/eins");
    let mut c = preset("c", "/m/zwei");
    c.default_for_model = true;
    let entry = id();
    let mut d = preset("d", "/anderer/pfad");
    d.settings.model_entry = Some(entry);
    d.default_for_model = true;
    let mut e = preset("e", "/m/eins");
    e.settings.model_entry = Some(entry);
    b.default_for_model = true;
    let all = vec![a.clone(), b.clone(), c.clone(), d.clone()];
    assert_eq!(defaults_to_clear(&all, &b), vec![a.id]);
    // derselbe Katalogeintrag zählt, nicht der Pfad
    e.default_for_model = true;
    assert_eq!(defaults_to_clear(&all, &e), vec![d.id]);
    // ohne Markierung wird nichts aufgehoben
    b.default_for_model = false;
    assert!(defaults_to_clear(&all, &b).is_empty());
}

// --- Namen (GW-003) ---------------------------------------------------------------------

/// GW-003/AK1: Der Name ist der, unter dem die Engine das Modell anbietet; dazu Aliase.
#[test]
fn gw_003_ak1_name_der_engine_und_aliase() {
    let mut p = preset("p", "/modelle/qwen");
    let names = |p: &ServerPreset| {
        preset_names(p, &served(), true)
            .into_iter()
            .map(|n| n.name)
            .collect::<Vec<_>>()
    };
    // ohne Namensparameter: die Modellangabe
    assert_eq!(names(&p), vec!["/modelle/qwen"]);
    p.settings
        .values
        .insert(ParamPath::top("--served-model-name"), json!(["qwen", "q"]));
    p.aliases = vec!["coder".into(), "qwen".into()];
    assert_eq!(names(&p), vec!["qwen", "q", "coder"]);
    // Text statt Liste
    p.settings
        .values
        .insert(ParamPath::top("--served-model-name"), json!("qwen"));
    assert_eq!(names(&p), vec!["qwen", "coder"]);
}

/// GW-003/AK3: Beim Start nimmt die Engine alle Namen an, wo der Parameter mehrere Werte
/// nimmt; die Modellangabe bleibt der erste Name.
#[test]
fn gw_003_ak3_namen_an_die_engine() {
    let mut p = preset("p", "/modelle/qwen");
    p.aliases = vec!["coder".into()];
    let s = with_model_names(&p, &served(), true);
    assert_eq!(
        s.values[&ParamPath::top("--served-model-name")],
        json!(["/modelle/qwen", "coder"])
    );
    p.settings
        .values
        .insert(ParamPath::top("--served-model-name"), json!(["qwen"]));
    let s = with_model_names(&p, &served(), true);
    assert_eq!(
        s.values[&ParamPath::top("--served-model-name")],
        json!(["qwen", "coder"])
    );
    // ohne Aliase unverändert
    p.aliases.clear();
    assert_eq!(with_model_names(&p, &served(), true), p.settings);
    // einzelner Wert: nichts übergeben, der Endpunkt ersetzt das Feld (AK4)
    p.aliases = vec!["coder".into()];
    assert_eq!(with_model_names(&p, &served(), false), p.settings);
    let names = preset_names(&p, &served(), false);
    assert_eq!(names[0].rewrite_to, None);
    assert_eq!(names[1].name, "coder");
    assert_eq!(names[1].rewrite_to.as_deref(), Some("qwen"));
}

/// GW-003/AK4: Wo die Engine keine weiteren Namen annimmt, wird auf ihren Namen ersetzt.
#[test]
fn gw_003_ak4_ersetzen_wo_die_engine_keine_namen_annimmt() {
    let mut p = preset("p", "mock");
    p.aliases = vec!["schnell".into()];
    let names = preset_names(&p, &ModelNames::ModelRef, false);
    assert_eq!(names[0].name, "mock");
    assert_eq!(names[0].rewrite_to, None);
    assert_eq!(names[1].rewrite_to.as_deref(), Some("mock"));
}

/// GW-013/AK1: Engines mit eigenem Modellwechsel: alle Modelle eines Presets und ihre
/// Aliase führen zu diesem Preset.
#[test]
fn gw_013_ak1_alle_modelle_eines_presets() {
    let mut p = preset("r", "");
    p.settings.model_ref = None;
    let v = &mut p.settings.values;
    v.insert(
        ParamPath::instance("models", "qwen", "model"),
        json!("/m/q.rad"),
    );
    v.insert(
        ParamPath::instance("models", "qwen", "aliases"),
        json!(["coder"]),
    );
    v.insert(
        ParamPath::instance("models", "glm", "model"),
        json!("/m/g.rad"),
    );
    v.insert(ParamPath::section("server", "port"), json!(8123));
    p.aliases = vec!["alles".into()];
    let names = preset_names(
        &p,
        &ModelNames::Instances {
            section: "models".into(),
            aliases: Some("aliases".into()),
            model: Some("model".into()),
        },
        true,
    );
    let list: Vec<_> = names.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(list, vec!["glm", "qwen", "coder", "alles"]);
    assert!(names[..3].iter().all(|n| n.rewrite_to.is_none()));
    assert_eq!(names[3].rewrite_to.as_deref(), Some("glm"));
}

/// MDL-011/AK1: Das gewählte Modell steht bei einer Engine mit benannten Modellen in deren
/// Eintrag: ohne Eintrag in einem neuen, sonst im einzigen; bei mehreren bleibt alles, wie es
/// in den Parametern steht.
#[test]
fn mdl_011_ak1_gewaehltes_modell_im_eintrag() {
    let names = ModelNames::Instances {
        section: "models".into(),
        aliases: None,
        model: Some("model".into()),
    };
    let path = |i: &str, n: &str| ParamPath::instance("models", i, n);
    let mut p = preset("Radiance", "/m/Qwen4-35B-A3B-iq4r.rad");
    infvr_core::gateway::with_model_instance(&mut p.settings, &names);
    assert_eq!(
        p.settings.get(&path("qwen4-35b-a3b-iq4r", "model")),
        Some(&json!("/m/Qwen4-35B-A3B-iq4r.rad"))
    );
    assert_eq!(
        preset_names(&p, &names, false)[0].name,
        "qwen4-35b-a3b-iq4r"
    );

    let mut p = preset("Radiance", "/m/neu.rad");
    p.settings.set(path("qwen", "max-num-seqs"), json!(4));
    p.settings.set(path("qwen", "model"), json!("/m/alt.rad"));
    infvr_core::gateway::with_model_instance(&mut p.settings, &names);
    assert_eq!(
        p.settings.get(&path("qwen", "model")),
        Some(&json!("/m/neu.rad"))
    );

    p.settings.set(path("glm", "model"), json!("/m/g.rad"));
    p.settings.model_ref = Some("/m/drittes.rad".into());
    let before = p.settings.clone();
    infvr_core::gateway::with_model_instance(&mut p.settings, &names);
    assert_eq!(p.settings, before);
    // andere Engines nehmen das Modell als Argument
    let mut q = preset("vLLM", "/m/x");
    let before = q.settings.clone();
    infvr_core::gateway::with_model_instance(&mut q.settings, &ModelNames::ModelRef);
    assert_eq!(q.settings, before);
}

/// GW-003/AK2, AK5: Doppelt eingetragene Namen werden mit beiden Presets genannt; verglichen
/// wird genau. Was nur die Engine vorgibt, ist kein Konflikt (AK7).
#[test]
fn gw_003_ak2_ak5_doppelte_namen() {
    let mut a = preset("Erstes", "qwen");
    a.aliases = vec!["coder".into()];
    let mut b = preset("Zweites", "glm");
    b.aliases = vec!["coder".into(), "Qwen".into(), "qwen ".into()];
    let conflicts = name_conflicts(&[&a, &b]);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(conflicts[0].name, "coder");
    assert_eq!(conflicts[0].presets, vec!["Erstes", "Zweites"]);
    // derselbe Name zweimal im selben Preset ist kein Konflikt
    let mut c = preset("Drittes", "x");
    c.aliases = vec!["x".into()];
    let names = preset_names(&c, &ModelNames::ModelRef, false);
    assert_eq!(names.len(), 1);
}

/// GW-003/AK6: Form der vergebenen Namen.
#[test]
fn gw_003_ak6_form_der_namen() {
    for (text, name) in [
        ("Qwen4 auf Engine A", "qwen4-auf-engine-a"),
        (
            "Qwen3.8-27B · größer (Übung)",
            "qwen3.8-27b-groesser-uebung",
        ),
        ("  --x__y--  ", "x-y"),
        ("Straße", "strasse"),
        ("模型", ""),
        ("...", ""),
    ] {
        assert_eq!(slug(text), name, "{text}");
    }
}

/// GW-003/AK6: Vergeben wird der Name des Modells in der Engine, bei einem Pfad dessen letzter
/// Teil; ist er vergeben, der Name des Presets, zuletzt mit Nummer. Mehrere Modelle in einem
/// Preset geben keinen Namen vor.
#[test]
fn gw_003_ak6_vergabe() {
    let free = |taken: &[&str]| taken.iter().map(|s| s.to_string()).collect();
    let p = preset("Qwen4 schnell", "/modelle/Qwen4-35B.rad");
    let own = vec!["/modelle/Qwen4-35B.rad".to_string()];
    assert_eq!(suggest_name(&p, &own, &free(&[])), "qwen4-35b");
    assert_eq!(
        suggest_name(&p, &own, &free(&["qwen4-35b"])),
        "qwen4-schnell"
    );
    assert_eq!(
        suggest_name(
            &p,
            &own,
            &free(&["qwen4-35b", "qwen4-schnell", "qwen4-schnell-2"])
        ),
        "qwen4-schnell-3"
    );
    assert_eq!(
        suggest_name(&p, &["Qwen/Qwen4-8B".into()], &free(&[])),
        "qwen4-8b"
    );
    let two = vec!["erstes".to_string(), "zweites".to_string()];
    assert_eq!(suggest_name(&p, &two, &free(&[])), "qwen4-schnell");
    // ohne brauchbare Zeichen bleibt ein fester Anfang
    let odd = preset("模型", "");
    assert_eq!(suggest_name(&odd, &[], &free(&[])), "template");
    assert_eq!(suggest_name(&odd, &[], &free(&["template"])), "template-2");
}

/// GW-003/AK6: Presets ohne Namen bekommen beim Lesen einen, eindeutig unter allen Presets und
/// festen Namen; eingetragene Namen bleiben, wie sie sind.
#[test]
fn gw_003_ak6_namen_beim_lesen() {
    let mut a = preset("Erstes", "/m/qwen4");
    a.aliases = vec!["glm".into()];
    let b = preset("Zweites", "/m/glm");
    let c = preset("Local Default", "/m/local-default");
    let mut presets = vec![a, b, c];
    let filled = fill_names(
        &mut presets,
        |p| p.settings.model_ref.clone().into_iter().collect(),
        &["local-default", "active", ""],
    );
    assert_eq!(filled, [presets[1].id, presets[2].id].into());
    assert_eq!(presets[0].aliases, ["glm"]);
    assert_eq!(presets[1].aliases, ["zweites"]);
    assert_eq!(presets[2].aliases, ["local-default-2"]);
}

/// GW-003/AK1, AK7: Jedes Preset ist unter seinem eingetragenen Namen erreichbar, auch zwei
/// desselben Modells. Namen der Engine führen zum einzigen Träger oder zum Standard-Preset;
/// ein eingetragener Name geht vor; sonst ist der Name mehrdeutig und führt nirgendwohin.
#[test]
fn gw_003_ak1_ak7_rang_der_namen() {
    let mut a = preset("Kurz", "/m/qwen4");
    a.aliases = vec!["qwen4".into()];
    let mut b = preset("Lang", "/m/qwen4");
    b.aliases = vec!["qwen4-lang".into()];
    let table = |list: &[&ServerPreset]| {
        let entries: Vec<_> = list
            .iter()
            .map(|p| (*p, preset_names(p, &ModelNames::ModelRef, false)))
            .collect();
        routes(&entries)
    };
    let t = table(&[&a, &b]);
    assert_eq!(t.routes["qwen4"].preset, a.id);
    assert_eq!(t.routes["qwen4"].rewrite_to.as_deref(), Some("/m/qwen4"));
    assert_eq!(t.routes["qwen4-lang"].preset, b.id);
    assert!(!t.routes.contains_key("/m/qwen4"));
    assert_eq!(t.ambiguous["/m/qwen4"], [a.id, b.id]);
    // Standard-Preset entscheidet
    b.default_for_model = true;
    let t = table(&[&a, &b]);
    assert_eq!(t.routes["/m/qwen4"].preset, b.id);
    assert!(t.ambiguous.is_empty());
    // zwei Standard-Presets: wieder mehrdeutig
    a.default_for_model = true;
    assert_eq!(table(&[&a, &b]).ambiguous["/m/qwen4"], [a.id, b.id]);
    // nur ein Träger
    assert_eq!(table(&[&a]).routes["/m/qwen4"].preset, a.id);
    // eingetragener Name vor dem der Engine, gleich in welcher Reihenfolge
    let mut c = preset("Drittes", "/m/glm");
    c.aliases = vec!["/m/qwen4".into()];
    for order in [[&c, &a], [&a, &c]] {
        assert_eq!(table(&order).routes["/m/qwen4"].preset, c.id);
    }
}

/// GW-002/AK1: Dateipfade stehen nicht in der Liste, Kennungen mit Schrägstrich schon.
#[test]
fn gw_002_ak1_pfade_nicht_in_der_liste() {
    assert!(is_listed("qwen4") && is_listed("Qwen/Qwen4-8B"));
    assert!(!is_listed("/modelle/qwen4"));
}

// --- Feste Namen (GW-016, GW-017) ------------------------------------------------------

/// GW-016/AK2, GW-017/AK2, GW-003/AK5: Reihenfolge der Auflösung (Spec v1.9 §2.2): fester
/// Name, dann der Name für den laufenden Server, dann Namen der Presets; genauer Vergleich.
/// GW-016/AK6: ohne Ziel bleibt der feste Name erkennbar, damit der Endpunkt 404 nennen kann.
#[test]
fn gw_016_ak2_ak6_gw_017_ak2_aufloesung() {
    let a = preset("Erstes", "qwen");
    let entries = vec![(&a, preset_names(&a, &ModelNames::ModelRef, false))];
    let table = routes(&entries).routes;
    let target = id();
    let names = FixedNames {
        fixed: "local-default",
        target: Some(target),
        active: "active",
    };
    assert_eq!(
        resolve_name("local-default", &names, &table),
        Resolution::Fixed(Some(target))
    );
    assert_eq!(resolve_name("active", &names, &table), Resolution::Active);
    assert_eq!(
        resolve_name("qwen", &names, &table),
        Resolution::Preset(Route {
            preset: a.id,
            rewrite_to: None
        })
    );
    for unknown in ["Local-Default", "local-default ", "ACTIVE", "qwe"] {
        assert_eq!(
            resolve_name(unknown, &names, &table),
            Resolution::Unknown,
            "{unknown:?}"
        );
    }
    // ohne Ziel: Fixed(None) → 404 mit Hinweis auf die Einstellung
    let none = FixedNames {
        target: None,
        ..names
    };
    assert_eq!(
        resolve_name("local-default", &none, &table),
        Resolution::Fixed(None)
    );
    // leere Namen sind abgeschaltet und passen auf nichts
    let off = FixedNames {
        fixed: "",
        target: Some(target),
        active: "",
    };
    assert_eq!(resolve_name("", &off, &table), Resolution::Unknown);
    assert_eq!(resolve_name("active", &off, &table), Resolution::Unknown);
}

/// GW-016/AK7, GW-017/AK4: Ein fester Name, der mit einem Modellnamen eines erreichbaren
/// Presets zusammenfällt, wird mit beiden Seiten gemeldet; abgeschaltete Namen nie.
#[test]
fn gw_016_ak7_gw_017_ak4_namenskonflikt_mit_presets() {
    let mut a = preset("Erstes", "qwen");
    a.aliases = vec!["active".into()];
    let b = preset("Zweites", "local-default");
    let entries: Vec<_> = [&a, &b]
        .into_iter()
        .map(|p| (p, preset_names(p, &ModelNames::ModelRef, false)))
        .collect();
    let names = FixedNames {
        fixed: "local-default",
        target: None,
        active: "active",
    };
    let conflicts = fixed_name_conflicts(&names, &entries);
    assert_eq!(
        conflicts,
        vec![
            FixedConflict {
                setting: "gateway_fixed_name".into(),
                name: "local-default".into(),
                presets: vec!["Zweites".into()],
            },
            FixedConflict {
                setting: "gateway_active_name".into(),
                name: "active".into(),
                presets: vec!["Erstes".into()],
            },
        ]
    );
    assert!(conflicts[0].to_string().contains("Zweites"));
    assert!(conflicts[0].to_string().contains("gateway_fixed_name"));
    let off = FixedNames {
        fixed: "",
        target: None,
        active: "",
    };
    assert!(fixed_name_conflicts(&off, &entries).is_empty());
}

// --- Feld `model` (GW-007) ------------------------------------------------------------

/// GW-007/AK4: Gelesen wird nur `model` auf oberster Ebene, gleich für alle Pfade.
#[test]
fn gw_007_ak4_modell_auf_oberster_ebene() {
    let read = |s: &str| read_model(s.as_bytes());
    assert_eq!(read(r#"{"model":"a","x":1}"#), ModelField::Name("a".into()));
    assert_eq!(
        read(
            r#" { "messages":[{"model":"falsch"}], "meta":{"model":"auch"}, "model" : "rich\"tig" } "#
        ),
        ModelField::Name("rich\"tig".into())
    );
    assert_eq!(read(r#"{"input":"model"}"#), ModelField::Absent);
    assert_eq!(read(""), ModelField::Absent);
    assert_eq!(read("kein json"), ModelField::Absent);
    assert_eq!(read(r#"{"model":42}"#), ModelField::Absent);
    assert_eq!(read(r#"{"model":"esc"}"#), ModelField::Name("esc".into()));
    assert_eq!(read(r#"["model","a"]"#), ModelField::Absent);
}

/// GW-007/AK1, GW-003/AK4: Ersetzt wird ausschließlich der Wert von `model`; alle anderen
/// Bytes bleiben gleich.
#[test]
fn gw_007_ak1_nur_das_feld_model() {
    let body = br#"{"messages":[{"role":"user","content":"hi \"model\": x"}],  "model" :"coder" ,"stream":true}"#;
    let out = replace_model(body, "qwen\"2").unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        r#"{"messages":[{"role":"user","content":"hi \"model\": x"}],  "model" :"qwen\"2" ,"stream":true}"#
    );
    assert!(replace_model(br#"{"x":1}"#, "a").is_none());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    /// GW-007/AK1: Für beliebige Objekte ändert das Ersetzen nur den Modellnamen.
    #[test]
    fn gw_007_ak1_ersetzen_beliebiger_koerper(
        before in proptest::collection::btree_map("[a-z]{1,6}", any::<i32>(), 0..4),
        text in "\\PC{0,20}",
        name in "\\PC{0,12}",
        neu in "\\PC{0,12}",
        spaces in "[ \n\t]{0,3}",
    ) {
        let mut obj = serde_json::Map::new();
        for (k, v) in &before {
            if k != "model" {
                obj.insert(k.clone(), json!({"model": text, "n": v}));
            }
        }
        let head = serde_json::to_string(&obj).unwrap();
        let body = format!(
            "{}{spaces}\"model\"{spaces}:{spaces}{}{spaces}}}",
            if obj.is_empty() { "{".to_string() } else { format!("{},", &head[..head.len() - 1]) },
            serde_json::to_string(&name).unwrap()
        );
        prop_assert_eq!(read_model(body.as_bytes()), ModelField::Name(name.clone()));
        let out = replace_model(body.as_bytes(), &neu).unwrap();
        prop_assert_eq!(read_model(&out), ModelField::Name(neu.clone()));
        let expected = body.replacen(
            &format!("{spaces}{}{spaces}}}", serde_json::to_string(&name).unwrap()),
            &format!("{spaces}{}{spaces}}}", serde_json::to_string(&neu).unwrap()),
            1,
        );
        prop_assert_eq!(String::from_utf8(out).unwrap(), expected);
    }
}

// --- Einstellungen ---------------------------------------------------------------------

/// GW-001/AK1, GW-006/AK3, GW-007/AK7, GW-008/AK2, GW-009/AK1, AK2: Vorgaben und Bereiche.
#[test]
fn gw_006_ak3_vorgaben_und_bereiche() {
    let s = AppSettings::default();
    assert!(!s.gateway_enabled);
    assert_eq!(s.gateway_port, 8788);
    assert_eq!(s.gateway_drain_s, 60);
    assert_eq!(s.gateway_load_s, 600);
    assert_eq!(s.gateway_min_hold_s, 0);
    assert_eq!(s.gateway_idle_s, None);
    assert_eq!(s.gateway_max_body_mib, 256);
    assert!(!s.gateway_retry_after);
    assert!(!s.gateway_autostart);
    let mut s = AppSettings::default();
    s.set(Setting::GatewayDrainS, &json!(5)).unwrap();
    s.set(Setting::GatewayIdleS, &json!(30)).unwrap();
    s.set(Setting::GatewayPort, &json!(9000)).unwrap();
    assert!(s.set(Setting::GatewayPort, &json!(80)).is_err());
    assert_eq!(s.gateway_port, 9000);
    let c = SchedConfig::from_settings(&s);
    assert_eq!(c.drain_ms, 5_000);
    assert_eq!(c.idle_ms, Some(30_000));
    s.set(Setting::GatewayIdleS, &serde_json::Value::Null)
        .unwrap();
    assert_eq!(s.gateway_idle_s, None);
    for key in [
        "gateway_enabled",
        "gateway_port",
        "gateway_drain_s",
        "gateway_load_s",
        "gateway_min_hold_s",
        "gateway_idle_s",
        "gateway_retry_after",
        "gateway_autostart",
        "gateway_max_body_mib",
    ] {
        // GW-012/AK3: jede Einstellung einzeln zurücksetzbar
        let setting = Setting::from_key(key).unwrap();
        let mut t = s.clone();
        t.reset(setting);
        let d = AppSettings::default();
        assert_eq!(
            serde_json::to_value(&t).unwrap()[key],
            serde_json::to_value(&d).unwrap()[key],
            "{key}"
        );
    }
    let toml = s.to_toml().unwrap();
    assert_eq!(AppSettings::from_toml(&toml).unwrap(), s);
}

// --- Steuerung der Wechsel ---------------------------------------------------------------

fn cfg() -> SchedConfig {
    SchedConfig {
        drain_ms: 1_000,
        load_ms: 10_000,
        min_hold_ms: 0,
        idle_ms: None,
        retry_after: false,
    }
}

fn up(p: Uuid, ready: bool) -> Observed {
    Observed::Up {
        preset: Some(p),
        ready,
    }
}

fn forwarded(acts: &[Action]) -> Vec<u64> {
    acts.iter()
        .filter_map(|a| match a {
            Action::Forward(id) => Some(*id),
            _ => None,
        })
        .collect()
}

fn has(acts: &[Action], f: impl Fn(&Action) -> bool) -> bool {
    acts.iter().any(f)
}

fn is_stop(a: &Action) -> bool {
    matches!(a, Action::Stop(_))
}

fn is_start(a: &Action) -> bool {
    matches!(a, Action::Start(_))
}

/// Läuft A und ist bereit.
fn serving(a: Uuid, config: SchedConfig) -> Scheduler {
    let mut s = Scheduler::new(config);
    s.observe(up(a, true), None, 0);
    s
}

/// Führt einen Wechsel bis zur Bereitschaft von `to` durch und gibt die Aktionen zurück.
fn complete_switch(s: &mut Scheduler, to: Uuid, now: u64) -> Vec<Action> {
    let mut acts = s.observe(Observed::Stopping, None, now);
    acts.extend(s.observe(Observed::Down, None, now));
    assert!(has(&acts, |a| *a == Action::Start(to)), "{acts:?}");
    acts.extend(s.observe(up(to, false), None, now));
    acts.extend(s.observe(up(to, true), None, now));
    acts
}

/// GW-004/AK3: Läuft kein Server, startet die Anfrage das Preset und geht nach der
/// Bereitschaft an die Engine.
#[test]
fn gw_004_ak3_start_ohne_laufenden_server() {
    let a = id();
    let mut s = Scheduler::new(cfg());
    let acts = s.observe(Observed::Down, None, 0);
    assert!(acts.is_empty());
    let acts = s.request(1, Some(a), 0);
    assert_eq!(acts.iter().filter(|a| is_start(a)).count(), 1);
    assert!(!has(&acts, is_stop));
    assert!(forwarded(&acts).is_empty());
    s.observe(up(a, false), None, 10);
    assert_eq!(s.view().waiting, 1);
    let acts = s.observe(up(a, true), None, 20);
    assert_eq!(forwarded(&acts), vec![1]);
    assert_eq!(s.view().running, 1);
}

/// GW-004/AK4: Läuft das Modell schon, wird nichts beendet oder gestartet.
#[test]
fn gw_004_ak4_laufendes_modell() {
    let a = id();
    let mut s = serving(a, cfg());
    let acts = s.request(1, Some(a), 5);
    assert_eq!(acts, vec![Action::Forward(1)]);
}

/// GW-004/AK1: Läuft A und B wird angefragt, wird A beendet, B gestartet und die Anfrage
/// nach der Bereitschaft weitergegeben.
#[test]
fn gw_004_ak1_wechsel() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    let acts = s.request(7, Some(b), 10);
    assert!(has(&acts, |x| *x == Action::Stop(StopReason::Switch)));
    assert!(!has(&acts, is_start), "erst nach dem Ende des alten");
    assert!(has(
        &acts,
        |x| matches!(x, Action::SwitchBegan { to, .. } if *to == b)
    ));
    let acts = complete_switch(&mut s, b, 20);
    assert_eq!(forwarded(&acts), vec![7]);
    assert!(has(
        &acts,
        |x| matches!(x, Action::SwitchEnded { to, error: None } if *to == b)
    ));
}

/// GW-005/AK1: Anfragen für das laufende Modell gehen sofort und gemeinsam an die Engine.
#[test]
fn gw_005_ak1_gemeinsam_an_die_engine() {
    let a = id();
    let mut s = serving(a, cfg());
    for id in 1..=4 {
        assert_eq!(forwarded(&s.request(id, Some(a), 0)), vec![id]);
    }
    assert_eq!(s.view().running, 4);
}

/// GW-005/AK2: Wartet eine Anfrage für ein anderes Modell, stellen sich spätere Anfragen
/// für das laufende Modell dahinter an.
#[test]
fn gw_005_ak2_hinter_wartender_anfrage() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    assert_eq!(forwarded(&s.request(1, Some(a), 0)), vec![1]);
    let acts = s.request(2, Some(b), 1);
    assert!(!has(&acts, is_stop), "A1 läuft noch: abarbeiten");
    let acts = s.request(3, Some(a), 2);
    assert!(forwarded(&acts).is_empty(), "A3 wartet hinter B2");
    let acts = s.finished(1, 3);
    assert!(has(&acts, is_stop));
    let acts = complete_switch(&mut s, b, 4);
    assert_eq!(forwarded(&acts), vec![2]);
    // A3 löst den Wechsel zurück aus, sobald B2 fertig ist
    let acts = s.finished(2, 5);
    assert!(has(&acts, is_stop));
    let acts = complete_switch(&mut s, a, 6);
    assert_eq!(forwarded(&acts), vec![3]);
}

/// GW-005/AK3: Alle während eines Wechsels eintreffenden Anfragen für das Zielmodell gehen
/// nach dessen Bereitschaft gemeinsam weiter.
#[test]
fn gw_005_ak3_gemeinsam_nach_dem_wechsel() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    s.request(1, Some(b), 0);
    s.observe(Observed::Stopping, None, 1);
    s.request(2, Some(b), 2);
    s.observe(Observed::Down, None, 3);
    s.request(3, Some(b), 4);
    s.observe(up(b, false), None, 5);
    s.request(4, Some(b), 6);
    assert_eq!(s.view().waiting, 4);
    let acts = s.observe(up(b, true), None, 7);
    let mut ids = forwarded(&acts);
    ids.sort_unstable();
    assert_eq!(ids, vec![1, 2, 3, 4]);
}

/// GW-006/AK1: Laufende Anfragen antworten zu Ende; der Wechsel beginnt danach.
#[test]
fn gw_006_ak1_abarbeiten_vor_dem_wechsel() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    s.request(1, Some(a), 0);
    s.request(2, Some(a), 0);
    let acts = s.request(3, Some(b), 0);
    assert!(!has(&acts, is_stop));
    assert!(!has(&s.tick(500), is_stop));
    assert!(!has(&s.finished(1, 600), is_stop));
    let acts = s.finished(2, 700);
    assert_eq!(acts.iter().filter(|a| is_stop(a)).count(), 1, "{acts:?}");
    assert!(!has(&acts, |a| matches!(a, Action::Abort(_))));
}

/// GW-006/AK2: Der Wechsel wartet, bis die laufenden Anfragen zu Ende sind; eine
/// Abarbeitungsfrist gibt es nicht und nichts wird abgebrochen.
#[test]
fn gw_006_ak2_warten_bis_zum_ende() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    s.request(1, Some(a), 0);
    let acts = s.request(2, Some(b), 100);
    assert!(!has(&acts, is_stop), "während 1 läuft, wird nicht beendet");
    assert_eq!(s.view().waiting, 1);
    // weit über die frühere Frist: nichts ändert sich, die Anfrage läuft weiter
    assert!(!has(&s.tick(1_100), is_stop));
    assert!(!has(&s.tick(1_200), |a| matches!(a, Action::Abort(_))));
    assert!(!has(&s.tick(100_000), is_stop));
    assert_eq!(s.view().running, 1);
    assert_eq!(s.view().waiting, 1);
    // erst nach dem Ende der Anfrage beginnt der Wechsel; genau ein Stop
    let acts = s.finished(1, 100_100);
    assert_eq!(acts.iter().filter(|a| is_stop(a)).count(), 1, "{acts:?}");
    let acts = complete_switch(&mut s, b, 100_200);
    assert_eq!(forwarded(&acts), vec![2]);
}

/// GW-006/AK4: Anfragen ohne Modellangabe während eines Wechsels werden sofort mit 503
/// abgewiesen und halten den Wechsel nicht auf; vorher gehen sie an den laufenden Server.
#[test]
fn gw_006_ak4_ohne_modell_haelt_keinen_wechsel_auf() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    assert_eq!(forwarded(&s.request(1, None, 0)), vec![1]);
    s.request(2, Some(b), 10);
    // Abfragen ohne Modell im Takt, solange abgearbeitet wird
    for (n, at) in [(3, 100), (4, 200), (5, 300)] {
        let acts = s.request(n, None, at);
        assert_eq!(
            acts,
            vec![Action::Reject(n, Rejection::Switching)],
            "{acts:?}"
        );
    }
    // Die vor dem Wechsel weitergegebene Anfrage endet; der Wechsel beginnt sofort.
    let acts = s.finished(1, 400);
    assert!(has(&acts, is_stop), "{acts:?}");
    // auch beim Laden
    s.observe(Observed::Down, None, 500);
    let acts = s.request(6, None, 600);
    assert_eq!(acts, vec![Action::Reject(6, Rejection::Switching)]);
    // danach wieder an den laufenden Server
    s.observe(up(b, true), None, 700);
    assert_eq!(forwarded(&s.request(7, None, 800)), vec![7]);
}

/// GW-008/AK2: Ist das Modell nicht innerhalb der Ladefrist bereit, erhalten die wartenden
/// Anfragen 503.
#[test]
fn gw_008_ak2_ladefrist() {
    let b = id();
    let mut s = Scheduler::new(cfg());
    s.observe(Observed::Down, None, 0);
    s.request(1, Some(b), 0);
    s.observe(up(b, false), None, 10);
    s.request(2, Some(b), 5_000);
    assert!(s.tick(9_999).is_empty());
    let acts = s.tick(10_000);
    assert!(has(&acts, |x| *x == Action::Reject(1, Rejection::LoadTimeout)));
    assert!(has(&acts, |x| *x == Action::Reject(2, Rejection::LoadTimeout)));
    assert!(has(&acts, |x| matches!(
        x,
        Action::SwitchEnded { error: Some(_), .. }
    )));
    // eine neue Anfrage wartet weiter auf dasselbe Modell, mit neuer Frist
    let acts = s.request(3, Some(b), 11_000);
    assert!(acts.is_empty(), "{acts:?}");
    assert_eq!(forwarded(&s.observe(up(b, true), None, 12_000)), vec![3]);
}

/// GW-008/AK3: Scheitert der Start, erhalten alle Wartenden 503 mit der letzten Meldung der
/// Engine; das vorherige Modell wird nicht von selbst wieder gestartet.
#[test]
fn gw_008_ak3_start_scheitert() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    s.request(1, Some(b), 0);
    s.request(2, Some(b), 0);
    s.observe(Observed::Stopping, None, 1);
    s.observe(Observed::Down, None, 2);
    s.observe(up(b, false), None, 3);
    let acts = s.observe(Observed::Down, Some("CUDA out of memory".into()), 4);
    for id in [1, 2] {
        assert!(has(&acts, |x| *x
            == Action::Reject(
                id,
                Rejection::StartFailed("CUDA out of memory".into())
            )));
    }
    assert!(!has(&acts, is_start), "kein Neustart von A");
    // Fehler direkt aus dem Startaufruf
    let mut s = Scheduler::new(cfg());
    s.observe(Observed::Down, None, 0);
    s.request(5, Some(b), 0);
    let acts = s.start_failed("Port belegt".into(), 1);
    assert_eq!(
        acts.iter()
            .filter(|a| matches!(a, Action::Reject(5, Rejection::StartFailed(_))))
            .count(),
        1
    );
    // ein veraltetes „aus" vor dem Start zählt nicht als Fehlschlag
    let mut s = Scheduler::new(cfg());
    s.observe(Observed::Down, None, 0);
    s.request(6, Some(b), 0);
    assert!(s.observe(Observed::Down, None, 1).is_empty());
}

/// GW-008/AK4: Mit „sofort antworten" erhalten Anfragen während eines Wechsels sofort 503
/// mit Wiederholungshinweis; der Wechsel läuft trotzdem.
#[test]
fn gw_008_ak4_sofort_antworten() {
    let (a, b) = (id(), id());
    let mut s = serving(
        a,
        SchedConfig {
            retry_after: true,
            ..cfg()
        },
    );
    let acts = s.request(1, Some(b), 0);
    assert!(has(&acts, |x| *x == Action::Reject(1, Rejection::Switching)));
    assert!(has(&acts, is_stop));
    let acts = s.request(2, Some(a), 1);
    assert_eq!(acts, vec![Action::Reject(2, Rejection::Switching)]);
    let acts = complete_switch(&mut s, b, 2);
    assert!(forwarded(&acts).is_empty());
    assert_eq!(s.request(3, Some(b), 3), vec![Action::Forward(3)]);
}

/// GW-009/AK1: Ein frisch geladenes Modell bleibt die Mindesthaltezeit geladen.
#[test]
fn gw_009_ak1_mindesthaltezeit() {
    let (a, b) = (id(), id());
    let mut s = Scheduler::new(SchedConfig {
        min_hold_ms: 5_000,
        ..cfg()
    });
    s.observe(up(a, true), None, 1_000);
    assert!(!has(&s.request(1, Some(b), 2_000), is_stop));
    assert!(!has(&s.tick(5_999), is_stop));
    assert!(has(&s.tick(6_000), is_stop));
}

/// GW-009/AK2: Nach der Leerlaufzeit wird der Server beendet; die nächste Anfrage startet
/// ihn wieder.
#[test]
fn gw_009_ak2_leerlauf() {
    let a = id();
    let mut s = Scheduler::new(SchedConfig {
        idle_ms: Some(10_000),
        ..cfg()
    });
    s.observe(Observed::Down, None, 0);
    s.request(1, Some(a), 0);
    s.observe(up(a, true), None, 100);
    s.finished(1, 1_000);
    assert!(!has(&s.tick(10_999), is_stop));
    let acts = s.tick(11_000);
    assert_eq!(acts, vec![Action::Stop(StopReason::Idle)]);
    assert!(s.tick(12_000).is_empty(), "nur einmal");
    s.observe(Observed::Down, None, 12_500);
    assert!(has(&s.request(2, Some(a), 13_000), is_start));
}

/// GW-009/AK3: Ein von Hand gestarteter Server wird im Leerlauf nicht beendet.
#[test]
fn gw_009_ak3_von_hand_gestartet() {
    let a = id();
    let mut s = Scheduler::new(SchedConfig {
        idle_ms: Some(1_000),
        ..cfg()
    });
    s.observe(up(a, false), None, 0);
    s.observe(up(a, true), None, 10);
    s.request(1, Some(a), 20);
    s.finished(1, 30);
    assert!(s.tick(100_000).is_empty());
}

/// GW-011/AK1: Mit Sperre erhält eine Anfrage für ein anderes Modell sofort 503; das
/// laufende Modell bleibt.
#[test]
fn gw_011_ak1_sperre() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    s.set_locked(true, 0);
    assert!(s.view().locked);
    let acts = s.request(1, Some(b), 1);
    assert_eq!(acts, vec![Action::Reject(1, Rejection::Locked)]);
    assert_eq!(s.request(2, Some(a), 2), vec![Action::Forward(2)]);
    // AK3: endet nicht von selbst
    s.tick(1_000_000);
    assert!(s.view().locked);
    s.finished(2, 3);
    s.set_locked(false, 3);
    assert!(has(&s.request(3, Some(b), 4), is_stop));
}

/// GW-011/AK2: Starten und Stoppen von Hand: Der Endpunkt richtet sich nach dem Zustand.
#[test]
fn gw_011_ak2_bedienung_von_hand() {
    let (a, b) = (id(), id());
    let mut s = serving(a, cfg());
    // von Hand beendet: nichts wird neu gestartet
    assert!(s.observe(Observed::Stopping, None, 1).is_empty());
    assert!(s.observe(Observed::Down, None, 2).is_empty());
    // von Hand B gestartet: Anfragen für B gehen direkt dorthin
    s.observe(up(b, false), None, 3);
    s.observe(up(b, true), None, 4);
    assert_eq!(s.request(1, Some(b), 5), vec![Action::Forward(1)]);
    // von Hand beendet, während ein Wechsel abarbeitet: der Wechsel startet das Ziel
    s.request(2, Some(a), 6);
    let acts = s.observe(Observed::Down, None, 7);
    assert!(has(&acts, |x| *x == Action::Start(a)), "{acts:?}");
}

/// GW-007/AK5: Anfragen ohne Modell gehen an den laufenden Server, sonst 503.
#[test]
fn gw_007_ak5_ohne_modell() {
    let a = id();
    let mut s = Scheduler::new(cfg());
    s.observe(Observed::Down, None, 0);
    assert_eq!(
        s.request(1, None, 0),
        vec![Action::Reject(1, Rejection::NoServer)]
    );
    s.observe(up(a, true), None, 1);
    assert_eq!(s.request(2, None, 2), vec![Action::Forward(2)]);
}

/// Simulierter Dienst: Beenden und Starten brauchen Zeit; Prozesse werden gezählt.
struct Sim {
    s: Scheduler,
    now: u64,
    /// Prozess: Preset, bereit ab
    process: Option<(Uuid, u64)>,
    stopping_until: Option<u64>,
    starts: VecDeque<Uuid>,
    inflight: BTreeMap<u64, u64>,
    done: BTreeMap<u64, Uuid>,
    rejected: Vec<u64>,
    asked: BTreeMap<u64, Uuid>,
    max_alive: usize,
}

impl Sim {
    fn new(config: SchedConfig) -> Sim {
        let mut s = Scheduler::new(config);
        s.observe(Observed::Down, None, 0);
        Sim {
            s,
            now: 0,
            process: None,
            stopping_until: None,
            starts: VecDeque::new(),
            inflight: BTreeMap::new(),
            done: BTreeMap::new(),
            rejected: vec![],
            asked: BTreeMap::new(),
            max_alive: 0,
        }
    }

    fn apply(&mut self, acts: Vec<Action>) {
        for a in acts {
            match a {
                Action::Forward(id) => {
                    let (p, _) = self.process.expect("Weitergabe ohne Prozess");
                    assert_eq!(Some(&p), self.asked.get(&id), "falsches Modell");
                    self.inflight.insert(id, self.now + 30);
                }
                Action::Reject(id, _) => self.rejected.push(id),
                Action::Abort(id) | Action::Stalled(id) => {
                    self.inflight.remove(&id);
                    self.rejected.push(id);
                }
                Action::Stop(_) => {
                    if self.process.is_some() && self.stopping_until.is_none() {
                        self.stopping_until = Some(self.now + 20);
                    }
                }
                Action::Start(p) => self.starts.push_back(p),
                Action::SwitchBegan { .. } | Action::SwitchEnded { .. } => {}
            }
        }
    }

    fn step(&mut self) {
        self.now += 5;
        let now = self.now;
        let mut acts = vec![];
        if let Some(p) = self.starts.pop_front() {
            // GW-004/AK2: ein neuer Prozess startet nur, wenn keiner lebt.
            assert!(self.process.is_none(), "zwei Engine-Prozesse");
            self.process = Some((p, now + 40));
            acts.extend(self.s.observe(up(p, false), None, now));
        }
        if let Some((p, ready)) = self.process
            && now == ready
            && self.stopping_until.is_none()
        {
            acts.extend(self.s.observe(up(p, true), None, now));
        }
        if let Some(until) = self.stopping_until {
            if now >= until {
                self.process = None;
                self.stopping_until = None;
                // laufende Anfragen enden mit dem Prozess
                for id in std::mem::take(&mut self.inflight).into_keys() {
                    self.rejected.push(id);
                    acts.extend(self.s.finished(id, now));
                }
                acts.extend(self.s.observe(Observed::Down, None, now));
            } else {
                acts.extend(self.s.observe(Observed::Stopping, None, now));
            }
        }
        let finished: Vec<u64> = self
            .inflight
            .iter()
            .filter(|(_, end)| **end <= now)
            .map(|(id, _)| *id)
            .collect();
        for id in finished {
            self.inflight.remove(&id);
            if let Some(p) = self.asked.get(&id) {
                self.done.insert(id, *p);
            }
            acts.extend(self.s.finished(id, now));
        }
        acts.extend(self.s.tick(now));
        self.max_alive = self.max_alive.max(usize::from(self.process.is_some()));
        self.apply(acts);
    }

    fn request(&mut self, id: u64, p: Uuid) {
        self.asked.insert(id, p);
        let acts = self.s.request(id, Some(p), self.now);
        self.apply(acts);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]
    /// GW-004/AK2, AK6, GW-005/AK4: Viele Wechsel zwischen drei Modellen: nie zwei Prozesse,
    /// jede Anfrage wird bedient, keine wartet unbegrenzt.
    #[test]
    fn gw_004_ak2_ak6_gw_005_ak4_viele_wechsel(
        plan in proptest::collection::vec((0usize..3, 0u64..40), 1..60),
        hold in prop_oneof![Just(0u64), Just(50u64)],
    ) {
        let models = [id(), id(), id()];
        let mut sim = Sim::new(SchedConfig {
            drain_ms: 100,
            load_ms: 1_000,
            min_hold_ms: hold,
            ..cfg()
        });
        for (id, (m, pause)) in plan.iter().enumerate() {
            sim.request(id as u64, models[*m]);
            for _ in 0..*pause / 5 {
                sim.step();
            }
        }
        for _ in 0..(plan.len() * 100) {
            sim.step();
            if sim.done.len() + sim.rejected.len() == plan.len() {
                break;
            }
        }
        prop_assert!(sim.max_alive <= 1);
        prop_assert_eq!(sim.rejected.clone(), Vec::<u64>::new(), "abgebrochen");
        prop_assert_eq!(sim.done.len(), plan.len(), "unbedient: {:?}", sim.s.view());
        prop_assert_eq!(sim.s.view().waiting, 0);
    }
}

/// Namensparameter von llama.cpp: `--alias` nimmt die Namen mit Komma.
fn alias() -> ModelNames {
    ModelNames::Param {
        param: ParamPath::top("--alias"),
        comma_separated: true,
    }
}

/// ENG-031/AK7, GW-003/AK3: Die Namen gehen als ein Text mit Komma an die Engine, die
/// vergebenen zuerst; ein Name mit Komma fehlt darin, weil er dort zwei wäre.
#[test]
fn eng_031_ak7_namen_mit_komma() {
    let mut p = preset("GGUF", "/m/Qwen3-8B-Q4_K_M.gguf");
    p.aliases = vec!["qwen3-8b".into(), "coder".into()];
    let key = ParamPath::top("--alias");
    assert!(alias().takes_list(None));
    let s = with_model_names(&p, &alias(), true);
    // ohne den Pfad: llama.cpp sortiert und meldet den ersten Namen in seinen Antworten
    assert_eq!(s.get(&key), Some(&json!("qwen3-8b,coder")));
    // kein Name wird ersetzt: die Engine kennt alle
    assert!(
        preset_names(&p, &alias(), true)
            .iter()
            .all(|n| n.rewrite_to.is_none())
    );
    // selbst gesetzte Namen zählen einzeln und bleiben erhalten
    p.settings.set(key.clone(), json!("eigener, zweiter"));
    let names: Vec<String> = preset_names(&p, &alias(), true)
        .into_iter()
        .map(|n| n.name)
        .collect();
    assert_eq!(names, ["eigener", "zweiter", "qwen3-8b", "coder"]);
    let s = with_model_names(&p, &alias(), true);
    assert_eq!(s.get(&key), Some(&json!("eigener,zweiter,qwen3-8b,coder")));

    let mut komma = preset("x", "/m/a,b.gguf");
    komma.aliases = vec!["ab".into()];
    let s = with_model_names(&komma, &alias(), true);
    assert_eq!(s.get(&key), Some(&json!("ab")));
}

/// ENG-031/AK7, GW-003/AK6: Der vorgeschlagene Name enthält weder Endung noch Teilnummer.
#[test]
fn eng_031_ak7_vorschlag_ohne_endung_und_teilnummer() {
    let none = BTreeSet::new();
    for (model, wanted) in [
        ("/m/Qwen3-8B-Q4_K_M.gguf", "qwen3-8b-q4-k-m"),
        ("/m/gpt-oss-120b-Q8-00001-of-00002.gguf", "gpt-oss-120b-q8"),
        ("/m/GROSS.GGUF", "gross"),
        ("/m/Qwen4-iq4r.rad", "qwen4-iq4r"),
        // keine Teilnummer: zu kurz
        ("/m/teil-1-of-2.gguf", "teil-1-of-2"),
    ] {
        let p = preset("Preset", model);
        assert_eq!(suggest_name(&p, &[model.to_string()], &none), wanted);
    }
}
