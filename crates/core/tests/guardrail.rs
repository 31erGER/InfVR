//! Leitplanken der Anfrage (GW-018 bis GW-020, Spec v1.9 §3), ohne E/A.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use infvr_core::gateway::{ModelField, read_model, replace_model};
use infvr_core::guardrail::{EffectKind, Outcome, RuleSet, apply, header_value, parse_rule_set};
use serde_json::{Value, json};

const CHAT: &str = "/v1/chat/completions";

fn set(rules: &str) -> RuleSet {
    parse_rule_set(&format!("id = \"test\"\n{rules}")).unwrap()
}

fn run(rules: &str, body: &str) -> (String, Outcome) {
    let out = apply(&set(rules), CHAT, body.as_bytes());
    let text = out
        .body
        .as_ref()
        .map_or(body.to_string(), |b| String::from_utf8(b.clone()).unwrap());
    (text, out)
}

const DEFAULT_TEMP: &str = r#"
[[rules]]
id = "temperatur"
kind = "default"
field = "temperature"
value = 1.0
"#;

fn limit(action: &str) -> String {
    format!(
        "[[rules]]\nid = \"strafe\"\nkind = \"limit\"\nfield = \"repetition_penalty\"\nmax = 1.3\naction = \"{action}\"\n"
    )
}

const MAP: &str = r#"
[[rules]]
id = "denkstufe"
kind = "map"
field = "reasoning_effort"
map = { medium = "high", aus = false }
"#;

/// GW-019/AK1: Fehlt das Feld, wird es ergänzt, als letztes Mitglied vor der schließenden
/// Klammer; ein vom Client gesetzter Wert bleibt, auch `null`.
#[test]
fn gw_019_ak1_vorgabe() {
    let (text, out) = run(DEFAULT_TEMP, "{\"model\":\"m\",\n \"messages\":[]\n}");
    assert_eq!(
        text,
        "{\"model\":\"m\",\n \"messages\":[],\"temperature\":1.0\n}"
    );
    assert_eq!(out.effects.len(), 1);
    assert_eq!(out.effects[0].kind, EffectKind::Added);
    assert_eq!(out.effects[0].new, Some(json!(1.0)));
    assert_eq!(run(DEFAULT_TEMP, "{}").0, "{\"temperature\":1.0}");
    for kept in ["{\"temperature\":0.2}", "{\"temperature\":null}"] {
        let (text, out) = run(DEFAULT_TEMP, kept);
        assert_eq!(text, kept);
        assert!(out.body.is_none() && out.effects.is_empty());
    }
}

/// GW-019/AK2: begrenzen, warnen, abweisen.
#[test]
fn gw_019_ak2_grenzen() {
    let body = "{\"repetition_penalty\": 1.5, \"x\": 1}";
    let (text, out) = run(&limit("clamp"), body);
    assert_eq!(text, "{\"repetition_penalty\": 1.3, \"x\": 1}");
    assert_eq!(out.effects[0].kind, EffectKind::Clamped);
    assert_eq!(out.effects[0].old, Some(json!(1.5)));
    assert_eq!(out.effects[0].new, Some(json!(1.3)));

    let (text, out) = run(&limit("warn"), body);
    assert_eq!(text, body);
    assert!(out.body.is_none());
    assert_eq!(out.effects[0].kind, EffectKind::Warned);
    assert_eq!(header_value(&out.effects).as_deref(), Some("strafe"));

    let (_, out) = run(&limit("reject"), body);
    let r = out.reject.unwrap();
    assert_eq!(r.field, "repetition_penalty");
    for part in ["repetition_penalty", "1.5", "1.3"] {
        assert!(r.message.contains(part), "{part}: {}", r.message);
    }
    // innerhalb der Grenzen: nichts; Untergrenze; ganze Zahlen bleiben ganz
    assert!(
        run(&limit("clamp"), "{\"repetition_penalty\":1.3}")
            .1
            .effects
            .is_empty()
    );
    let rules = "[[rules]]\nid = \"k\"\nkind = \"limit\"\nfield = \"top_k\"\nmin = 1\nmax = 40\naction = \"clamp\"\n";
    assert_eq!(run(rules, "{\"top_k\":100}").0, "{\"top_k\":40}");
    assert_eq!(run(rules, "{\"top_k\":-1}").0, "{\"top_k\":1}");
}

