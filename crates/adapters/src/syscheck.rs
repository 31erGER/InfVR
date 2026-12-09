//! Erhebung der Fakten für die Systemprüfung (START-005): Verzeichnisse, Ports und – im
//! Container – die Gerätedateien der GPU. Ohne Nebenwirkung außer einer Probedatei, die
//! sofort wieder entfernt wird.

use std::path::{Path, PathBuf};

use infvr_core::syscheck::{DeviceFact, DirFact, PortFact};

/// Prüft, ob das Verzeichnis vorhanden (oder anlegbar) und beschreibbar ist.
pub fn dir_fact(title: &str, variable: &str, path: &Path) -> DirFact {
    let probe = path.join(format!(".infvr-pruefung-{}", std::process::id()));
    let result = std::fs::create_dir_all(path)
        .and_then(|()| std::fs::write(&probe, b""))
        .and_then(|()| std::fs::remove_file(&probe));
    DirFact {
        title: title.into(),
        variable: variable.into(),
        path: path.display().to_string(),
        writable: result.is_ok(),
        error: result.err().map(|e| e.to_string()),
    }
}

/// Wer lauscht auf dem Port? `own` sagt, ob es der eigene laufende Server ist.
#[cfg(target_os = "linux")]
pub fn port_fact(title: &str, port: u16, own: bool) -> PortFact {
    let owner = crate::ports::port_owner(port);
    PortFact {
        title: title.into(),
        port,
        own: own && owner.is_some(),
        occupied_by: owner.map(|o| match (o.command, o.pid) {
            (Some(c), Some(p)) => format!("{c} (PID {p})"),
            (None, Some(p)) => format!("PID {p}"),
            (Some(c), None) => c,
            (None, None) => "einem anderen Programm".into(),
        }),
    }
}

#[cfg(not(target_os = "linux"))]
pub fn port_fact(title: &str, port: u16, _own: bool) -> PortFact {
    PortFact {
        title: title.into(),
        port,
        occupied_by: None,
        own: false,
    }
}

/// Gerätedateien, über die Engines die GPU ansprechen: `kfd` und die Render-Knoten (AMD),
/// `nvidia*` (NVIDIA). Das sind Namen des Linux-Kerns und der Treiber, kein Wissen über eine
/// Engine.
fn gpu_device_paths(dev_root: &Path) -> Vec<PathBuf> {
    let listed = |dir: PathBuf, prefix: &str| {
        let mut found: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with(prefix))
            })
            .collect();
        found.sort();
        found
    };
    let mut out = Vec::new();
    let kfd = dev_root.join("kfd");
    if kfd.exists() {
        out.push(kfd);
    }
    out.extend(listed(dev_root.join("dri"), "renderD"));
    out.extend(listed(dev_root.to_path_buf(), "nvidia"));
    out
}

/// Durchgereichte GPU-Geräte und ob der laufende Benutzer sie öffnen darf (START-005/AK2).
#[cfg(unix)]
pub fn device_facts(dev_root: &Path) -> Vec<DeviceFact> {
    use nix::unistd::{AccessFlags, access};
    gpu_device_paths(dev_root)
        .into_iter()
        .map(|path| DeviceFact {
            accessible: access(&path, AccessFlags::R_OK | AccessFlags::W_OK).is_ok(),
            path: path.display().to_string(),
        })
        .collect()
}

#[cfg(not(unix))]
pub fn device_facts(dev_root: &Path) -> Vec<DeviceFact> {
    gpu_device_paths(dev_root)
        .into_iter()
        .map(|path| DeviceFact {
            accessible: false,
            path: path.display().to_string(),
        })
        .collect()
}

/// Der Rechner, wie ihn die Systemprüfung betrachtet; in Tests nachgebildet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemEnv {
    /// läuft im Container (`INFVR_CONTAINER=1`, vom Image gesetzt)
    pub container: bool,
    /// üblicherweise `/dev`
    pub dev_root: PathBuf,
    /// Ort, unter dem Modellordner in den Container eingehängt werden
    pub model_root: PathBuf,
    /// üblicherweise `/proc/self/mountinfo`
    pub mountinfo: PathBuf,
}

/// Ort der Modellordner im Container (Spec v1.4 §4).
pub const MODEL_ROOT: &str = "/modelle";

impl SystemEnv {
    pub fn detect() -> Self {
        SystemEnv {
            container: std::env::var("INFVR_CONTAINER").is_ok_and(|v| v == "1"),
            dev_root: "/dev".into(),
            model_root: MODEL_ROOT.into(),
            mountinfo: "/proc/self/mountinfo".into(),
        }
    }
}

/// Einhängepunkte aus dem Text von `/proc/self/mountinfo` (fünftes Feld; Sonderzeichen
/// stehen dort als `\040` und ähnlich).
pub fn mount_points(mountinfo: &str) -> Vec<String> {
    fn unescape(field: &str) -> String {
        let mut out = String::new();
        let mut rest = field;
        while let Some(i) = rest.find('\\') {
            let (head, tail) = rest.split_at(i);
            out.push_str(head);
            let code = tail.get(1..4).and_then(|c| u8::from_str_radix(c, 8).ok());
            match code {
                Some(byte) => {
                    out.push(char::from(byte));
                    rest = tail.get(4..).unwrap_or("");
                }
                None => {
                    out.push('\\');
                    rest = tail.get(1..).unwrap_or("");
                }
            }
        }
        out.push_str(rest);
        out
    }
    mountinfo
        .lines()
        .filter_map(|l| l.split(' ').nth(4))
        .map(unescape)
        .collect()
}

/// Ein in den Container eingehängter Modellordner (START-003/AK5).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ModelMount {
    pub path: String,
    /// ohne Inhalt, z. B. das leere Volume der Vorgabe
    pub empty: bool,
}

/// Eingehängte Modellordner: der Ort selbst oder Ordner darunter.
pub fn model_mounts(env: &SystemEnv) -> Vec<ModelMount> {
    let root = env.model_root.display().to_string();
    let below = format!("{}/", root.trim_end_matches('/'));
    let mut paths: Vec<String> = std::fs::read_to_string(&env.mountinfo)
        .map(|t| mount_points(&t))
        .unwrap_or_default()
        .into_iter()
        .filter(|m| *m == root || m.starts_with(&below))
        .collect();
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .map(|path| ModelMount {
            empty: std::fs::read_dir(&path).map_or(true, |mut d| d.next().is_none()),
            path,
        })
        .collect()
}
