//! Schleifenwächter (GW-021, Spec v1.9 §4).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use infvr_core::guardrail::{StreamGuard, parse_rule_set};
use infvr_core::stream_watch::{StreamWatch, repetition_at_end};
use serde_json::Value;

fn guard(extra: &str) -> StreamGuard {
    let text = format!(
        "id = \"t\"\n[stream]\ncontent_fields = [\"content\", \"text\"]\nreasoning_fields = [\"reasoning_content\", \"reasoning\"]\nrepeat_count = 6\nrepeat_min_span = 600\nrepeat_max_len = 2000\n{extra}"
    );
    parse_rule_set(&text).unwrap().stream.unwrap()
}

fn chat_event(field: &str, piece: &str) -> String {
    let event = serde_json::json!({
        "id": "chatcmpl-7", "object": "chat.completion.chunk", "created": 17, "model": "qwen",
        "choices": [{"index": 0, "delta": {field: piece}, "finish_reason": null}]
    });
    format!("data: {event}\n\n")
}

/// Zerlegt einen Text in Stücke wie Token (3 bis 7 Zeichen).
fn tokens(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut n = 3;
    while i < chars.len() {
        let end = (i + n).min(chars.len());
        out.push(chars[i..end].iter().collect());
        i = end;
        n = 3 + (n + 2) % 5;
    }
    out
}

/// Ein Strom als Bytes, in Stücke geschnitten, die nicht auf Ereignis- oder Zeichengrenzen
/// fallen.
fn stream(field: &str, text: &str) -> Vec<Vec<u8>> {
    let bytes: Vec<u8> = tokens(text)
        .iter()
        .map(|t| chat_event(field, t))
        .collect::<String>()
        .into_bytes();
    bytes.chunks(37).map(<[u8]>::to_vec).collect()
}

/// Gibt die Stücke hinein; liefert, was der Client erhält, und ob ausgelöst wurde.
fn run(
    watch: &mut StreamWatch,
    chunks: &[Vec<u8>],
) -> (Vec<u8>, Option<infvr_core::stream_watch::Trigger>) {
    let mut client = Vec::new();
    for chunk in chunks {
        if let Some(t) = watch.feed(chunk) {
            client.extend_from_slice(&chunk[..t.cut]);
            client.extend_from_slice(&watch.finish_events());
            return (client, Some(t));
        }
        client.extend_from_slice(chunk);
    }
    (client, None)
}