/// GW-019/AK3: Felder in verschachtelten Objekten, auch wenn das Objekt noch fehlt.
#[test]
fn gw_019_ak3_verschachtelt() {
    let rules = r#"
[[rules]]
id = "denken"
kind = "default"
field = "chat_template_kwargs.enable_thinking"
value = true
"#;
    assert_eq!(
        run(rules, "{\"chat_template_kwargs\": {\"a\": 1}}").0,
        "{\"chat_template_kwargs\": {\"a\": 1,\"enable_thinking\":true}}"
    );
    assert_eq!(
        run(rules, "{\"model\":\"m\"}").0,
        "{\"model\":\"m\",\"chat_template_kwargs\":{\"enable_thinking\":true}}"
    );
    let clamp = "[[rules]]\nid = \"t\"\nkind = \"limit\"\nfield = \"extra.sampling.temperature\"\nmax = 1\naction = \"clamp\"\n";
    assert_eq!(
        run(
            clamp,
            "{\"extra\":{\"sampling\":{\"temperature\":2.5,\"top_p\":1}}}"
        )
        .0,
        "{\"extra\":{\"sampling\":{\"temperature\":1,\"top_p\":1}}}"
    );
}

/// GW-019/AK4: Hat ein Feld nicht den erwarteten Typ, bleibt es unverändert und ein Ereignis
/// nennt das.
#[test]
fn gw_019_ak4_falscher_typ() {
    let (text, out) = run(&limit("clamp"), "{\"repetition_penalty\":\"hoch\"}");
    assert_eq!(text, "{\"repetition_penalty\":\"hoch\"}");
    assert_eq!(out.effects[0].kind, EffectKind::Skipped);
    assert!(out.effects[0].note.as_ref().unwrap().contains("Zahl"));
    assert_eq!(header_value(&out.effects), None);
    let (_, out) = run(MAP, "{\"reasoning_effort\": 3}");
    assert_eq!(out.effects[0].kind, EffectKind::Skipped);
    // ein Zwischenglied, das kein Objekt ist
    let rules = "[[rules]]\nid = \"d\"\nkind = \"default\"\nfield = \"a.b\"\nvalue = 1\n";
    let (text, out) = run(rules, "{\"a\": [1]}");
    assert_eq!(text, "{\"a\": [1]}");
    assert_eq!(out.effects[0].kind, EffectKind::Skipped);
}

/// GW-019/AK5: Regeln wirken in der Reihenfolge der Datei.
#[test]
fn gw_019_ak5_reihenfolge() {
    let clamp_t = "[[rules]]\nid = \"grenze\"\nkind = \"limit\"\nfield = \"temperature\"\nmax = 0.5\naction = \"clamp\"\n";
    // erst ergänzen, dann begrenzen: die ergänzte 1.0 wird begrenzt
    let (text, out) = run(&format!("{DEFAULT_TEMP}{clamp_t}"), "{}");
    assert_eq!(text, "{\"temperature\":0.5}");
    assert_eq!(
        header_value(&out.effects).as_deref(),
        Some("temperatur,grenze")
    );
    // umgekehrt: nichts zu begrenzen, dann ergänzt
    let (text, _) = run(&format!("{clamp_t}{DEFAULT_TEMP}"), "{}");
    assert_eq!(text, "{\"temperature\":1.0}");
}

/// GW-020/AK1, AK2, AK3: Abbilden, Streichen, Ereignis je Abbildung.
#[test]
fn gw_020_ak1_ak2_ak3_abbildung() {
    let (text, out) = run(MAP, "{\"reasoning_effort\": \"medium\", \"n\": 1}");
    assert_eq!(text, "{\"reasoning_effort\": \"high\", \"n\": 1}");
    assert_eq!(out.effects[0].kind, EffectKind::Mapped);
    assert_eq!(out.effects[0].old, Some(json!("medium")));
    assert_eq!(out.effects[0].new, Some(json!("high")));
    for other in ["{\"reasoning_effort\":\"low\"}", "{\"x\":1}"] {
        let (text, out) = run(MAP, other);
        assert_eq!(text, other);
        assert!(out.effects.is_empty());
    }
    // streichen: in der Mitte, am Anfang, als einziges Feld, doppelt
    assert_eq!(
        run(MAP, "{\"a\":1, \"reasoning_effort\":\"aus\", \"b\":2}").0,
        "{\"a\":1, \"b\":2}"
    );
    assert_eq!(
        run(MAP, "{\n  \"reasoning_effort\": \"aus\",\n  \"b\": 2\n}").0,
        "{\n  \"b\": 2\n}"
    );
    assert_eq!(run(MAP, "{\"reasoning_effort\":\"aus\"}").0, "{}");
    let (text, out) = run(
        MAP,
        "{\"reasoning_effort\":\"low\",\"a\":1,\"reasoning_effort\":\"aus\"}",
    );
    assert_eq!(text, "{\"a\":1}");
    assert_eq!(out.effects[0].kind, EffectKind::Removed);
}

