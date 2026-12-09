//! Rezepte für Bezug und Aktualisierung (ENG-014/AK6, ENG-017/AK4, AK5).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use infvr_core::prereq::Recipe;
use infvr_core::recipe::{Extract, PlanValues, Purpose, is_newer, plan, read_latest};

fn keine() -> PlanValues {
    PlanValues::default()
}

const RECIPE: &str = r#"
format = 1
engine = "beispiel"
title = "Beispiel"

[[prerequisites]]
id = "python"
title = "Python"
check = ["python3", "--version"]
needed_for = ["register"]

[[prerequisites]]
id = "uv"
title = "uv"
check = ["uv", "--version"]
needed_for = ["install"]

[[prerequisites]]
id = "git"
title = "git"
check = ["git", "--version"]

[[prerequisites]]
id = "make"
title = "make"
check = ["make", "--version"]
needed_for = ["install"]
variants = ["gpu"]

[[variants]]
id = "cpu"
title = "Nur CPU"
description = "Zum Ausprobieren"
source = "Paketquelle von uv"
program = "{dir}/venv/bin/engine"

[variants.env]
UV_PYTHON_INSTALL_DIR = "{dir}/python"

[variants.default_env]
ENGINE_DEVICE = "cpu"

[[variants.steps]]
title = "Umgebung anlegen"
run = ["uv", "venv", "{dir}/venv"]

[[variants.steps]]
title = "Paket installieren"
run = ["uv", "pip", "install", "--python", "{dir}/venv/bin/python", "engine paket"]

[[variants]]
id = "gpu"
title = "GPU"
source = "Quellcode im Verzeichnis"
program = "{dir}/bin/engine"

[[variants.steps]]
title = "Bauen"
run = ["make", "-C", "{dir}"]

[[variants.update_steps]]
title = "Neu bauen"
run = ["make", "-C", "{dir}", "update"]
"#;

/// ENG-014/AK6: Varianten mit Schritten stehen in der Rezeptdatei; Voraussetzungen gelten
/// für das Registrieren, den Bezug oder beides.
#[test]
fn eng_014_ak6_varianten_und_voraussetzungen() {
    let r = Recipe::from_toml(RECIPE).unwrap();
    assert_eq!(r.variants.len(), 2);
    assert_eq!(r.variants[0].steps.len(), 2);
    let install: Vec<&str> = r
        .prerequisites_for(Purpose::Install)
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(install, ["uv", "git", "make"]);
    // ENG-015/AK1, ENG-014/AK2: Voraussetzungen, die nur eine Variante braucht, gelten
    // nur für deren Bezug (Bau aus dem Quellcode braucht Werkzeuge, der Bezug fertiger
    // Pakete nicht).
    let of = |variant: &str| -> Vec<String> {
        r.prerequisites_for_variant(Purpose::Install, variant)
            .map(|p| p.id.clone())
            .collect()
    };
    assert_eq!(of("cpu"), ["uv", "git"]);
    assert_eq!(of("gpu"), ["uv", "git", "make"]);
    let bad = RECIPE.replace("variants = [\"gpu\"]", "variants = [\"gibts-nicht\"]");
    let e = Recipe::from_toml(&bad).unwrap_err().to_string();
    assert!(e.contains("gibts-nicht"), "{e}");
    let register: Vec<&str> = r
        .prerequisites_for(Purpose::Register)
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(register, ["python", "git"]);
    // Rezepte ohne Varianten (nur Voraussetzungen) bleiben gültig.
    let plain = Recipe::from_toml("format = 1\nengine = \"x\"\ntitle = \"X\"\n").unwrap();
    assert!(plain.variants.is_empty());
}