fn events(client: &[u8]) -> Vec<String> {
    String::from_utf8(client.to_vec())
        .unwrap()
        .split("\n\n")
        .filter(|e| !e.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn gw_021_wiederholung_am_schluss() {
    let t = |s: &str| s.chars().collect::<Vec<char>>();
    let r = repetition_at_end(&t(&"abc".repeat(10)), 6, 0, 100).unwrap();
    assert_eq!((r.unit_len, r.repeats), (3, 10));
    // die kürzeste Einheit zählt
    let r = repetition_at_end(&t(&"aaaa".repeat(5)), 6, 0, 100).unwrap();
    assert_eq!(r.unit_len, 1);
    // gegen die Ausrichtung verschoben
    let r = repetition_at_end(&t(&format!("xy{}ab", "abc".repeat(7))), 6, 0, 100).unwrap();
    assert_eq!(r.unit_len, 3);
    assert!(repetition_at_end(&t(&"abc".repeat(5)), 6, 0, 100).is_none());
    // Mindestumfang
    assert!(repetition_at_end(&t(&"abc".repeat(10)), 6, 31, 100).is_none());
    // längste Einheit
    assert!(repetition_at_end(&t(&"abcdef".repeat(10)), 6, 0, 5).is_none());
    // eine Abweichung am Schluss bricht die Wiederholung
    assert!(repetition_at_end(&t(&format!("{}x", "abc".repeat(10))), 6, 0, 100).is_none());
}

/// GW-021/AK1, AK3, AK6: Eine Schleife beendet den Strom am Ende des auslösenden Ereignisses
/// mit einem letzten Ereignis in der bisherigen Form und `[DONE]`; bis dahin erhält der Client
/// die Bytes unverändert; die Zählwerte enthalten keinen Text.
#[test]
fn gw_021_ak1_ak3_ak6_schleife_beendet_den_strom() {
    let unit = "Ich prüfe das noch einmal. ";
    let text = format!("Zuerst rechne ich nach. {}", unit.repeat(40));
    let chunks = stream("content", &text);
    let original: Vec<u8> = chunks.concat();
    let mut watch = StreamWatch::new(guard(""));
    let (client, trigger) = run(&mut watch, &chunks);
    let trigger = trigger.unwrap();
    assert_eq!(trigger.counts.reason, "wiederholung");
    assert_eq!(trigger.counts.unit_len, unit.chars().count() as u64);
    assert!(trigger.counts.repeats >= 6);
    assert!(trigger.counts.unit_len * trigger.counts.repeats >= 600);
    assert_eq!(trigger.part, "inhalt");
    // ausgelöst bald nach Erreichen des Mindestumfangs (höchstens 64 Zeichen und ein Token)
    let first = 24 + 600;
    assert!(
        (trigger.counts.chars as usize) < first + 64 + unit.len(),
        "{}",
        trigger.counts.chars
    );
    // AK3: bis zum Auslösen unverändert, Schnitt an einer Ereignisgrenze
    let finish = watch.finish_events();
    let forwarded = &client[..client.len() - finish.len()];
    assert!(original.starts_with(forwarded));
    assert!(forwarded.ends_with(b"\n\n"));
    assert!(forwarded.len() < original.len());
    // AK1: Form des Abschlusses
    let list = events(&client);
    assert_eq!(list.last().unwrap(), "data: [DONE]");
    let last: Value =
        serde_json::from_str(list[list.len() - 2].strip_prefix("data: ").unwrap()).unwrap();
    assert_eq!(last["id"], "chatcmpl-7");
    assert_eq!(last["object"], "chat.completion.chunk");
    assert_eq!(last["model"], "qwen");
    assert_eq!(last["created"], 17);
    assert_eq!(last["choices"][0]["finish_reason"], "length");
    assert_eq!(last["choices"][0]["delta"], serde_json::json!({}));
    // AK6: kein Text in den Zählwerten
    let counts = serde_json::to_string(&trigger.counts).unwrap();
    assert!(!counts.contains("prüfe"), "{counts}");
    // danach stumm
    assert!(watch.feed(&original).is_none());
}

/// GW-021/AK4: Gezählt werden Zeichen; eine Schleife aus chinesischen Zeichen wird erst nach
/// 600 Zeichen erkannt, nicht nach 600 Bytes.
#[test]
fn gw_021_ak4_zeichen_statt_bytes() {
    let unit = "我们需要重新考虑这个问题。";
    assert_eq!(unit.chars().count(), 13);
    let mut watch = StreamWatch::new(guard(""));
    // 40 Wiederholungen: 520 Zeichen, 1 560 Bytes
    let (_, trigger) = run(&mut watch, &stream("content", &unit.repeat(40)));
    assert!(trigger.is_none());
    let mut watch = StreamWatch::new(guard(""));
    let (_, trigger) = run(&mut watch, &stream("content", &unit.repeat(80)));
    let trigger = trigger.unwrap();
    assert_eq!(trigger.counts.unit_len, 13);
    assert!(trigger.counts.chars >= 600 && trigger.counts.chars < 600 + 64 + 13);
    // auch im Denkanteil
    let mut watch = StreamWatch::new(guard(""));
    let (_, trigger) = run(&mut watch, &stream("reasoning_content", &unit.repeat(80)));
    assert_eq!(trigger.unwrap().part, "denkanteil");
}

fn lcg_text(chars: usize) -> String {
    const WORDS: &[&str] = &[
        "der",
        "Wert",
        "steigt",
        "weil",
        "die",
        "Messung",
        "zeigt",
        "dass",
        "nach",
        "einer",
        "Stunde",
        "kaum",
        "noch",
        "Wärme",
        "abfließt",
        "und",
        "deshalb",
        "bleibt",
        "Lösung",
        "stabil",
        "obwohl",
        "Druck",
        "fällt",
        "später",
        "wieder",
        "anders",
        "genau",
        "hier",
    ];
    let mut seed: u64 = 42;
    let mut out = String::new();
    while out.chars().count() < chars {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        out.push_str(WORDS[(seed >> 33) as usize % WORDS.len()]);
        out.push(if (seed >> 20) % 11 == 0 { '\n' } else { ' ' });
    }
    out
}

/// GW-021/AK2: Die Höchstmenge des Denkanteils beendet den Strom.
#[test]
fn gw_021_ak2_hoechstmenge_denkanteil() {
    let mut watch = StreamWatch::new(guard("reasoning_max_chars = 1000\n"));
    let (client, trigger) = run(&mut watch, &stream("reasoning_content", &lcg_text(3000)));
    let trigger = trigger.unwrap();
    assert_eq!(trigger.counts.reason, "denkanteil");
    assert!(trigger.counts.chars > 1000 && trigger.counts.chars <= 1007);
    assert!(events(&client).last().unwrap() == "data: [DONE]");
    // ohne Grenze nicht
    let mut watch = StreamWatch::new(guard(""));
    assert!(
        run(&mut watch, &stream("reasoning_content", &lcg_text(3000)))
            .1
            .is_none()
    );
    // Inhalt zählt nicht zum Denkanteil
    let mut watch = StreamWatch::new(guard("reasoning_max_chars = 1000\n"));
    assert!(
        run(&mut watch, &stream("content", &lcg_text(3000)))
            .1
            .is_none()
    );
}

/// Die vier Gegenproben aus Spec v1.9 §4 (auch für die simulierte Engine im Dienst).
pub fn gegenproben() -> Vec<(&'static str, String)> {
    let mut code = String::new();
    for i in 0..150 {
        code.push_str(&format!(
            "fn pruefe_{i}() {{\n    // ----------\n    // ----------\n    // ----------\n    // ----------\n    // ----------\n    // ----------\n    // ----------\n    let wert = berechne({i});\n    assert!(wert > 0);\n}}\n\n"
        ));
    }
    let mut table = String::from("| Nr | Name | Wert |\n|----|------|------|\n");
    for i in 0..300 {
        table.push_str(&format!(
            "| {i} | Eintrag {i} | {} |\n|----|------|------|\n",
            i * 7
        ));
    }
    let mut list = String::new();
    for i in 0..300 {
        list.push_str(&format!(
            "- Punkt {i}: Der Wert liegt bei {} Einheiten.\n",
            i * 3
        ));
    }
    vec![
        ("quelltext", code),
        ("tabelle", table),
        ("aufzählung", list),
        ("langer text", lcg_text(20_000)),
    ]
}

/// GW-021/AK5: Ströme ohne Schleife lösen nicht aus.
#[test]
fn gw_021_ak5_gegenproben() {
    for (name, text) in gegenproben() {
        assert!(text.chars().count() > 5000, "{name}");
        for field in ["content", "reasoning_content"] {
            let mut watch = StreamWatch::new(guard(""));
            let (client, trigger) = run(&mut watch, &stream(field, &text));
            assert!(trigger.is_none(), "{name}/{field}: {trigger:?}");
            assert_eq!(client, stream(field, &text).concat());
        }
    }
}

/// Zerleger: Ereignisse über Stückgrenzen, CRLF, Kommentare, unlesbare Ereignisse, die Form
/// der Vervollständigung und mehrere Antworten.
#[test]
fn gw_021_zerleger() {
    let unit = "Noch einmal von vorn. ";
    // Vervollständigung (`text`), CRLF als Zeilenende, mit Kommentaren und Unlesbarem
    let mut bytes = String::from(": ping\r\n\r\ndata: kein json\r\n\r\n");
    for t in tokens(&unit.repeat(40)) {
        let e = serde_json::json!({"id": "cmpl-1", "object": "text_completion", "model": "m",
            "choices": [{"index": 1, "text": t, "finish_reason": null}]});
        bytes.push_str(&format!("data: {e}\r\n\r\n"));
    }
    let chunks: Vec<Vec<u8>> = bytes.as_bytes().chunks(1).map(<[u8]>::to_vec).collect();
    let mut watch = StreamWatch::new(guard(""));
    let (client, trigger) = run(&mut watch, &chunks);
    let trigger = trigger.unwrap();
    assert_eq!(trigger.index, 1);
    let text = String::from_utf8(client).unwrap();
    let last = text.rsplit("data: ").nth(1).unwrap();
    let last: Value = serde_json::from_str(last.trim()).unwrap();
    assert_eq!(last["object"], "text_completion");
    assert_eq!(last["choices"][0]["index"], 1);
    assert_eq!(last["choices"][0]["text"], "");
    assert_eq!(last["choices"][0]["finish_reason"], "length");
    // ein großes Stück mit allem: Schnitt mitten im Stück an der Ereignisgrenze
    let whole = stream("content", &unit.repeat(60)).concat();
    let mut watch = StreamWatch::new(guard(""));
    let t = watch.feed(&whole).unwrap();
    assert!(t.cut < whole.len());
    assert!(whole[..t.cut].ends_with(b"\n\n"));
}
