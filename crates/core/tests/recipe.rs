//! Rezepte für Bezug und Aktualisierung (ENG-014/AK6, ENG-017/AK4, AK5).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::prereq::Recipe;
use infvr_core::recipe::{Purpose, plan};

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
    assert_eq!(install, ["uv", "git"]);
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
    let p = plan(&r, "cpu", "/daten/engines/abc", false).unwrap();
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
    let u = plan(&r, "gpu", "/d", true).unwrap();
    assert_eq!(u.steps[0].title, "Neu bauen");
    let u = plan(&r, "cpu", "/d", true).unwrap();
    assert_eq!(u.steps[0].title, "Umgebung anlegen");
    assert!(plan(&r, "gibt-es-nicht", "/d", false).is_err());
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
