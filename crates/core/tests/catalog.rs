//! Modellkatalog: Katalogdatei, Ortsschlüssel, Erkennung, Angaben, Zusammenführen
//! (MDL-003, MDL-004, MDL-006, MDL-007, MDL-008, MDL-016).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::catalog::{
    CatalogEntry, CatalogFile, DirListing, EntryOrigin, FormatMatcher, Found, HF_FOLDER,
    ModelFormat, ModelLocation, SourceKind, detect_formats, entry_id, facts_from_config,
    location_key, merge, usable_with,
};
use serde_json::{Value, json};
use uuid::Uuid;

fn config(name: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/models/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn listing(files: &[(&str, u64)], config_ok: bool) -> DirListing {
    DirListing {
        files: files.iter().map(|(n, s)| (n.to_string(), *s)).collect(),
        config_is_object: config_ok,
    }
}

fn mock_format() -> ModelFormat {
    ModelFormat {
        id: "mock-datei".into(),
        title: "Mock-Modelldatei".into(),
        matcher: FormatMatcher::Extension(".mockmodel".into()),
    }
}

/// MDL-006/AK1: Ordner mit `config.json` und Gewichtsdatei ist ohne Adapter ein
/// Hugging-Face-Ordner. AK5: Teile eines Modells reichen nicht.
#[test]
fn mdl_006_ak1_ak5_hugging_face_ordner() {
    let full = listing(&[("config.json", 700), ("model.safetensors", 10)], true);
    assert_eq!(detect_formats(&full, &[]), [HF_FOLDER]);
    let sharded = listing(
        &[
            ("config.json", 700),
            ("pytorch_model-00001-of-00002.bin", 5),
        ],
        true,
    );
    assert_eq!(detect_formats(&sharded, &[]), [HF_FOLDER]);
    let no_weights = listing(&[("config.json", 700), ("tokenizer.json", 9)], true);
    assert!(detect_formats(&no_weights, &[]).is_empty());
    let no_config = listing(&[("model.safetensors", 10)], false);
    assert!(detect_formats(&no_config, &[]).is_empty());
    let broken_config = listing(&[("config.json", 7), ("model.safetensors", 10)], false);
    assert!(detect_formats(&broken_config, &[]).is_empty());
}

/// MDL-006/AK2, AK4: Formate der Adapter über Dateiendung oder Kennzeichendatei; die
/// Kernlogik kennt sie nicht selbst. Mehrere zutreffende Formate werden geführt.
#[test]
fn mdl_006_ak2_ak4_formate_der_adapter() {
    let file = listing(&[("qwen.mockmodel", 4)], false);
    assert!(
        detect_formats(&file, &[]).is_empty(),
        "ohne Adapter unbekannt"
    );
    assert_eq!(detect_formats(&file, &[mock_format()]), ["mock-datei"]);
    let marker = ModelFormat {
        id: "mit-kennzeichen".into(),
        title: "Kennzeichen".into(),
        matcher: FormatMatcher::MarkerFile("model.marker".into()),
    };
    let both = listing(
        &[
            ("config.json", 7),
            ("model.safetensors", 10),
            ("model.marker", 0),
        ],
        true,
    );
    assert_eq!(
        detect_formats(&both, &[mock_format(), marker]),
        [HF_FOLDER, "mit-kennzeichen"]
    );
}

/// MDL-007/AK1, AK2: Angaben aus `config.json` echter Modelle; nicht Ablesbares bleibt
/// unbekannt.
#[test]
fn mdl_007_ak1_ak2_angaben_aus_der_konfiguration() {
    let f = facts_from_config(&config("qwen3-8b"));
    assert_eq!(f.architecture.as_deref(), Some("Qwen3ForCausalLM"));
    assert_eq!(f.max_context, Some(40960));
    assert_eq!(f.dtype.as_deref(), Some("bfloat16"));
    assert_eq!(f.quantization, None);
    let awq = facts_from_config(&config("qwen3-8b-awq"));
    assert_eq!(awq.quantization.as_deref(), Some("awq, 4 Bit"));
    assert_eq!(awq.dtype.as_deref(), Some("float16"));
    let mla = facts_from_config(&config("deepseek-v2-lite"));
    assert_eq!(mla.max_context, Some(163840));
    let empty = facts_from_config(&json!({}));
    assert_eq!(empty.architecture, None);
    assert_eq!(empty.max_context, None);
    assert_eq!(empty.dtype, None);
}

/// MDL-003/AK4, MDL-004/AK3: Derselbe Ort ergibt denselben Schlüssel und dieselbe
/// Kennung; ein Pfad im Hugging-Face-Cache gehört zum Cache-Eintrag.
#[test]
fn mdl_003_ak4_ortsschluessel_und_kennung() {
    let a = location_key(&ModelLocation::Path {
        path: "/modelle/qwen".into(),
    });
    let b = location_key(&ModelLocation::Path {
        path: "/modelle/qwen".into(),
    });
    let hub = location_key(&ModelLocation::HubId {
        id: "Qwen/Qwen3-8B".into(),
    });
    assert_eq!(a, b);
    assert_ne!(a, hub);
    assert_eq!(
        entry_id(&a),
        entry_id(&b),
        "stabil, ohne gespeichert zu sein"
    );
    assert_ne!(entry_id(&a), entry_id(&hub));
    assert_eq!(entry_id(&a).get_version_num(), 5);
}

fn entry(path: &str, origin: EntryOrigin) -> CatalogEntry {
    let location = ModelLocation::Path { path: path.into() };
    CatalogEntry {
        id: entry_id(&location_key(&location)),
        location,
        origin,
        display_name: None,
        tags: Vec::new(),
        note: None,
        added_at: "2026-12-07T10:00:00Z".into(),
    }
}

/// MDL-016/AK1, AK2: menschenlesbare Datei, unverändertes Speichern ändert sie nicht.
/// MDL-016/AK4: eine beschädigte Datei nennt die Stelle.
#[test]
fn mdl_016_ak1_ak2_ak4_katalogdatei() {
    let mut file = CatalogFile::default();
    let source = Uuid::from_u128(7);
    file.add_folder_source(source, "/modelle", 4);
    let mut e = entry("/einzeln/qwen", EntryOrigin::Manual);
    e.display_name = Some("Qwen 8B".into());
    e.tags = vec!["chat".into()];
    file.entries.push(e);
    file.hidden.push("path:/modelle/alt".into());
    let text = file.to_toml().unwrap();
    assert!(text.contains("path = \"/einzeln/qwen\""), "{text}");
    assert!(text.contains("display_name = \"Qwen 8B\""), "{text}");
    assert!(text.contains("max_depth = 4"), "{text}");
    let again = CatalogFile::from_toml(&text).unwrap();
    assert_eq!(again, file);
    assert_eq!(again.to_toml().unwrap(), text, "stabile Reihenfolge");
    // Der Hugging-Face-Cache ist eingebaut und immer vorhanden.
    assert!(
        again
            .sources
            .iter()
            .any(|s| s.kind == SourceKind::HfCache && s.enabled)
    );

    let err = CatalogFile::from_toml("format = 1\n[[entries]]\nid = \"kaputt\"\n").unwrap_err();
    assert!(err.contains("line"), "Stelle genannt: {err}");
    let err = CatalogFile::from_toml("format = 9\n").unwrap_err();
    assert!(err.contains("Format 9"), "{err}");
}

/// MDL-004/AK1, AK3, AK4: Funde aus Quellen erscheinen mit ihrer Quelle, einmal je Ort;
/// ausgeblendete Funde fehlen. MDL-003/AK4: ein einzeln aufgenommener Ort ist nur einmal
/// da, auch wenn eine Quelle ihn findet. MDL-009/AK3: eigene Angaben bleiben.
#[test]
fn mdl_004_ak1_ak3_ak4_zusammenfuehren() {
    let s1 = Uuid::from_u128(1);
    let s2 = Uuid::from_u128(2);
    let mut file = CatalogFile::default();
    file.add_folder_source(s1, "/a", 4);
    file.add_folder_source(s2, "/b", 4);
    let mut own = entry("/a/qwen", EntryOrigin::Manual);
    own.display_name = Some("Mein Qwen".into());
    file.entries.push(own.clone());
    file.hidden.push("path:/a/versteckt".into());
    let found = |path: &str, source: Uuid| Found {
        location: ModelLocation::Path { path: path.into() },
        key: format!("path:{path}"),
        source,
    };
    let merged = merge(
        &file,
        &[
            found("/a/qwen", s1),
            found("/a/llama", s1),
            found("/a/llama", s2),
            found("/a/versteckt", s1),
        ],
    );
    let names: Vec<&str> = merged
        .iter()
        .map(|e| match &e.location {
            ModelLocation::Path { path } => path.as_str(),
            ModelLocation::HubId { id } => id.as_str(),
        })
        .collect();
    assert_eq!(
        names,
        ["/a/llama", "/a/qwen"],
        "einmal je Ort, ohne Ausgeblendete"
    );
    let qwen = merged.iter().find(|e| e.id == own.id).unwrap();
    assert_eq!(qwen.display_name.as_deref(), Some("Mein Qwen"));
    assert_eq!(qwen.origin, EntryOrigin::Manual);
    let llama = &merged[0];
    assert_eq!(llama.origin, EntryOrigin::Source { id: s1 }, "erste Quelle");
}

/// MDL-008/AK1, AK4: verwendbar, wenn der Adapter eines der Formate meldet; unbekanntes
/// Format ist für keine Engine verwendbar.
#[test]
fn mdl_008_ak1_ak4_verwendbarkeit() {
    let hf = vec![HF_FOLDER.to_string()];
    assert!(usable_with(&hf, &[HF_FOLDER.to_string()]));
    assert!(!usable_with(&hf, &["mock-datei".to_string()]));
    assert!(!usable_with(&[], &[HF_FOLDER.to_string()]));
}

/// ENG-031/AK5: Aus einer Teildatei folgen die Namen aller Teile; was nicht die übliche Form
/// hat, steht allein.
#[test]
fn eng_031_ak5_namen_aller_teile() {
    let known = infvr_core::catalog::KnownFile {
        id: "gguf".into(),
        title: "GGUF".into(),
        extension: ".gguf".into(),
        companions: vec!["mmproj".into()],
        shards: true,
        source: "Test".into(),
    };
    assert_eq!(
        known.part_names("groß-Q8-00001-of-00003.gguf"),
        [
            "groß-Q8-00001-of-00003.gguf",
            "groß-Q8-00002-of-00003.gguf",
            "groß-Q8-00003-of-00003.gguf"
        ]
    );
    for alone in [
        "klein.gguf",
        "x-1-of-2.gguf",
        "x-00001-of-00002.rad",
        "ß",
        "x-00001-of-99999.gguf",
    ] {
        assert!(known.part_names(alone).is_empty(), "{alone}");
    }
    assert!(known.is_companion("x-00002-of-00003.gguf"));
    assert!(!known.is_companion("x-00001-of-00003.gguf"));
    assert!(known.is_companion("mmproj-x.gguf"));
}
