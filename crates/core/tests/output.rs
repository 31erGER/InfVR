//! Ausgabepuffer und Auswertung der Terminalausgabe (PROC-005/AK1, PROC-012/AK2, RES-005).

// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::output::{LineRing, last_error_line, strip_ansi};

fn lines(ring: &LineRing) -> Vec<String> {
    ring.snapshot()
        .lines
        .iter()
        .map(|l| String::from_utf8_lossy(&l.bytes).into_owned())
        .collect()
}

/// Der Ringspeicher hält höchstens die eingestellte Zahl vollständiger Zeilen; die
/// angefangene letzte Zeile bleibt erhalten.
#[test]
fn ring_haelt_hoechstens_n_zeilen() {
    let mut ring = LineRing::new(3, 1024);
    ring.push(b"a\nb\nc\nd\ne");
    assert_eq!(lines(&ring), vec!["b", "c", "d"]);
    assert_eq!(ring.snapshot().partial, b"e".to_vec());
    ring.push(b"f\n");
    assert_eq!(lines(&ring), vec!["c", "d", "ef"]);
    assert!(ring.snapshot().partial.is_empty());
}

/// Zeilennummern laufen fort, damit ein Client nahtlos an den Verlauf anschließen kann.
#[test]
fn ring_nummeriert_zeilen_fortlaufend() {
    let mut ring = LineRing::new(2, 1024);
    ring.push(b"a\nb\nc\n");
    let seqs: Vec<u64> = ring.snapshot().lines.iter().map(|l| l.seq).collect();
    assert_eq!(seqs, vec![2, 3]);
    assert_eq!(ring.snapshot().dropped, 1);
}

/// Eine verkleinerte Zeilenzahl verwirft die ältesten Zeilen.
#[test]
fn ring_verkleinern_verwirft_aelteste() {
    let mut ring = LineRing::new(5, 1024);
    ring.push(b"1\n2\n3\n4\n5\n");
    ring.set_capacity(2);
    assert_eq!(lines(&ring), vec!["4", "5"]);
}

/// Überlange Zeilen ohne Zeilenumbruch werden geteilt, damit der Speicher begrenzt bleibt.
#[test]
fn ring_teilt_ueberlange_zeilen() {
    let mut ring = LineRing::new(100, 4);
    ring.push(b"abcdefghij");
    assert_eq!(lines(&ring), vec!["abcd", "efgh"]);
    assert_eq!(ring.snapshot().partial, b"ij".to_vec());
}

/// Wagenrückläufe bleiben im Puffer erhalten; die Darstellung ist Sache der Oberfläche.
#[test]
fn ring_behaelt_wagenruecklauf() {
    let mut ring = LineRing::new(10, 1024);
    ring.push(b"10%\r50%\r100%\n");
    assert_eq!(lines(&ring), vec!["10%\r50%\r100%"]);
}

#[test]
fn ansi_wird_entfernt() {
    assert_eq!(strip_ansi("\u{1b}[31mFehler\u{1b}[0m: x"), "Fehler: x");
    assert_eq!(strip_ansi("a\u{1b}]0;titel\u{7}b"), "ab");
    assert_eq!(strip_ansi("50%\r100%"), "100%");
}

/// PROC-005/AK1: Die letzte Fehlermeldung wird aus der Ausgabe ermittelt.
#[test]
fn proc_005_ak1_letzte_fehlermeldung() {
    let out: Vec<Vec<u8>> = [
        "INFO starting",
        "\u{1b}[31mERROR\u{1b}[0m CUDA out of memory",
        "Traceback (most recent call last):",
        "  File \"x.py\", line 1",
        "RuntimeError: Engine core initialization failed",
        "",
        "INFO shutting down",
    ]
    .iter()
    .map(|s| s.as_bytes().to_vec())
    .collect();
    assert_eq!(
        last_error_line(out.iter().map(Vec::as_slice)).as_deref(),
        Some("RuntimeError: Engine core initialization failed")
    );
    let harmless: Vec<Vec<u8>> = vec![b"hello".to_vec(), b"  ".to_vec()];
    assert_eq!(
        last_error_line(harmless.iter().map(Vec::as_slice)).as_deref(),
        Some("hello")
    );
    assert_eq!(last_error_line(std::iter::empty()), None);

    // Radiance schreibt `E …` vor dem Startup-Bericht und danach allgemeine Schlusszeilen.
    let radiance: Vec<Vec<u8>> = [
        "I vocab: 248077 tokens",
        "E --kv-cache-dtype fp8: the 'qwen35_fp8' plugin does not serve an E4M3 cache for this model; i8 is the 8-bit cache",
        "I STARTUP REPORT -- radiance 2.10.1 -- STARTUP STOPPED",
        "E startup stopped: unsupported (the reason is said above the startup report)",
        "E model qwen3.8-27b: not loaded: startup failed with unsupported (see the log)",
        "E no model started",
    ]
    .iter()
    .map(|s| s.as_bytes().to_vec())
    .collect();
    assert_eq!(
        last_error_line(radiance.iter().map(Vec::as_slice)).as_deref(),
        Some(
            "E --kv-cache-dtype fp8: the 'qwen35_fp8' plugin does not serve an E4M3 cache for this model; i8 is the 8-bit cache"
        )
    );
}

/// RES-005/AK2 (Terminalausgabe): Ungültiges UTF-8 und Steuerzeichen führen nicht zum Absturz.
#[test]
fn res_005_ak2_kaputte_terminalausgabe() {
    let mut ring = LineRing::new(10, 16);
    let garbage: Vec<u8> = (0u8..=255).chain([0xff, 0xfe, b'\n', 0x1b, b'[']).collect();
    ring.push(&garbage);
    ring.push(&[0xc3]);
    ring.push(&[0x28, b'\n']);
    let snap = ring.snapshot();
    assert!(!snap.lines.is_empty());
    for line in &snap.lines {
        let _ = strip_ansi(&String::from_utf8_lossy(&line.bytes));
    }
    let _ = last_error_line(snap.lines.iter().map(|l| l.bytes.as_slice()));
}

/// PROC-010/AK1: Download-Fortschritt im tqdm-Format ergibt Prozent und Datei.
/// PROC-010/AK2: Nicht erkennbarer Fortschritt ergibt nichts (Zustand bleibt „startet").
#[test]
fn proc_010_ak1_ak2_download_fortschritt() {
    use infvr_core::output::parse_download_progress;
    let line = "\rDownloading model-00001-of-00002.safetensors:  45%|####      | 2.2G/4.9G";
    let p = parse_download_progress(line).unwrap();
    assert_eq!(p.progress_pct, Some(45.0));
    assert_eq!(
        p.current_file.as_deref(),
        Some("model-00001-of-00002.safetensors")
    );
    let colored = "\u{1b}[32mDownloading\u{1b}[0m config.json: 100%|##########| 1/1";
    assert_eq!(
        parse_download_progress(colored).unwrap().progress_pct,
        Some(100.0)
    );
    for other in [
        "Loading safetensors checkpoint shards:  50%|#####     | 1/2",
        "INFO Application startup complete.",
        "Downloading ohne Prozent",
        "",
    ] {
        assert_eq!(parse_download_progress(other), None, "{other}");
    }
}