/// GW-018/AK3: Außerhalb der genannten Felder ist der Körper Byte für Byte gleich, auch mit
/// Leerraum, Escapes, Unicode und großen Teilen.
#[test]
fn gw_018_ak3_nur_genannte_felder() {
    let big = "A".repeat(200_000);
    let body = format!(
        "{{ \"messages\" : [ {{\"role\":\"user\", \"content\":\"Gr\\u00fc\\u00dfe \\\"x\\\" \u{4e2d}\u{6587} {big}\"}} ] ,\r\n\t\"repetition_penalty\":1.5e0 ,\"temperature\" : 0.7 }}"
    );
    let rules = format!("{DEFAULT_TEMP}{}{MAP}", limit("clamp"));
    let (text, out) = run(&rules, &body);
    let expected = body.replace("1.5e0", "1.3");
    assert_eq!(text, expected);
    assert_eq!(out.effects.len(), 1, "{:?}", out.effects);
}

/// GW-018/AK4: andere Pfade und Körper, die keine JSON-Objekte sind, bleiben unberührt.
#[test]
fn gw_018_ak4_nur_pfade_und_objekte() {
    let rules = set(DEFAULT_TEMP);
    assert_eq!(rules.paths, ["/v1/chat/completions", "/v1/completions"]);
    for (path, body) in [
        ("/v1/embeddings", "{}"),
        ("/v1/chat/completions/x", "{}"),
        (CHAT, "[1,2]"),
        (CHAT, "kein json"),
        (CHAT, "{\"a\":1"),
        (CHAT, ""),
    ] {
        let out = apply(&rules, path, body.as_bytes());
        assert!(
            out.body.is_none() && out.effects.is_empty(),
            "{path} {body}"
        );
    }
    let own = set(&format!("paths = [\"/v1/embeddings\"]\n{DEFAULT_TEMP}"));
    assert!(apply(&own, "/v1/embeddings", b"{}").body.is_some());
    assert!(apply(&own, CHAT, b"{}").body.is_none());
}

/// GW-018/AK5: Ereignisse nennen Regel, Feld, alten und neuen Wert; Texte sind gekürzt, Listen
/// und Objekte erscheinen nur als Hinweis.
#[test]
fn gw_018_ak5_ereignisse_ohne_inhalte() {
    let long = "x".repeat(300);
    let rules = "[[rules]]\nid = \"m\"\nkind = \"map\"\nfield = \"stop\"\nmap = { a = \"b\" }\n";
    let (_, out) = run(rules, &format!("{{\"stop\": \"{long}\"}}"));
    assert!(out.effects.is_empty());
    let rules = "[[rules]]\nid = \"m\"\nkind = \"limit\"\nfield = \"messages\"\nmax = 1\naction = \"warn\"\n";
    let (_, out) = run(rules, "{\"messages\": [{\"content\": \"geheim\"}]}");
    let shown = serde_json::to_string(&out.effects).unwrap();
    assert!(!shown.contains("geheim"), "{shown}");
    assert_eq!(out.effects[0].old, Some(json!("(Liste mit 1 Einträgen)")));
    let rules = format!(
        "[[rules]]\nid = \"m\"\nkind = \"map\"\nfield = \"stop\"\nmap = {{ \"{long}\" = \"kurz\" }}\n"
    );
    let (_, out) = run(&rules, &format!("{{\"stop\": \"{long}\"}}"));
    let old = out.effects[0].old.as_ref().unwrap().as_str().unwrap();
    assert_eq!(old.chars().count(), 65, "{old}");
    // Art in der Form der Spec
    assert_eq!(
        serde_json::to_value(EffectKind::Removed).unwrap(),
        Value::String("gestrichen".into())
    );
}

