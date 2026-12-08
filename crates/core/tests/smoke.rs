//! Smoke-Test: Auswertung der gestreamten Antwort (SMK-001).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::smoke::{ChunkedDecoder, SseParser, StreamEvent, metrics};

/// Stückkodierung über beliebige Grenzen hinweg.
#[test]
fn chunked_ueber_grenzen() {
    let body = b"5\r\nhallo\r\n6\r\n welt\n\r\n0\r\n\r\n";
    for split in 1..body.len() {
        let mut d = ChunkedDecoder::default();
        let mut out = d.feed(&body[..split]).unwrap();
        out.extend(d.feed(&body[split..]).unwrap());
        assert_eq!(out, b"hallo welt\n", "Grenze {split}");
        assert!(d.done());
    }
    assert!(
        ChunkedDecoder::default().feed(b"zz\r\n").is_err(),
        "kaputte Länge"
    );
}

/// SMK-001/AK1, AK3 (Auswertung): Inhalt, Zählung und Ende aus dem SSE-Strom.
#[test]
fn smk_001_ak1_sse_auswertung() {
    let mut p = SseParser::default();
    let mut events = Vec::new();
    for piece in [
        "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\nda",
        "ta: {\"choices\":[{\"delta\":{\"content\":\"Hal\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"completion_tokens\":2}}\n\ndata: [DONE]\n\n",
    ] {
        events.extend(p.feed(piece));
    }
    assert_eq!(
        events.iter().map(|e| e.kind()).collect::<Vec<_>>(),
        vec!["leer", "inhalt", "inhalt", "zählung", "ende"]
    );
    assert!(matches!(&events[1], StreamEvent::Content { text, .. } if text == "Hal"));
    assert!(matches!(
        &events[3],
        StreamEvent::Usage {
            completion_tokens: 2,
            ..
        }
    ));
    assert_eq!(p.raw().len(), 5, "Rohdaten aller data-Zeilen (SMK-001/AK2)");
    assert!(matches!(
        SseParser::default().feed("data: {kaputt\n\n").as_slice(),
        [StreamEvent::Invalid { .. }]
    ));
}

/// SMK-001/AK3: Zeit bis zum ersten Token, Zeit je Ausgabetoken, Tokens pro Sekunde.
#[test]
fn smk_001_ak3_kennzahlen() {
    let m = metrics(Some(40.0), Some(160.0), 5);
    assert_eq!(m.ttft_ms, Some(40.0));
    assert_eq!(m.tpot_ms, Some(30.0));
    assert!((m.tokens_per_s.unwrap() - 33.333).abs() < 0.01);
    let one = metrics(Some(40.0), Some(40.0), 1);
    assert_eq!(
        one.tpot_ms, None,
        "mit einem Token gibt es keine Zeit je Token"
    );
    assert_eq!(metrics(None, None, 0).ttft_ms, None);
}
