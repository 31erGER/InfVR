//! Prozess-Speicheraufteilung, geladene Dateien und Startskript-Anpassung (`PROC-015`).
//!
//! Reine Domänenlogik ohne Ein-/Ausgabe (`DEV-003/AK5`): Auswertung von `/proc/<pid>/status`
//! und `/proc/<pid>/maps`, Einordnung geöffneter/eingeblendeter Dateien, verständliche
//! Erklärung hoher RAM-Belegung sowie Aktualisierung älterer Radiance-Startskripte auf den
//! Prozessnamen `InfVR`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Speicher- und Grunddaten eines Prozesses oder einer Prozessgruppe (`PROC-015/AK2`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ProcessMemory {
    pub pid: u32,
    pub name: String,
    /// gesamter belegter Arbeitsspeicher (`VmRSS`) in Bytes
    pub rss_bytes: u64,
    /// anonymer Arbeitsspeicher (`RssAnon`: Heap, Host-Pools, Prefix-Cache, Aktivierungspuffer)
    pub anon_bytes: u64,
    /// aus Dateien eingeblendeter Speicher (`RssFile`)
    pub file_bytes: u64,
    /// geteilter / GPU-Treiber-Speicher (`RssShmem`)
    pub shmem_bytes: u64,
    /// im RAM gesperrter Speicher (`VmLck`, `mlock`)
    pub locked_bytes: u64,
    pub threads: u32,
    /// Anzahl einbezogener Prozesse (bei Prozessgruppen mit Kindprozessen > 1)
    pub process_count: u32,
}

/// Einordnung einer geladenen oder von InfVR verwalteten Datei (`PROC-015/AK2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LoadedFileKind {
    Model,
    Template,
    Config,
    Log,
    Engine,
    Data,
    Other,
}

/// Eine vom laufenden Engine-Prozess geöffnete oder von InfVR verwaltete Datei (`PROC-015/AK2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct LoadedFile {
    pub path: String,
    pub kind: LoadedFileKind,
    /// Dateigröße auf dem Datenträger in Bytes, falls lesbar
    pub size_bytes: Option<u64>,
    /// kurze, verständliche Beschreibung der Rolle (z. B. „Modell-Datei (offen)“)
    pub source: String,
}

/// Antwort auf `server.inspect` (`PROC-015/AK2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ServerInspection {
    /// Speicherverbrauch des InfVR-Dienstes selbst (`infvr-server` / `infvr-daemon`)
    pub infvr_process: ProcessMemory,
    /// Speicherverbrauch der laufenden Engine-Prozessgruppe (falls ein Server läuft)
    pub engine_process: Option<ProcessMemory>,
    /// geladene und verwaltete Dateien, nach Bedeutung sortiert
    pub files: Vec<LoadedFile>,
    /// verständliche Einordnung des RAM-Verbrauchs für die Ansicht „Server“
    pub explanation: Option<String>,
}

/// Liest die relevanten Felder aus `/proc/<pid>/status` (`PROC-015/AK2`).
pub fn parse_proc_status(pid: u32, text: &str) -> Option<ProcessMemory> {
    let mut mem = ProcessMemory {
        pid,
        process_count: 1,
        ..Default::default()
    };
    let mut saw_name = false;
    for line in text.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let val = rest.trim();
        match key {
            "Name" => {
                mem.name = val.to_string();
                saw_name = true;
            }
            "VmRSS" => mem.rss_bytes = parse_kb_to_bytes(val),
            "RssAnon" => mem.anon_bytes = parse_kb_to_bytes(val),
            "RssFile" => mem.file_bytes = parse_kb_to_bytes(val),
            "RssShmem" => mem.shmem_bytes = parse_kb_to_bytes(val),
            "VmLck" => mem.locked_bytes = parse_kb_to_bytes(val),
            "Threads" => {
                if let Ok(t) = val.parse::<u32>() {
                    mem.threads = t;
                }
            }
            _ => {}
        }
    }
    saw_name.then_some(mem)
}

fn parse_kb_to_bytes(val: &str) -> u64 {
    val.split_whitespace()
        .next()
        .and_then(|n| n.parse::<u64>().ok())
        .map(|kb| kb.saturating_mul(1024))
        .unwrap_or(0)
}

/// Summiert mehrere Prozesse einer Prozessgruppe auf den Hauptprozess.
pub fn combine_process_group(leader: ProcessMemory, others: &[ProcessMemory]) -> ProcessMemory {
    let mut total = leader;
    for p in others {
        total.rss_bytes = total.rss_bytes.saturating_add(p.rss_bytes);
        total.anon_bytes = total.anon_bytes.saturating_add(p.anon_bytes);
        total.file_bytes = total.file_bytes.saturating_add(p.file_bytes);
        total.shmem_bytes = total.shmem_bytes.saturating_add(p.shmem_bytes);
        total.locked_bytes = total.locked_bytes.saturating_add(p.locked_bytes);
        total.threads = total.threads.saturating_add(p.threads);
        total.process_count = total.process_count.saturating_add(p.process_count);
    }
    total
}

