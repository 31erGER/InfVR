//! Tests für Prozessname, Speicheraufteilung und Datei-Einordnung (`PROC-015`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::process_info::{
    LoadedFileKind, ProcessMemory, classify_runtime_path, combine_process_group, explain_memory,
    extract_mapped_paths, parse_proc_status, upgrade_radiance_wrapper_script,
};

/// PROC-015/AK1: Ältere Startskripte der vorgebauten Radiance-Variante werden sauber auf den
/// Prozessnamen `InfVR` umgestellt; bereits umgestellte oder fremde Skripte bleiben unverändert.
#[test]
fn proc_015_ak1_radiance_startskript_auf_infvr_umstellen() {
    let old = "\
#!/bin/sh
# Startet Radiance 2.10.1 mit dem Lader und den Bibliotheken aus dem Image (InfVR).
root='/opt/engines/radiance/root'
if [ \"${1:-}\" = --version ]; then echo 'radiance 2.10.1'; exit 0; fi
exec \"$root/lib64/ld-linux-x86-64.so.2\" --library-path \"$root/usr/lib/x86_64-linux-gnu\" \"$root/opt/radiance/bin/radiance\" \"$@\"
";
    let upgraded = upgrade_radiance_wrapper_script(old).unwrap();
    assert!(upgraded.contains("loader=\"$root/lib64/InfVR\""));
    assert!(upgraded.contains("--argv0 InfVR"));
    assert!(upgraded.contains("ln -sf ld-linux-x86-64.so.2"));
    // Idempotent: zweiter Aufruf ändert nichts
    assert!(upgrade_radiance_wrapper_script(&upgraded).is_none());
    // Fremdes Skript bleibt unangetastet
    assert!(
        upgrade_radiance_wrapper_script("#!/bin/sh\nexec /usr/bin/radiance \"$@\"\n").is_none()
    );
}

/// PROC-015/AK2: Auswertung von `/proc/<pid>/status`, Prozessgruppen-Summe, `/proc/<pid>/maps`,
/// Dateieinordnung und verständliche Speicher-Erklärung.
#[test]
fn proc_015_ak2_speicher_und_dateien_auswerten() {
    let status = "\
Name:\tInfVR
State:\tS (sleeping)
VmSize:\t98373096 kB
VmLck:\t    1100 kB
VmRSS:\t13091884 kB
RssAnon:\t13001812 kB
RssFile:\t    2020 kB
RssShmem:\t   88052 kB
Threads:\t72
";
    let eng = parse_proc_status(1234, status).unwrap();
    assert_eq!(eng.name, "InfVR");
    assert_eq!(eng.rss_bytes, 13_091_884 * 1024);
    assert_eq!(eng.anon_bytes, 13_001_812 * 1024);
    assert_eq!(eng.file_bytes, 2_020 * 1024);
    assert_eq!(eng.shmem_bytes, 88_052 * 1024);
    assert_eq!(eng.locked_bytes, 1_100 * 1024);
    assert_eq!(eng.threads, 72);

    let worker = ProcessMemory {
        pid: 1235,
        name: "worker".into(),
        rss_bytes: 100 * 1024 * 1024,
        anon_bytes: 90 * 1024 * 1024,
        file_bytes: 10 * 1024 * 1024,
        shmem_bytes: 0,
        locked_bytes: 0,
        threads: 4,
        process_count: 1,
    };
    let group = combine_process_group(eng.clone(), &[worker]);
    assert_eq!(group.process_count, 2);
    assert_eq!(group.threads, 76);
    assert_eq!(group.rss_bytes, eng.rss_bytes + 100 * 1024 * 1024);

    let maps = "\
7f0000000000-7f0000010000 r-xp 00000000 08:01 10 /usr/lib/x86_64-linux-gnu/libc.so.6
7f0000020000-7f0000030000 r--p 00000000 08:01 11 /dev/kfd
7f0000040000-7f0100040000 r--p 00000000 08:01 12 /home/benutzer/ai/models/qwen.rad
7f0000050000-7f0000060000 r-xp 00000000 08:01 13 /opt/infvr/engines/rad/root/opt/radiance/bin/radiance
";
    let paths = extract_mapped_paths(maps);
    assert_eq!(
        paths,
        vec![
            "/home/benutzer/ai/models/qwen.rad",
            "/opt/infvr/engines/rad/root/opt/radiance/bin/radiance",
        ]
    );
    assert_eq!(
        classify_runtime_path("/home/benutzer/ai/models/qwen.rad").map(|(k, _)| k),
        Some(LoadedFileKind::Model)
    );
    assert_eq!(
        classify_runtime_path("/home/benutzer/ai/models/muse15.jinja").map(|(k, _)| k),
        Some(LoadedFileKind::Template)
    );
    assert!(classify_runtime_path("/usr/lib/libhip.so.7").is_none());

    let infvr = ProcessMemory {
        pid: 100,
        name: "infvr-server".into(),
        rss_bytes: 24 * 1024 * 1024,
        ..Default::default()
    };
    let text = explain_memory(&infvr, Some(&eng)).unwrap();
    assert!(text.contains("24 MiB") && text.contains("GiB"), "{text}");
}
