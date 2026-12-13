//! Links in einen neuen Tab öffnet die Desktop-App im Standardbrowser des Systems, aber nur
//! Adressen über HTTP(S) (DIST-020/AK4). Ohne Fenster: geprüft wird, was die Hülle an das
//! Programm des Systems weitergibt.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use infvr_app::links::{MAX_LEN, external_url};

#[test]
fn dist_020_ak4_nur_adressen_ueber_http() {
    for ok in [
        "https://huggingface.co/org/qwen",
        "http://example.org",
        "HTTPS://github.com/Eliovp-BV/paiton-vllm-plugin?tab=readme#start",
        "https://user@host.example:8443/pfad",
    ] {
        assert_eq!(external_url(ok), Ok(ok), "{ok}");
    }
    for nein in [
        "",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "ftp://example.org/datei",
        "huggingface.co/org/qwen",
        "-https://example.org",
        "--help",
        "https://",
        "https:///pfad",
        "https://:8080/",
        "https://example.org/mit leerzeichen",
        "https://example.org/\nzweite-zeile",
        "https://example.org/\u{7}",
    ] {
        assert!(external_url(nein).is_err(), "angenommen: {nein:?}");
    }
    let lang = format!("https://example.org/{}", "a".repeat(MAX_LEN));
    assert!(external_url(&lang).is_err(), "zu lange Adresse angenommen");
}