/// ENG-017/AK5: Der Plan zeigt die Schritte so, wie sie ausgeführt werden – mit
/// eingesetztem Verzeichnis, Umgebung und als kopierbare Befehlszeile.
#[test]
fn eng_017_ak5_plan_wie_ausgefuehrt() {
    let r = Recipe::from_toml(RECIPE).unwrap();
    let p = plan(&r, "cpu", "/daten/engines/abc", false, &keine()).unwrap();
    assert_eq!(p.program, "/daten/engines/abc/venv/bin/engine");
    assert_eq!(
        p.source, "Paketquelle von uv",
        "DIST-005/AK5: Quelle im Plan"
    );
    assert_eq!(p.default_env["ENGINE_DEVICE"], "cpu");
    assert_eq!(p.steps.len(), 2);
    let s = &p.steps[1];
    assert_eq!(s.program, "uv");
    assert_eq!(
        s.args,
        [
            "pip",
            "install",
            "--python",
            "/daten/engines/abc/venv/bin/python",
            "engine paket"
        ]
    );
    assert_eq!(s.env["UV_PYTHON_INSTALL_DIR"], "/daten/engines/abc/python");
    assert_eq!(
        s.line,
        "uv pip install --python /daten/engines/abc/venv/bin/python 'engine paket'"
    );
    // Aktualisierung: eigene Schritte, sonst dieselben wie beim Bezug
    let u = plan(&r, "gpu", "/d", true, &keine()).unwrap();
    assert_eq!(u.steps[0].title, "Neu bauen");
    let u = plan(&r, "cpu", "/d", true, &keine()).unwrap();
    assert_eq!(u.steps[0].title, "Umgebung anlegen");
    assert!(plan(&r, "gibt-es-nicht", "/d", false, &keine()).is_err());
}

/// ENG-017/AK4: Ein ungültiges Rezept wird abgelehnt, und die Fehlermeldung nennt die
/// Stelle.
#[test]
fn eng_017_ak4_fehlerstelle_benannt() {
    let cases = [
        (
            RECIPE.replace(
                "program = \"{dir}/bin/engine\"",
                "program = \"/usr/bin/engine\"",
            ),
            "Variante \"gpu\"",
        ),
        (
            RECIPE.replace("[\"make\", \"-C\", \"{dir}\"]", "[]"),
            "Variante \"gpu\", Schritt 1",
        ),
        (
            RECIPE.replace("\"{dir}/venv\"]", "\"{verzeichnis}/venv\"]"),
            "{verzeichnis}",
        ),
        (RECIPE.replace("id = \"gpu\"", "id = \"cpu\""), "doppelt"),
        (RECIPE.replace("id = \"gpu\"", "id = \"G P U\""), "G P U"),
        (
            RECIPE.replace(
                "[[variants.steps]]\ntitle = \"Bauen\"\nrun = [\"make\", \"-C\", \"{dir}\"]\n",
                "",
            ),
            "keine Schritte",
        ),
        (
            RECIPE.replace("title = \"Bauen\"", "titel = \"Bauen\""),
            "line",
        ),
        // DIST-005/AK5: ohne Quelle kein Bezug
        (
            RECIPE.replace("source = \"Quellcode im Verzeichnis\"\n", ""),
            "Quelle fehlt",
        ),
    ];
    for (text, expected) in cases {
        let err = Recipe::from_toml(&text).unwrap_err().to_string();
        assert!(err.contains(expected), "erwartet {expected:?} in: {err}");
    }
}

/// Rezept mit Versionsabfrage, Versionsplatzhalter und einer Eingabe.
const VERSIONED: &str = r#"
format = 1
engine = "beispiel"
title = "Beispiel"

[[variants]]
id = "paket"
title = "Paket"
source = "Paketindex"
program = "{dir}/bin/engine"

[variants.latest]
run = ["curl", "-fsSL", "https://index.example/engine/json"]
extract = { json = "info.version" }
source = "Paketindex (index.example)"
changes = "https://example.org/engine/releases"

[[variants.steps]]
title = "Installieren"
run = ["pip", "install", "engine=={version}", "--target", "{dir}"]

[[variants]]
id = "quelle"
title = "Aus dem Quellcode"
source = "Quellcode-Ablage"
program = "{dir}/bin/engine"

