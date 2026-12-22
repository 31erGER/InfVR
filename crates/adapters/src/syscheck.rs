//! Erhebung der Fakten für die Systemprüfung (START-005): Verzeichnisse, Ports und – im
//! Container – die Gerätedateien der GPU. Ohne Nebenwirkung außer einer Probedatei, die
//! sofort wieder entfernt wird.

use std::path::{Path, PathBuf};

use infvr_core::container::ContainerRuntime;
use infvr_core::syscheck::{
    DefaultContext, DeviceFact, DirFact, HostFacts, PortFact, RuntimeFact, SpaceFact, displays_from,
};

use crate::container::CliRuntime;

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
    /// üblicherweise `/sys`; Anschlüsse der GPUs unter `class/drm` (START-007/AK3)
    pub sys_root: PathBuf,
    /// üblicherweise `/proc/sys/kernel/osrelease`, derselbe Wert wie das Feld `release` von
    /// `uname` (START-007/AK1)
    pub osrelease: PathBuf,
    /// Programme der Container-Laufzeit, die die Prüfung befragt; dazu kommen die der
    /// registrierten Installationen (START-007/AK2)
    pub container_programs: Vec<String>,
    /// Bildschirm und Terminal für Installationsbefehle (START-008/AK5)
    pub terminal: crate::terminal::TerminalEnv,
    /// Ort der Meta-Dateien der Docker-Kontexte (`~/.docker/contexts/meta`); wird nur
    /// gelesen, für die Endpunkt-Selbstheilung (ENG-033/AK1)
    pub docker_contexts_meta: PathBuf,
}

/// Ort der Modellordner im Container (Spec v1.4 §4).
pub const MODEL_ROOT: &str = "/modelle";

impl SystemEnv {
    pub fn detect() -> Self {
        let home = std::env::var("HOME").unwrap_or_default();
        SystemEnv {
            container: std::env::var("INFVR_CONTAINER").is_ok_and(|v| v == "1"),
            dev_root: "/dev".into(),
            model_root: MODEL_ROOT.into(),
            mountinfo: "/proc/self/mountinfo".into(),
            sys_root: "/sys".into(),
            osrelease: "/proc/sys/kernel/osrelease".into(),
            container_programs: vec![infvr_core::container::DEFAULT_PROGRAM.into()],
            terminal: crate::terminal::TerminalEnv::detect(),
            docker_contexts_meta: PathBuf::from(home).join(".docker/contexts/meta"),
        }
    }
}

/// Freier Platz am Pfad oder an seinem nächsten vorhandenen Elternverzeichnis.
#[cfg(unix)]
pub fn free_bytes(path: &Path) -> Option<u64> {
    let existing = path.ancestors().find(|p| p.exists())?;
    let st = nix::sys::statvfs::statvfs(existing).ok()?;
    #[allow(clippy::useless_conversion)]
    Some(u64::from(st.blocks_available()) * u64::from(st.fragment_size()))
}

#[cfg(not(unix))]
pub fn free_bytes(_path: &Path) -> Option<u64> {
    None
}

/// Prüft den nativen Docker-Kontext `default`, wenn Docker Desktop aktiv ist (E-044).
fn probe_default_context(program: &str) -> DefaultContext {
    let args = [
        "--context",
        "default",
        "version",
        "--format",
        "{{.Server.Version}}",
    ];
    match crate::run::run_capture(
        Path::new(program),
        &args,
        &std::collections::BTreeMap::new(),
        std::time::Duration::from_secs(10),
    ) {
        Ok(out) if out.success() && !out.stdout.trim().is_empty() => DefaultContext::Available,
        Ok(out) => {
            let msg = out.last_line();
            if msg.to_ascii_lowercase().contains("permission denied") {
                DefaultContext::PermissionDenied
            } else {
                DefaultContext::Unavailable(msg)
            }
        }
        Err(e) => DefaultContext::Unavailable(e.to_string()),
    }
}

