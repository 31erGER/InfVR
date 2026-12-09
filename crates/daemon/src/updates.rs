//! Suche nach neuen Engine-Versionen (ENG-018, ENG-019) und der bekannte Stand dazu.
//!
//! Wie die neueste Version zu ermitteln ist, steht im Rezept; hier wird der Befehl
//! ausgeführt, die Version gelesen und der Stand je Installation festgehalten. Gesucht
//! wird nur auf Anforderung einer verbundenen Oberfläche; einen eigenen Zeitgeber hat
//! der Dienst dafür nicht (ENG-019/AK5).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use infvr_adapters::run::run_capture;
use infvr_core::recipe::{Input, Latest, read_latest};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Abstand zwischen zwei selbsttätigen Suchen (ENG-019/AK4).
pub const AUTO_INTERVAL_SECS: u64 = 24 * 3600;
/// Zeitgrenze einer Abfrage; danach gilt sie als gescheitert (ENG-018/AK3).
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(30);
/// Zeitgrenze für den Vorschlag einer Eingabe (ENG-016/AK1).
const DETECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Letzter bekannter Stand zu einer Installation (ENG-018/AK3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    #[serde(default)]
    pub available: Option<String>,
    /// Zeitpunkt der letzten erfolgreichen Suche, Sekunden seit 1970
    #[serde(default)]
    pub checked_at: Option<u64>,
    /// Fehler der letzten Suche; `None` nach einer erfolgreichen
    #[serde(default)]
    pub error: Option<String>,
}

/// Stand aller Installationen und Zeitpunkt der letzten selbsttätigen Suche.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateState {
    #[serde(default)]
    pub last_auto: u64,
    #[serde(default)]
    pub entries: BTreeMap<Uuid, Known>,
}

impl UpdateState {
    /// Fehlt die Datei oder ist sie unlesbar, ist nichts bekannt.
    pub fn load(path: &Path) -> UpdateState {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        infvr_adapters::files::write_atomic(path, text.as_bytes())
    }

    /// Darf jetzt selbsttätig gesucht werden (ENG-019/AK4)?
    pub fn auto_due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_auto) >= AUTO_INTERVAL_SECS
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn run_words(words: &[String], timeout: Duration) -> Result<String, String> {
    let (program, args) = words.split_first().ok_or("kein Befehl")?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = run_capture(Path::new(program), &args, &BTreeMap::new(), timeout)
        .map_err(|e| e.to_string())?;
    if !out.success() {
        return Err(match out.code {
            Some(code) => format!("Abfrage endete mit Exit-Code {code}: {}", out.last_line()),
            None => format!("Abfrage wurde beendet: {}", out.last_line()),
        });
    }
    Ok(out.stdout)
}

/// Führt die Abfrage des Rezepts aus und liest die neueste Version (ENG-018/AK1). Jeder
/// Fehlschlag – Befehl fehlt, kein Netz, Unlesbares – ist ein Fehler mit Begründung.
pub fn lookup(latest: &Latest) -> Result<String, String> {
    read_latest(&latest.extract, &run_words(&latest.run, LOOKUP_TIMEOUT)?)
}

/// Vorschlag für eine Eingabe: erste nicht leere Zeile der Ausgabe des Befehls aus dem
/// Rezept; ohne Befehl oder bei einem Fehlschlag gibt es keinen (ENG-016/AK1).
pub fn detect_input(input: &Input) -> Option<String> {
    if input.detect.is_empty() {
        return None;
    }
    let out = run_words(&input.detect, DETECT_TIMEOUT).ok()?;
    out.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

/// Platzbedarf eines Verzeichnisses in Bytes; Verweise werden nicht verfolgt.
pub fn dir_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}