[variants.latest]
run = ["curl", "-fsSL", "https://code.example/api/tags"]
extract = { regex = '"name":\s*"v([0-9]+\.[0-9]+\.[0-9]+)"' }
source = "Versionsmarken (code.example)"

[[variants.inputs]]
id = "gpu"
title = "GPU-Familie"
help = "Architektur, für die gebaut wird"
detect = ["gpu-arch"]
default = "generic"

[[variants.steps]]
title = "Holen"
run = ["git", "clone", "--branch", "v{version}", "https://code.example/engine.git", "{dir}/src"]

[[variants.steps]]
title = "Bauen"
run = ["cmake", "-S", "{dir}/src", "-DGPU_TARGETS={gpu}"]

[[variants]]
id = "fest"
title = "Ohne Versionswahl"
source = "Paketindex"
program = "{dir}/bin/engine"

[[variants.steps]]
title = "Installieren"
run = ["pip", "install", "engine", "--target", "{dir}"]
"#;

fn werte(version: Option<&str>, inputs: &[(&str, &str)]) -> PlanValues {
    PlanValues {
        version: version.map(str::to_string),
        inputs: inputs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect::<BTreeMap<_, _>>(),
    }
}

/// ENG-018/AK1: Das Rezept nennt je Variante, wie die neueste Version zu ermitteln ist,
/// woher die Auskunft stammt und wo die Änderungen stehen. ENG-018/AK4: Fehlen die
/// Angaben, gibt es für die Variante keine Suche.
#[test]
fn eng_018_ak1_ak4_rezept_nennt_die_versionsabfrage() {
    let r = Recipe::from_toml(VERSIONED).unwrap();
    let latest = r.variants[0].latest.as_ref().unwrap();
    assert_eq!(
        latest.run,
        ["curl", "-fsSL", "https://index.example/engine/json"]
    );
    assert_eq!(latest.extract, Extract::Json("info.version".into()));
    assert_eq!(latest.source, "Paketindex (index.example)");
    assert_eq!(latest.changes, "https://example.org/engine/releases");
    assert!(matches!(
        r.variants[1].latest.as_ref().unwrap().extract,
        Extract::Regex(_)
    ));
    assert!(r.variants[2].latest.is_none(), "AK4: keine Angaben");
}