/// GW-018/AK6: Fehlerhafte Regelsätze nennen Regel und Grund.
#[test]
fn gw_018_ak6_fehlerhafte_regelsaetze() {
    let cases = [
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"mapp\"\nfield = \"f\"\n",
            Some("a"),
            "unbekannte Regelart",
        ),
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"limit\"\nfield = \"f\"\naction = \"clamp\"\n",
            Some("a"),
            "min oder max",
        ),
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"limit\"\nfield = \"f\"\nmax = \"1\"\naction = \"clamp\"\n",
            Some("a"),
            "Zahl",
        ),
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"limit\"\nfield = \"f\"\nmax = 1\naction = \"kappen\"\n",
            Some("a"),
            "kappen",
        ),
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"default\"\nfield = \"f\"\n",
            Some("a"),
            "value fehlt",
        ),
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"default\"\nfield = \"f..g\"\nvalue = 1\n",
            Some("a"),
            "Pfad",
        ),
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"map\"\nfield = \"f\"\nmap = { a = true }\n",
            Some("a"),
            "map.a",
        ),
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"default\"\nfield = \"f\"\nvalue = 1\nwert = 2\n",
            Some("a"),
            "wert",
        ),
        (
            "id = \"x\"\n[[rules]]\nkind = \"default\"\nfield = \"f\"\nvalue = 1\n",
            None,
            "id fehlt",
        ),
        (
            "id = \"x\"\n[[rules]]\nid = \"a\"\nkind = \"default\"\nfield = \"f\"\nvalue = 1\n[[rules]]\nid = \"a\"\nkind = \"default\"\nfield = \"g\"\nvalue = 1\n",
            Some("a"),
            "mehrfach",
        ),
        (
            "id = \"x\"\n[stream]\nrepeat_count = 1\n",
            None,
            "stream.repeat_count",
        ),
        ("id = \"x\"\n[stall]\nafter_s = 1\n", None, "stall.after_s"),
        ("id = \"x\"\nregeln = []\n", None, "regeln"),
        ("titel = \"x\"\n", None, "titel"),
        ("id = \"x\"\n[[rules]\n", None, "TOML"),
    ];
    for (text, rule, part) in cases {
        let e = parse_rule_set(text).unwrap_err();
        assert_eq!(e.rule.as_deref(), rule, "{text}: {e}");
        assert!(e.to_string().contains(part), "{part}: {e}");
    }
}

/// GW-021, GW-022: Abschnitte `[stream]` und `[stall]` mit Vorgaben.
#[test]
fn gw_021_gw_022_abschnitte() {
    let s = parse_rule_set(
        "id = \"x\"\n[stream]\nreasoning_max_chars = 5000\n[stall]\nrestart = true\n",
    )
    .unwrap();
    let stream = s.stream.unwrap();
    assert_eq!(stream.repeat_count, 6);
    assert_eq!(stream.repeat_min_span, 600);
    assert_eq!(stream.repeat_max_len, 2000);
    assert_eq!(stream.reasoning_max_chars, 5000);
    assert_eq!(stream.content_fields, ["content", "text"]);
    assert_eq!(stream.reasoning_fields, ["reasoning_content", "reasoning"]);
    assert_eq!(s.stall.restart, Some(true));
    assert_eq!(s.stall.after_s, None);
    assert!(parse_rule_set("id = \"x\"\n").unwrap().stream.is_none());
}

/// GW-007/AK4, Spec v1.9 §3.3: Bei doppeltem Schlüssel gilt der letzte, wie für übliche
/// JSON-Leser der Engines.
#[test]
fn gw_007_ak4_doppelter_schluessel_der_letzte() {
    let body = b"{\"model\":\"a\",\"x\":1,\"model\":\"b\"}";
    assert_eq!(read_model(body), ModelField::Name("b".into()));
    assert_eq!(
        replace_model(body, "c").unwrap(),
        b"{\"model\":\"a\",\"x\":1,\"model\":\"c\"}"
    );
}
