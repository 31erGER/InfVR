//! Kuratierte Gruppierung über die Zuordnungsdatei (FLAG-012).

// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::overlay::{Overlay, UNCATEGORIZED_ID, group};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![
            SectionDef {
                key: String::new(),
                repeatable: false,
                params: vec![
                    ParamDef::new("--port", ValueType::Integer),
                    ParamDef::new("--host", ValueType::String),
                    ParamDef::new("--max-model-len", ValueType::Integer),
                    ParamDef::new("--kv-cache-dtype", ValueType::String),
                    ParamDef::new("--brand-new-flag", ValueType::String),
                ],
            },
            SectionDef {
                key: "models".into(),
                repeatable: true,
                params: vec![
                    ParamDef::new("path", ValueType::String),
                    ParamDef::new("quirk", ValueType::String),
                ],
            },
        ],
    }
}

const OVERLAY: &str = r#"
format = 1

[[categories]]
id = "essential"
title = "Wesentliches"
hint = "Womit der Server läuft."

[[categories]]
id = "memory"
title = "Speicher und KV-Cache"
hint = "Wie viel Text im Blick bleibt."

[params."--host"]
category = "essential"
priority = 20
basic = true

[params."--port"]
category = "essential"
priority = 10
basic = true

[params."--kv-cache-dtype"]
category = "memory"
priority = 20

[params."--max-model-len"]
category = "memory"
priority = 10
basic = true

[params."models.path"]
category = "essential"
priority = 5
basic = true

[params."--flag-only-in-overlay"]
category = "memory"
priority = 1
"#;

fn names(group: &infvr_core::overlay::Group) -> Vec<String> {
    group.params.iter().map(|p| p.key.clone()).collect()
}

/// ENG-012/AK5: Zuordnung gilt auch für Schlüssel einer Konfigurationsdatei (`models.path`).
/// FLAG-012/AK1: Ein genanntes Flag erscheint in seiner Kategorie an der Stelle seiner Priorität.
#[test]
fn flag_012_ak1_kategorie_und_prioritaet() {
    let overlay = Overlay::from_toml(OVERLAY).unwrap();
    let grouping = group(&schema(), Some(&overlay));
    let ids: Vec<&str> = grouping.groups.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(ids, vec!["essential", "memory", UNCATEGORIZED_ID]);
    assert_eq!(grouping.groups[0].title, "Wesentliches");
    // Die Wirkung der Kategorie (hint) wird an die Gruppe durchgereicht.
    assert_eq!(grouping.groups[0].hint, "Womit der Server läuft.");
    assert_eq!(grouping.groups[1].hint, "Wie viel Text im Blick bleibt.");
    assert_eq!(grouping.groups[2].hint, "");
    assert_eq!(
        names(&grouping.groups[0]),
        vec!["models.path", "--port", "--host"]
    );
    assert_eq!(
        names(&grouping.groups[1]),
        vec!["--max-model-len", "--kv-cache-dtype"]
    );
    assert!(
        grouping.groups[0]
            .params
            .iter()
            .all(|p| p.basic && !p.is_new)
    );
    assert!(!grouping.groups[1].params[1].basic);
}

/// FLAG-012: Eine Kategorie ohne hint bleibt gültig (alte Zuordnungsdateien) und
/// liefert einen leeren Hinweis statt eines Fehlers.
#[test]
fn flag_012_hint_ist_optional() {
    let text = "format = 1\n[[categories]]\nid = \"x\"\ntitle = \"X\"\n[params.\"--port\"]\ncategory = \"x\"\n";
    let overlay = Overlay::from_toml(text).unwrap();
    let grouping = group(&schema(), Some(&overlay));
    assert_eq!(grouping.groups[0].hint, "");
    assert!(grouping.warnings.is_empty());
}

/// FLAG-012/AK2: Nicht genannte Flags stehen in „Nicht zugeordnet" und sind als NEU markiert.
#[test]
fn flag_012_ak2_nicht_zugeordnet_ist_neu() {
    let overlay = Overlay::from_toml(OVERLAY).unwrap();
    let grouping = group(&schema(), Some(&overlay));
    let rest = grouping.groups.last().unwrap();
    assert_eq!(rest.id, UNCATEGORIZED_ID);
    assert_eq!(rest.title, "Nicht zugeordnet");
    assert_eq!(names(rest), vec!["--brand-new-flag", "models.quirk"]);
    assert!(rest.params.iter().all(|p| p.is_new));
}

/// FLAG-012/AK3: Die Datei kann kein Flag verbergen, umbenennen oder im Typ ändern – sie hat
/// dafür keine Felder; unbekannte Felder werden abgewiesen statt stillschweigend gedeutet.
#[test]
fn flag_012_ak3_nur_darstellung_und_reihenfolge() {
    let overlay = Overlay::from_toml(OVERLAY).unwrap();
    let grouping = group(&schema(), Some(&overlay));
    let total: usize = grouping.groups.iter().map(|g| g.params.len()).sum();
    assert_eq!(total, schema().param_count(), "kein Flag geht verloren");
    for g in &grouping.groups {
        for p in &g.params {
            let def = schema().find(&p.section, &p.name).cloned().unwrap();
            assert_eq!(def.name, p.name, "Name unverändert");
        }
    }
    for field in ["hidden = true", "rename = \"--x\"", "type = \"bool\""] {
        let text = format!("format = 1\n[params.\"--port\"]\ncategory = \"essential\"\n{field}\n");
        assert!(
            Overlay::from_toml(&text).is_err(),
            "{field} muss abgewiesen werden"
        );
    }
}

/// FLAG-012/AK4: Fehlende, fehlerhafte oder unpassende Datei – jedes Flag bleibt bedienbar.
#[test]
fn flag_012_ak4_robust_gegen_fehlende_oder_fehlerhafte_datei() {
    let schema = schema();
    let without = group(&schema, None);
    assert_eq!(without.groups.len(), 1);
    assert_eq!(without.groups[0].params.len(), schema.param_count());

    assert!(Overlay::from_toml("das ist [kein toml").is_err());

    let overlay = Overlay::from_toml(OVERLAY).unwrap();
    let grouping = group(&schema, Some(&overlay));
    assert!(
        grouping
            .warnings
            .iter()
            .any(|w| w.contains("--flag-only-in-overlay")),
        "unbekanntes Flag der Datei wird gemeldet: {:?}",
        grouping.warnings
    );

    let bad_category =
        "format = 1\n[params.\"--port\"]\ncategory = \"gibt-es-nicht\"\npriority = 1\n";
    let overlay = Overlay::from_toml(bad_category).unwrap();
    let grouping = group(&schema, Some(&overlay));
    let total: usize = grouping.groups.iter().map(|g| g.params.len()).sum();
    assert_eq!(total, schema.param_count());
    assert!(
        grouping
            .warnings
            .iter()
            .any(|w| w.contains("gibt-es-nicht"))
    );
}