/// ENG-018/AK1: Die Version wird nach der Angabe des Rezepts aus der Ausgabe des Befehls
/// gelesen: über einen Pfad in JSON oder über ein Muster; von mehreren Treffern eines
/// Musters gilt die höchste Version.
#[test]
fn eng_018_ak1_version_aus_der_ausgabe_lesen() {
    let json = Extract::Json("info.version".into());
    assert_eq!(
        read_latest(&json, r#"{"info":{"version":"0.35.0","name":"x"}}"#).unwrap(),
        "0.35.0"
    );
    // Listen über ihre Stelle; ein vorangestelltes „v“ gehört nicht zur Version
    let first = Extract::Json("0.name".into());
    assert_eq!(
        read_latest(&first, r#"[{"name":"v2.7.0"},{"name":"v2.6.0"}]"#).unwrap(),
        "2.7.0"
    );
    let regex = Extract::Regex(r#""name":\s*"v?([0-9]+\.[0-9]+\.[0-9]+)""#.into());
    assert_eq!(
        read_latest(
            &regex,
            r#"{"results":[{"name":"latest"},{"name":"2.6.0"},{"name":"2.10.1"},{"name":"2.7.0"}]}"#
        )
        .unwrap(),
        "2.10.1",
        "höchste, nicht erste oder letzte"
    );
    // Vorabstände schließt das Muster des Rezepts aus (so listet der ROCm-Index von vLLM)
    let wheels = Extract::Regex(r"vllm-([0-9]+\.[0-9]+\.[0-9]+)(?:\+|%2B)".into());
    assert_eq!(
        read_latest(
            &wheels,
            "vllm-0.35.0%2Brocm101-cp314.whl vllm-0.36.0rc3.dev3%2Bg4cc.rocm101-cp314.whl"
        )
        .unwrap(),
        "0.35.0"
    );
    // ohne Gruppe gilt der ganze Treffer
    assert_eq!(
        read_latest(
            &Extract::Regex(r"[0-9]+\.[0-9]+".into()),
            "Version 4.2 und 3.9"
        )
        .unwrap(),
        "4.2"
    );
}

/// ENG-018/AK3: Liefert der Befehl nichts Lesbares, nennt der Fehler den Grund; es
/// entsteht keine Version.
#[test]
fn eng_018_ak3_unlesbare_ausgabe_ist_ein_fehler() {
    let json = Extract::Json("info.version".into());
    for (output, expected) in [
        ("<html>503</html>", "kein gültiges JSON"),
        (r#"{"info":{}}"#, "info.version"),
        (r#"{"info":{"version":"neu"}}"#, "keine Versionsangabe"),
        ("", "leer"),
    ] {
        let err = read_latest(&json, output).unwrap_err();
        assert!(err.contains(expected), "erwartet {expected:?} in: {err}");
    }
    let err = read_latest(&Extract::Regex(r"v([0-9.]+)".into()), "nichts dabei").unwrap_err();
    assert!(err.contains("Muster"), "{err}");
    // was nicht wie eine Version aussieht, wird nie in einen Befehl eingesetzt
    let err = read_latest(&Extract::Regex(r"name=(\S+)".into()), "name=neu;rm").unwrap_err();
    assert!(err.contains("keine Versionsangabe"), "{err}");
}

/// ENG-018/AK2: Ein Update liegt vor, wenn die ermittelte Version höher ist als die
/// installierte; bei gleicher oder niedrigerer nicht.
#[test]
fn eng_018_ak2_nur_eine_hoehere_version_ist_ein_update() {
    assert!(is_newer("0.34.0", "0.35.0"));
    assert!(is_newer("0.9.2", "0.10.0"), "numerisch je Stelle");
    assert!(!is_newer("0.35.0", "0.35.0"));
    assert!(!is_newer("0.35.0", "0.35"), "fehlende Stelle zählt als 0");
    assert!(!is_newer("0.36.0", "0.35.0"));
    // installierte Version mit Zusatz der Variante
    assert!(!is_newer("0.35.0+rocm101", "0.35.0"));
    assert!(is_newer("0.34.0+cpu", "0.35.0"));
    // ohne erkennbare installierte Version lässt sich nichts behaupten
    assert!(!is_newer("", "0.35.0"));
    assert!(!is_newer("unbekannt", "0.35.0"));
}

/// ENG-022/AK2: Eine angegebene Version steht in den Schritten des Plans. ENG-022/AK3:
/// Ob ein Rezept die Versionswahl vorsieht, sagt die Variante. ENG-022/AK1: Ohne Angabe
/// verlangt der Plan die ermittelte neueste Version.
#[test]
fn eng_022_ak1_ak2_ak3_versionsplatzhalter() {
    let r = Recipe::from_toml(VERSIONED).unwrap();
    assert!(r.variants[0].takes_version());
    assert!(r.variants[1].takes_version());
    assert!(!r.variants[2].takes_version(), "AK3: keine Versionswahl");

    let p = plan(&r, "paket", "/d", false, &werte(Some("0.33.0"), &[])).unwrap();
    assert_eq!(
        p.steps[0].args,
        ["install", "engine==0.33.0", "--target", "/d"]
    );
    assert_eq!(p.version.as_deref(), Some("0.33.0"));
    let err = plan(&r, "paket", "/d", false, &keine()).unwrap_err();
    assert!(err.contains("Version"), "{err}");
    // Rezept ohne Platzhalter: Die Version spielt keine Rolle.
    let p = plan(&r, "fest", "/d", false, &keine()).unwrap();
    assert_eq!(p.version, None);
    // Zeichen, die in einem Befehl etwas anderes bedeuten könnten, werden abgelehnt
    for bad in ["1.0 --pre", "1.0'x", "$(x)", "", "1.0\n"] {
        let err = plan(&r, "paket", "/d", false, &werte(Some(bad), &[])).unwrap_err();
        assert!(err.contains("Version"), "{bad:?}: {err}");
    }
}

/// ENG-016/AK1: Ein Rezept kann Eingaben nennen (hier die GPU-Familie) mit einem Befehl,
/// der den Vorschlag ermittelt; der gewählte Wert steht in den Schritten.
#[test]
fn eng_016_ak1_eingaben_des_rezepts() {
    let r = Recipe::from_toml(VERSIONED).unwrap();
    let input = &r.variants[1].inputs[0];
    assert_eq!(input.id, "gpu");
    assert_eq!(input.title, "GPU-Familie");
    assert_eq!(input.detect, ["gpu-arch"]);
    assert_eq!(input.default, "generic");

    let p = plan(
        &r,
        "quelle",
        "/d",
        false,
        &werte(Some("2.7.0"), &[("gpu", "gfx1201;gfx1151")]),
    )
    .unwrap();
    assert_eq!(p.steps[0].args[2], "v2.7.0");
    assert_eq!(p.steps[1].args[2], "-DGPU_TARGETS=gfx1201;gfx1151");
    assert_eq!(p.inputs["gpu"], "gfx1201;gfx1151");
    // ohne Angabe gilt die Vorgabe des Rezepts
    let p = plan(&r, "quelle", "/d", false, &werte(Some("2.7.0"), &[])).unwrap();
    assert_eq!(p.steps[1].args[2], "-DGPU_TARGETS=generic");
    let err = plan(
        &r,
        "quelle",
        "/d",
        false,
        &werte(Some("2.7.0"), &[("gpu", "gfx 1201")]),
    )
    .unwrap_err();
    assert!(err.contains("GPU-Familie"), "{err}");
    let err = plan(
        &r,
        "quelle",
        "/d",
        false,
        &werte(Some("2.7.0"), &[("unbekannt", "x")]),
    )
    .unwrap_err();
    assert!(err.contains("unbekannt"), "{err}");
}

/// ENG-017/AK4: Auch die neuen Angaben werden beim Speichern geprüft; die Meldung nennt
/// die Stelle.
#[test]
fn eng_017_ak4_versionsangaben_werden_geprueft() {
    let cases = [
        // Platzhalter ohne Abfrage: „neueste“ wäre nicht bestimmbar
        (
            VERSIONED.replace(
                "run = [\"pip\", \"install\", \"engine\", \"--target\", \"{dir}\"]",
                "run = [\"pip\", \"install\", \"engine=={version}\"]",
            ),
            "Variante \"fest\"",
        ),
        (
            VERSIONED.replace(
                "extract = { json = \"info.version\" }",
                "extract = { json = \"\" }",
            ),
            "Variante \"paket\", Versionsabfrage",
        ),
        (
            VERSIONED.replace("v([0-9]+\\.[0-9]+\\.[0-9]+)", "v([0-9]+"),
            "Muster",
        ),
        (
            VERSIONED.replace(
                "run = [\"curl\", \"-fsSL\", \"https://code.example/api/tags\"]",
                "run = []",
            ),
            "Variante \"quelle\", Versionsabfrage",
        ),
        (
            VERSIONED.replace("source = \"Versionsmarken (code.example)\"\n", ""),
            "woher",
        ),
        (
            VERSIONED.replace("-DGPU_TARGETS={gpu}", "-DGPU_TARGETS={karte}"),
            "{karte}",
        ),
        (
            VERSIONED.replace("id = \"gpu\"", "id = \"version\""),
            "version",
        ),
        // Die Abfrage läuft vor dem Bezug: Es gibt noch kein Verzeichnis.
        (
            VERSIONED.replace("https://index.example/engine/json", "{dir}/x"),
            "{dir}",
        ),
    ];
    for (text, expected) in cases {
        let err = Recipe::from_toml(&text).unwrap_err().to_string();
        assert!(err.contains(expected), "erwartet {expected:?} in: {err}");
    }
}