/// Liest eindeutige Dateipfade aus `/proc/<pid>/maps` (ignoriert System-, Geräte- und `.so`-Pfade).
pub fn extract_mapped_paths(maps_text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    for line in maps_text.lines() {
        let mut parts = line.split_whitespace();
        // Format: addr perms offset dev inode [pathname...]
        let Some(path) = parts.nth(5) else {
            continue;
        };
        if !path.starts_with('/') {
            continue;
        }
        // Rest der Zeile mit Leerzeichen im Pfad wieder zusammenfügen
        let full = match line.find(path) {
            Some(idx) => line.get(idx..).unwrap_or(path).trim(),
            None => path,
        };
        let clean = full.strip_suffix(" (deleted)").unwrap_or(full);
        if classify_runtime_path(clean).is_some() {
            seen.insert(clean.to_string());
        }
    }
    seen.into_iter().collect()
}

/// Prüft, ob ein geöffneter oder eingeblendeter Pfad für die Dateiliste relevant ist, und ordnet
/// ihn ein. Systembibliotheken, Geräte, Sockets und Pipes entfallen.
pub fn classify_runtime_path(path: &str) -> Option<(LoadedFileKind, &'static str)> {
    if !path.starts_with('/') {
        return None;
    }
    for prefix in [
        "/dev/", "/proc/", "/sys/", "/usr/lib", "/lib/", "/lib64/", "/etc/",
    ] {
        if path.starts_with(prefix) {
            return None;
        }
    }
    let lower = path.to_ascii_lowercase();
    if lower.contains(".so.") || lower.ends_with(".so") || lower.ends_with(".pyc") {
        return None;
    }
    if lower.ends_with(".rad")
        || lower.ends_with(".gguf")
        || lower.ends_with(".safetensors")
        || lower.ends_with(".bin")
        || lower.ends_with(".pt")
        || lower.ends_with(".pth")
        || lower.ends_with(".onnx")
    {
        return Some((LoadedFileKind::Model, "Modell-Datei (geladen)"));
    }
    if lower.ends_with(".jinja") || lower.ends_with(".jinja2") {
        return Some((LoadedFileKind::Template, "Chat-Vorlage"));
    }
    if lower.ends_with(".yaml") || lower.ends_with(".yml") || lower.ends_with(".toml") {
        return Some((LoadedFileKind::Config, "Konfigurationsdatei"));
    }
    if lower.ends_with(".log") {
        return Some((LoadedFileKind::Log, "Protokolldatei"));
    }
    if lower.ends_with(".jsonl") {
        return Some((LoadedFileKind::Data, "Statistik-Ablage"));
    }
    if lower.ends_with("/radiance") || lower.ends_with("/llama-server") || lower.ends_with("/vllm")
    {
        return Some((LoadedFileKind::Engine, "Engine-Programm"));
    }
    None
}

/// Verständliche Erklärung, warum der Engine-Prozess viel Arbeitsspeicher belegt (`PROC-015/AK3`).
pub fn explain_memory(infvr: &ProcessMemory, engine: Option<&ProcessMemory>) -> Option<String> {
    let eng = engine?;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    let infvr_mib = (infvr.rss_bytes as f64) / MIB;
    if eng.rss_bytes < 512 * 1024 * 1024 {
        return None;
    }
    let eng_gib = (eng.rss_bytes as f64) / GIB;
    if eng.anon_bytes > eng.file_bytes.saturating_mul(2) {
        Some(format!(
            "InfVR selbst nutzt nur ca. {infvr_mib:.0} MiB RAM. Die {eng_gib:.1} GiB belegt der laufende Engine-Prozess (größtenteils Arbeitsspeicher-Puffer wie Host-Pools, Prefix-Cache, Checkpoints, Aktivierungspuffer und GPU-Treiber)."
        ))
    } else {
        Some(format!(
            "InfVR selbst nutzt nur ca. {infvr_mib:.0} MiB RAM. Die {eng_gib:.1} GiB belegt der laufende Engine-Prozess (überwiegend eingeblendete Modell-Dateien und Laufzeitpuffer)."
        ))
    }
}

/// Aktualisiert ein früher von InfVR erzeugtes Radiance-Startskript (`vorgebaut`), sodass der
/// Prozess unter dem Namen `InfVR` statt `ld-linux-x86-64.so.2` erscheint (`PROC-015/AK1`).
/// Liefert `None`, wenn das Skript nicht betroffen oder bereits aktuell ist.
pub fn upgrade_radiance_wrapper_script(script: &str) -> Option<String> {
    const OLD_EXEC: &str = r#"exec "$root/lib64/ld-linux-x86-64.so.2" --library-path "$root/usr/lib/x86_64-linux-gnu" "$root/opt/radiance/bin/radiance" "$@""#;
    const NEW_EXEC: &str = "loader=\"$root/lib64/InfVR\"\n[ -e \"$loader\" ] || ln -sf ld-linux-x86-64.so.2 \"$loader\" 2>/dev/null || loader=\"$root/lib64/ld-linux-x86-64.so.2\"\nexec \"$loader\" --argv0 InfVR --library-path \"$root/usr/lib/x86_64-linux-gnu\" \"$root/opt/radiance/bin/radiance\" \"$@\"";

    if !script.contains("# Startet Radiance ")
        || script.contains("loader=\"$root/lib64/InfVR\"")
        || !script.contains(OLD_EXEC)
    {
        return None;
    }
    Some(script.replacen(OLD_EXEC, NEW_EXEC, 1))
}
