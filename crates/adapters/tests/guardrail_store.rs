//! Ablage der Regelsätze für Leitplanken (GW-018/AK2, AK6, Spec v1.9 §3.1).

#![allow(clippy::unwrap_used, clippy::panic)]

use infvr_adapters::guardrail_store::{BUNDLED, GuardrailStore, Origin};
use infvr_core::guardrail::RuleKind;

fn store(name: &str) -> (GuardrailStore, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("infvr-leitplanken-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    (GuardrailStore::new(dir.clone()), dir)
}

/// GW-018/AK2: Die mitgelieferten Regelsätze sind gültige Textdateien, als ungeprüft
/// gekennzeichnet und nennen ihre Quelle.
#[test]
fn gw_018_ak2_mitgelieferte_regelsaetze() {
    let (store, _) = store("vorlagen");
    assert!(!BUNDLED.is_empty());
    for (id, _) in BUNDLED {
        let doc = store.get(id).unwrap();
        assert_eq!(doc.origin, Origin::Bundled);
        let set = doc.parsed.unwrap();
        assert!(!set.checked, "{id}: Werte des Briefs sind ungeprüft");
        assert!(!set.source.is_empty());
    }
    let qwen = store.load("qwen4-denken").unwrap();
    let kinds: Vec<(&str, bool)> = qwen
        .rules
        .iter()
        .map(|r| (r.id.as_str(), matches!(r.kind, RuleKind::Map(_))))
        .collect();
    assert_eq!(
        kinds,
        [
            ("temperatur", false),
            ("wiederholungsstrafe", false),
            ("denkstufe", true)
        ]
    );
}

/// GW-018/AK2, AK6: Eigene Fassungen gehen vor, werden nur gültig gespeichert, und ein
/// fehlerhafter Regelsatz nennt Datei, Regel und Grund.
#[test]
fn gw_018_ak2_ak6_eigene_fassung() {
    let (store, dir) = store("eigen");
    let own = "id = \"qwen4-denken\"\n[[rules]]\nid = \"t\"\nkind = \"default\"\nfield = \"temperature\"\nvalue = 0.6\n";
    let doc = store.save("qwen4-denken", own).unwrap();
    assert_eq!(doc.origin, Origin::OwnOverride);
    assert_eq!(store.load("qwen4-denken").unwrap().rules.len(), 1);
    // ungültig: nicht gespeichert, die eigene Fassung bleibt
    let e = store
        .save(
            "qwen4-denken",
            "id = \"qwen4-denken\"\n[[rules]]\nid = \"x\"\nkind = \"mapp\"\nfield = \"f\"\n",
        )
        .unwrap_err();
    assert!(e.contains("„x“") && e.contains("mapp"), "{e}");
    assert_eq!(store.load("qwen4-denken").unwrap().rules.len(), 1);
    // Kennung und Dateiname
    let e = store.save("anders", own).unwrap_err();
    assert!(e.contains("Dateinamen"), "{e}");
    // von außen kaputt geschrieben: die Meldung nennt die Datei
    std::fs::write(
        dir.join("kaputt.toml"),
        "id = \"kaputt\"\n[[rules]]\nid = \"r\"\nkind = \"limit\"\nfield = \"f\"\nmax = 1\n",
    )
    .unwrap();
    assert!(store.ids().contains(&"kaputt".to_string()));
    let e = store.load("kaputt").unwrap_err();
    assert!(
        e.contains("kaputt.toml") && e.contains("„r“") && e.contains("action"),
        "{e}"
    );
    let e = store.load("fehlt").unwrap_err();
    assert!(e.contains("gibt es nicht"), "{e}");
    // zurücksetzen: wieder die Vorlage; eigene ohne Vorlage verschwinden
    let doc = store.reset("qwen4-denken").unwrap().unwrap();
    assert_eq!(doc.origin, Origin::Bundled);
    assert!(store.reset("kaputt").unwrap().is_none());
    assert!(store.get("../etc/passwd").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
