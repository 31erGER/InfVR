//! Terminal für Installationsbefehle (START-008, E-033).
//!
//! Auf ausdrücklichen Klick öffnet InfVR ein Terminal auf dem Bildschirm des Rechners, das den
//! im Rezept hinterlegten Befehl zeigt und ausführt; ein Passwort gibt der Benutzer dort selbst
//! ein. Welche Terminals es gibt und wie sie aufgerufen werden, steht in `terminals.toml`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::syscheck::SystemEnv;

/// Mitgelieferte Liste der Terminals (AK7).
pub const TERMINALS_TOML: &str = include_str!("../assets/terminals.toml");

/// Was das Terminal ausführt: Befehl zeigen, ausführen, Ergebnis nennen, auf eine Taste
/// warten (AK3). `$1` ist der Befehl.
pub const SCRIPT: &str = r#"printf '\033]0;InfVR: Installation\007'
printf 'InfVR führt aus:\n\n    %s\n\n' "$1"
bash -c "$1"
code=$?
echo
if [ "$code" -eq 0 ]; then
    echo "Fertig."
else
    echo "Fehlgeschlagen (Exit-Code $code)."
fi
printf 'Drücke eine beliebige Taste, um das Terminal zu schließen'
read -r -n 1 -s
echo
"#;

#[derive(Debug, Deserialize)]
struct TerminalsFile {
    terminals: Vec<TerminalSpec>,
}

/// Ein Eintrag der Liste.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TerminalSpec {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub source: String,
    #[serde(default)]
    pub checked: bool,
}

/// Bekannte Terminals in der Reihenfolge der Suche.
pub fn known() -> Vec<TerminalSpec> {
    toml::from_str::<TerminalsFile>(TERMINALS_TOML)
        .map(|f| f.terminals)
        .unwrap_or_default()
}

/// Umgebung für die Suche, in Tests nachgebildet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalEnv {
    /// `WAYLAND_DISPLAY` oder `DISPLAY`, wenn gesetzt
    pub display: Option<String>,
    /// `INFVR_TERMINAL`
    pub program: Option<String>,
    /// Suchpfad (`PATH`)
    pub path: String,
}

impl TerminalEnv {
    pub fn detect() -> TerminalEnv {
        let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
        TerminalEnv {
            display: var("WAYLAND_DISPLAY").or_else(|| var("DISPLAY")),
            program: var("INFVR_TERMINAL"),
            path: var("PATH").unwrap_or_default(),
        }
    }
}

/// Gefundenes Terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terminal {
    /// Name für Meldungen
    pub name: String,
    pub program: PathBuf,
    /// Argumente vor dem Befehl
    pub args: Vec<String>,
}

/// Das Terminal, in dem Installationsbefehle laufen, oder der Grund, warum es keines gibt
/// (AK5).
pub fn find(env: &SystemEnv) -> Result<Terminal, String> {
    if env.container {
        return Err("InfVR läuft im Container; den Befehl auf dem Rechner ausführen".into());
    }
    let t = &env.terminal;
    if t.display.is_none() {
        return Err(
            "kein Bildschirm erreichbar (DISPLAY und WAYLAND_DISPLAY nicht gesetzt); den Befehl selbst in einem Terminal ausführen"
                .into(),
        );
    }
    if let Some(program) = &t.program {
        return lookup(program, &t.path)
            .map(|path| Terminal {
                name: program.clone(),
                program: path,
                args: vec!["-e".into()],
            })
            .ok_or_else(|| format!("INFVR_TERMINAL: {program} nicht gefunden"));
    }
    known()
        .into_iter()
        .find_map(|spec| {
            lookup(&spec.program, &t.path).map(|path| Terminal {
                name: spec.program.clone(),
                program: path,
                args: spec.args.clone(),
            })
        })
        .ok_or_else(|| {
            "kein bekanntes Terminal gefunden; INFVR_TERMINAL setzen oder den Befehl selbst ausführen"
                .into()
        })
}

fn lookup(program: &str, path: &str) -> Option<PathBuf> {
    if program.contains('/') {
        let p = PathBuf::from(program);
        return p.is_file().then_some(p);
    }
    path.split(':')
        .filter(|d| !d.is_empty())
        .map(|d| Path::new(d).join(program))
        .find(|p| p.is_file())
}

/// Argumente für das Terminal (AK3).
pub fn argv(t: &Terminal, command: &str) -> Vec<String> {
    let mut args = t.args.clone();
    args.extend([
        "bash".into(),
        "-c".into(),
        SCRIPT.into(),
        "infvr-installation".into(),
        command.into(),
    ]);
    args
}

/// Öffnet das Terminal in einer eigenen Prozessgruppe, ohne auf sein Ende zu warten; ein
/// Strang räumt den beendeten Prozess ab.
pub fn open(t: &Terminal, command: &str) -> std::io::Result<()> {
    let mut cmd = Command::new(&t.program);
    cmd.args(argv(t, command))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn env(dir: &Path, display: Option<&str>) -> SystemEnv {
        let mut e = SystemEnv::detect();
        e.container = false;
        e.terminal = TerminalEnv {
            display: display.map(str::to_string),
            program: None,
            path: dir.display().to_string(),
        };
        e
    }

    /// START-008/AK7: Die Liste ist lesbar, jeder Eintrag nennt seine Quelle; gesucht wird
    /// in ihrer Reihenfolge im Suchpfad.
    #[test]
    fn start_008_ak7_terminals_aus_datendatei() {
        let list = known();
        assert!(list.len() >= 5);
        assert_eq!(list[0].program, "x-terminal-emulator");
        assert!(list.iter().all(|t| !t.source.is_empty()));

        let dir = std::env::temp_dir().join(format!("infvr-terminal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("konsole"), "").unwrap();
        std::fs::write(dir.join("xterm"), "").unwrap();
        let found = find(&env(&dir, Some(":0"))).unwrap();
        assert_eq!(found.name, "konsole");
        assert_eq!(found.args, ["-e"]);
        let args = argv(&found, "sudo apt install cmake");
        assert_eq!(args[..4], ["-e", "bash", "-c", SCRIPT]);
        assert_eq!(args[5], "sudo apt install cmake");
        assert!(SCRIPT.contains("Drücke eine beliebige Taste, um das Terminal zu schließen"));

        // INFVR_TERMINAL geht vor
        let mut e = env(&dir, Some(":0"));
        e.terminal.program = Some("xterm".into());
        assert_eq!(find(&e).unwrap().name, "xterm");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// START-008/AK5: im Container, ohne Bildschirm oder ohne Terminal kein Knopf, mit Grund.
    #[test]
    fn start_008_ak5_gruende_ohne_terminal() {
        let empty = std::env::temp_dir().join(format!("infvr-leer-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        assert!(
            find(&env(&empty, None))
                .unwrap_err()
                .contains("kein Bildschirm")
        );
        assert!(
            find(&env(&empty, Some(":0")))
                .unwrap_err()
                .contains("kein bekanntes Terminal")
        );
        let mut e = env(&empty, Some(":0"));
        e.container = true;
        assert!(find(&e).unwrap_err().contains("Container"));
        let _ = std::fs::remove_dir_all(&empty);
    }
}
