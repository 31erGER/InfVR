//! Dateien sicher schreiben und Orte des Produkts ermitteln.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Schreibt über eine temporäre Datei und Umbenennen, damit nie eine halbe Datei entsteht.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// Darf der Dienst in diesem Ordner Dateien anlegen?
#[cfg(unix)]
pub fn writable(dir: &Path) -> bool {
    use nix::unistd::{AccessFlags, access};
    dir.is_dir() && access(dir, AccessFlags::W_OK | AccessFlags::X_OK).is_ok()
}

#[cfg(not(unix))]
pub fn writable(_dir: &Path) -> bool {
    false
}

fn env_dir(own: &str, xdg: &str, home_rel: &str) -> PathBuf {
    let var = |n: &str| {
        std::env::var_os(n)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    var(own)
        .or_else(|| var(xdg).map(|d| d.join("infvr")))
        .or_else(|| var("HOME").map(|h| h.join(home_rel).join("infvr")))
        .unwrap_or_else(|| std::env::temp_dir().join("infvr"))
}

/// Orte für Konfiguration (Presets, Register, Zuordnungsdateien) und Zwischenspeicher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDirs {
    pub config: PathBuf,
    pub cache: PathBuf,
    /// über das Produkt bezogene Engines (ENG-014/AK5)
    pub data: PathBuf,
}

impl DataDirs {
    /// `INFVR_CONFIG_DIR` bzw. `$XDG_CONFIG_HOME/infvr` bzw. `~/.config/infvr`;
    /// `INFVR_CACHE_DIR` bzw. `$XDG_CACHE_HOME/infvr` bzw. `~/.cache/infvr`;
    /// `INFVR_DATA_DIR` bzw. `$XDG_DATA_HOME/infvr` bzw. `~/.local/share/infvr`.
    pub fn from_env() -> Self {
        DataDirs {
            config: env_dir("INFVR_CONFIG_DIR", "XDG_CONFIG_HOME", ".config"),
            cache: env_dir("INFVR_CACHE_DIR", "XDG_CACHE_HOME", ".cache"),
            data: env_dir("INFVR_DATA_DIR", "XDG_DATA_HOME", ".local/share"),
        }
    }

    /// Wurzel der bezogenen Engines; je Installation ein Unterverzeichnis.
    pub fn engines(&self) -> PathBuf {
        self.data.join("engines")
    }

    pub fn installations(&self) -> PathBuf {
        self.config.join("installations.toml")
    }

    pub fn presets(&self) -> PathBuf {
        self.config.join("presets")
    }

    pub fn overlays(&self) -> PathBuf {
        self.config.join("overlays")
    }

    pub fn schemas(&self) -> PathBuf {
        self.cache.join("schemas")
    }
}

/// Aktuelle Zeit nach RFC 3339 in UTC, sekundengenau.
pub fn now_rfc3339() -> String {
    rfc3339(std::time::SystemTime::now())
}

/// Zeitpunkt nach RFC 3339 in UTC, sekundengenau.
pub fn rfc3339(time: std::time::SystemTime) -> String {
    let secs = time
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    // Kalenderdatum aus Tagen seit 1970-01-01 (Verfahren nach Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}
