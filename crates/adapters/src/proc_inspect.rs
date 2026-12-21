//! Lesen von Prozess-Speicher und geöffneten/eingeblendeten Dateien aus `/proc` sowie
//! Anpassung älterer Radiance-Startskripte (`PROC-015`).

use std::collections::BTreeMap;
use std::path::Path;

use infvr_core::process_info::{
    LoadedFile, LoadedFileKind, ProcessMemory, classify_runtime_path, combine_process_group,
    extract_mapped_paths, parse_proc_status, upgrade_radiance_wrapper_script,
};

use crate::files::write_atomic;

/// Liest Speicher- und Grunddaten eines einzelnen Prozesses aus `/proc/<pid>/status`.
#[cfg(target_os = "linux")]
pub fn inspect_process(pid: u32) -> Option<ProcessMemory> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    parse_proc_status(pid, &text)
}

#[cfg(not(target_os = "linux"))]
pub fn inspect_process(_pid: u32) -> Option<ProcessMemory> {
    None
}

/// Liest Speicher und geöffnete/eingeblendete Dateien der gesamten Engine-Prozessgruppe (`PROC-015/AK2`).
#[cfg(target_os = "linux")]
pub fn inspect_process_group(pgid: u32) -> (Option<ProcessMemory>, Vec<LoadedFile>) {
    let mut pids = crate::process::group_members(pgid);
    if !pids.contains(&pgid) {
        pids.insert(0, pgid);
    }
    let mut leader = None;
    let mut others = Vec::new();
    let mut files: BTreeMap<String, LoadedFile> = BTreeMap::new();

    for pid in pids {
        if let Some(mem) = inspect_process(pid) {
            if pid == pgid && leader.is_none() {
                leader = Some(mem);
            } else {
                others.push(mem);
            }
        }
        collect_open_fds(pid, &mut files);
        collect_mapped_files(pid, &mut files);
    }

    let mem = match leader {
        Some(l) => Some(combine_process_group(l, &others)),
        None => {
            let mut it = others.into_iter();
            it.next().map(|first| {
                let rest: Vec<ProcessMemory> = it.collect();
                combine_process_group(first, &rest)
            })
        }
    };
    (mem, files.into_values().collect())
}

#[cfg(not(target_os = "linux"))]
pub fn inspect_process_group(_pgid: u32) -> (Option<ProcessMemory>, Vec<LoadedFile>) {
    (None, Vec::new())
}

#[cfg(target_os = "linux")]
fn collect_open_fds(pid: u32, files: &mut BTreeMap<String, LoadedFile>) {
    let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
        return;
    };
    for entry in dir.flatten() {
        let Ok(target) = std::fs::read_link(entry.path()) else {
            continue;
        };
        let path_str = target.to_string_lossy();
        let clean = path_str.strip_suffix(" (deleted)").unwrap_or(&path_str);
        if let Some((kind, source)) = classify_runtime_path(clean) {
            files
                .entry(clean.to_string())
                .or_insert_with(|| file_info(Path::new(clean), kind, source));
        }
    }
}

#[cfg(target_os = "linux")]
fn collect_mapped_files(pid: u32, files: &mut BTreeMap<String, LoadedFile>) {
    let Ok(maps) = std::fs::read_to_string(format!("/proc/{pid}/maps")) else {
        return;
    };
    for path in extract_mapped_paths(&maps) {
        if let Some((kind, source)) = classify_runtime_path(&path) {
            files
                .entry(path.clone())
                .or_insert_with(|| file_info(Path::new(&path), kind, source));
        }
    }
}

/// Erzeugt einen `LoadedFile`-Eintrag mit aktueller Größe auf dem Datenträger.
pub fn file_info(path: &Path, kind: LoadedFileKind, source: impl Into<String>) -> LoadedFile {
    let size_bytes = std::fs::metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len());
    LoadedFile {
        path: path.display().to_string(),
        kind,
        size_bytes,
        source: source.into(),
    }
}

/// Aktualisiert ein bestehendes, von InfVR erzeugtes Radiance-Startskript auf den Prozessnamen
/// `InfVR` und legt den Link `root/lib64/InfVR -> ld-linux-x86-64.so.2` an (`PROC-015/AK1`).
pub fn upgrade_radiance_wrapper(program: &Path) {
    let Ok(content) = std::fs::read_to_string(program) else {
        return;
    };
    if let Some(dir) = program.parent() {
        let lib64 = dir.join("root").join("lib64");
        let loader = lib64.join("ld-linux-x86-64.so.2");
        let link = lib64.join("InfVR");
        #[cfg(unix)]
        if loader.exists() && !link.exists() {
            let _ = std::os::unix::fs::symlink("ld-linux-x86-64.so.2", &link);
        }
    }
    let Some(updated) = upgrade_radiance_wrapper_script(&content) else {
        return;
    };
    if write_atomic(program, updated.as_bytes()).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755));
        }
    }
}