/// Wie die Container-Laufzeit antwortet (START-007/AK2, E-044).
pub fn runtime_fact(program: &str) -> RuntimeFact {
    let rt = CliRuntime::new(program);
    match rt.version() {
        Ok(v) => {
            let operating_system = rt.operating_system();
            let is_desktop = operating_system
                .as_deref()
                .is_some_and(|os| os.contains("Docker Desktop"));
            let is_docker = program.rsplit('/').next() == Some("docker");
            let default_context = (is_desktop && is_docker).then(|| probe_default_context(program));
            let pending_group = matches!(default_context, Some(DefaultContext::PermissionDenied))
                .then(|| crate::prereq_check::pending_group("docker"))
                .flatten();
            RuntimeFact {
                program: program.to_string(),
                version: Some(v),
                error: None,
                operating_system,
                pending_group,
                default_context,
            }
        }
        Err(e) => RuntimeFact {
            program: program.to_string(),
            version: None,
            error: Some(e),
            operating_system: None,
            pending_group: crate::prereq_check::pending_group("docker"),
            default_context: None,
        },
    }
}

/// Tatsachen für Engines im Container (START-007, Spec v1.10 §5.2): Kernel, Laufzeiten,
/// Bildschirme je GPU, freier Platz der genannten Verzeichnisse und der Ablage jeder
/// erreichbaren Laufzeit. Gelesen wird nur.
pub fn host_facts(env: &SystemEnv, programs: &[String], dirs: &[(String, PathBuf)]) -> HostFacts {
    let kernel = std::fs::read_to_string(&env.osrelease)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let mut space: Vec<SpaceFact> = dirs
        .iter()
        .map(|(title, path)| SpaceFact {
            title: title.clone(),
            path: path.display().to_string(),
            free_bytes: free_bytes(path),
        })
        .collect();
    let mut runtimes = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for program in programs.iter().chain(&env.container_programs) {
        if !seen.insert(program.clone()) {
            continue;
        }
        let fact = runtime_fact(program);
        if fact.version.is_some()
            && let Some(root) = CliRuntime::new(program).root_dir()
        {
            space.push(SpaceFact {
                title: format!("Ablage von {program}"),
                free_bytes: free_bytes(Path::new(&root)),
                path: root,
            });
        }
        runtimes.push(fact);
    }
    HostFacts {
        kernel,
        runtimes,
        displays: displays(env),
        space,
    }
}

/// Anschlüsse aller GPUs aus `<sys>/class/drm/card<N>-<Anschluss>/status` (START-007/AK3).
pub fn displays(env: &SystemEnv) -> Vec<infvr_core::syscheck::DisplayFact> {
    let entries: Vec<(String, String)> = std::fs::read_dir(env.sys_root.join("class/drm"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let status = std::fs::read_to_string(e.path().join("status")).ok()?;
            Some((name, status))
        })
        .collect();
    displays_from(&entries)
}

/// Karte (`cardN`) der GPU mit dem n-ten Render-Gerät (`renderD*`, nach Namen sortiert wie
/// beim Platzhalter `{render}`), über dieselbe PCI-Adresse in `/dev/dri/by-path`, sonst über
/// `<sys>/class/drm` (CMD-009/AK3, ENG-031/AK2); in einem Container fehlt `by-path` oft.
/// Liefert Karte und Render-Gerät; `None`, wo das nicht ermittelbar ist.
pub fn card_of_render(env: &SystemEnv, index: usize) -> Option<(String, String)> {
    let dri = env.dev_root.join("dri");
    let mut renders: Vec<String> = std::fs::read_dir(&dri)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("renderD"))
        .collect();
    renders.sort();
    let render = renders.get(index)?.clone();
    let card = card_by_path(&dri, &render).or_else(|| card_by_sysfs(&env.sys_root, &render))?;
    Some((card, render))
}

fn card_by_path(dri: &Path, render: &str) -> Option<String> {
    let links: Vec<(String, String)> = std::fs::read_dir(dri.join("by-path"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let target = std::fs::read_link(e.path()).ok()?;
            Some((name, target.file_name()?.to_string_lossy().to_string()))
        })
        .collect();
    let pci = links.iter().find_map(|(n, t)| {
        if t == render {
            n.strip_suffix("-render")
        } else {
            None
        }
    })?;
    links
        .iter()
        .find_map(|(n, t)| (n.strip_suffix("-card") == Some(pci)).then(|| t.clone()))
}

fn card_by_sysfs(sys_root: &Path, render: &str) -> Option<String> {
    let dir = sys_root.join("class/drm").join(render).join("device/drm");
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .find(|n| n.starts_with("card"))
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
