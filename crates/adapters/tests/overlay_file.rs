//! Zuordnungsdatei zur Laufzeit laden (FLAG-012/AK4, AK5).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_adapters::overlay_file::{group_with_file, load_overlay};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: vec![
                ParamDef::new("--port", ValueType::Integer),
                ParamDef::new("--host", ValueType::String),
            ],
        }],
    }
}

fn file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-overlay-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("overlay.toml")
}

/// FLAG-012/AK5: Eine geänderte Datei wirkt beim nächsten Laden, ohne Neubau.
#[test]
fn flag_012_ak5_aenderbar_ohne_neubau() {
    let path = file("ak5");
    std::fs::write(
        &path,
        "format = 1\n[[categories]]\nid = \"a\"\ntitle = \"A\"\n[params.\"--port\"]\ncategory = \"a\"\n",
    )
    .unwrap();
    let first = group_with_file(&schema(), &path);
    assert_eq!(first.groups[0].title, "A");

    std::fs::write(
        &path,
        "format = 1\n[[categories]]\nid = \"b\"\ntitle = \"B\"\n[params.\"--host\"]\ncategory = \"b\"\n",
    )
    .unwrap();
    let second = group_with_file(&schema(), &path);
    assert_eq!(second.groups[0].title, "B");
    assert_eq!(second.groups[0].params[0].name, "--host");
}

/// FLAG-012/AK4: Fehlende oder fehlerhafte Datei – jedes Flag bleibt bedienbar.
#[test]
fn flag_012_ak4_fehlende_oder_kaputte_datei() {
    let path = file("ak4");
    let _ = std::fs::remove_file(&path);
    assert!(load_overlay(&path).unwrap().is_none());
    let grouping = group_with_file(&schema(), &path);
    assert_eq!(grouping.groups[0].params.len(), 2);

    std::fs::write(&path, "kein [toml").unwrap();
    let grouping = group_with_file(&schema(), &path);
    assert_eq!(grouping.groups[0].params.len(), 2);
    assert!(
        grouping.warnings[0].contains("overlay.toml"),
        "{:?}",
        grouping.warnings
    );
}
