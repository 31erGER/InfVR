//! DIST-015/AK5: Gestartete Programme erben den Zugangsschlüssel des Server-Modus nicht.
//!
//! Eigenes Testprogramm, weil der Test die Umgebung des Prozesses ändert.

#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use infvr_adapters::process::spawn_in_pty;
use infvr_adapters::run::run_capture;
use infvr_core::cmdline::{CommandSpec, Segment, SegmentKind};

const SCRIPT: &str = "echo zugang=${INFVR_ZUGANG:-fehlt} andere=${INFVR_ANDERE:-fehlt}";

#[tokio::test]
async fn dist_015_ak5_kein_zugangsschluessel_fuer_gestartete_programme() {
    // SAFETY: einziger Test dieses Programms; vor jedem Start eines Prozesses gesetzt.
    unsafe {
        std::env::set_var("INFVR_ZUGANG", "geheimer-zugang");
        std::env::set_var("INFVR_ANDERE", "bleibt");
    }

    // kurzlebige Hilfsprozesse (Version, Schema, Prüfungen)
    let out = run_capture(
        Path::new("/bin/sh"),
        &["-c", SCRIPT],
        &BTreeMap::new(),
        Duration::from_secs(10),
    )
    .unwrap();
    assert_eq!(out.stdout.trim(), "zugang=fehlt andere=bleibt");

    // Engine und Rezeptbefehle im Pseudo-Terminal
    let spec = CommandSpec {
        env: BTreeMap::new(),
        program: "/bin/sh".into(),
        args: vec!["-c".into(), SCRIPT.into()],
        segments: vec![Segment {
            kind: SegmentKind::Program,
            text: "/bin/sh".into(),
        }],
    };
    let mut proc = spawn_in_pty(&spec).unwrap();
    let mut text = String::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !text.contains("andere=") && Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(200), proc.output.recv()).await {
            Ok(Some(chunk)) => text.push_str(&String::from_utf8_lossy(&chunk)),
            Ok(None) => break,
            Err(_) => {}
        }
    }
    assert!(text.contains("zugang=fehlt andere=bleibt"), "{text}");
}
