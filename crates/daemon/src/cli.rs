//! Gemeinsame Kommandozeile aller Programme des Produkts (DIST-016).
//!
//! Jedes Programm verwendet dieselben Namen für Verzeichnisse und Schalter, nennt mit
//! `--help` seine Schalter samt zugehöriger Umgebungsvariable, mit `--version` seine
//! Version und mit `--dirs` die Verzeichnisse, die es verwendet. Ein Schalter geht der
//! Variable vor, die Variable dem Programmordner (DIST-019/AK8), der Programmordner der
//! Vorgabe nach XDG.

use std::path::{Path, PathBuf};

use infvr_adapters::files::DataDirs;

use crate::paths::Paths;
use crate::protocol::VERSION;

/// Ein Schalter mit Wert (`arg`), zugehöriger Umgebungsvariable (`env`) und Erklärung.
/// Leere Angaben heißen: kein Wert bzw. keine Variable.
#[derive(Debug, Clone, Copy)]
pub struct Opt {
    pub flag: &'static str,
    pub arg: &'static str,
    pub env: &'static str,
    pub help: &'static str,
}

/// Verzeichnisse; in jedem Programm gleich (DIST-016/AK1).
pub const DIR_OPTS: &[Opt] = &[
    Opt {
        flag: "--config-dir",
        arg: "ORDNER",
        env: "INFVR_CONFIG_DIR",
        help: "Konfiguration: Templates, Engine-Register, Katalog, Einstellungen",
    },
    Opt {
        flag: "--data-dir",
        arg: "ORDNER",
        env: "INFVR_DATA_DIR",
        help: "Daten: über die App installierte Engines, Rezepte",
    },
    Opt {
        flag: "--cache-dir",
        arg: "ORDNER",
        env: "INFVR_CACHE_DIR",
        help: "Zwischenspeicher: Parameter-Schemata, Angaben zu Modellen",
    },
    Opt {
        flag: "--state-dir",
        arg: "ORDNER",
        env: "INFVR_STATE_DIR",
        help: "Zustand: Sitzungsprotokolle, Absturzbericht",
    },
    Opt {
        flag: "--runtime-dir",
        arg: "ORDNER",
        env: "INFVR_RUNTIME_DIR",
        help: "Laufzeit: Socket und Sperre des Dienstes (nur für den Benutzer)",
    },
];

/// Auskunft; in jedem Programm gleich (DIST-016/AK2).
pub const INFO_OPTS: &[Opt] = &[
    Opt {
        flag: "--dirs",
        arg: "",
        env: "",
        help: "verwendete Verzeichnisse nennen und enden",
    },
    Opt {
        flag: "--help",
        arg: "",
        env: "",
        help: "diese Hilfe",
    },
    Opt {
        flag: "--version",
        arg: "",
        env: "",
        help: "Version nennen und enden",
    },
];

/// Beschreibung eines Programms für `--help` und `--version`.
#[derive(Debug, Clone, Copy)]
pub struct Program {
    pub name: &'static str,
    pub summary: &'static str,
    /// Aufrufzeilen ohne den Programmnamen
    pub usage: &'static [&'static str],
    /// eigene Schalter des Programms; Verzeichnisse und Auskunft kommen hinzu
    pub opts: &'static [Opt],
}

impl Program {
    pub fn version(&self) -> String {
        format!("{} {VERSION}", self.name)
    }

    pub fn help(&self) -> String {
        let mut out = format!("{} – {}\n\nAufruf:\n", self.version(), self.summary);
        for line in self.usage {
            out.push_str(&format!("  {} {line}\n", self.name));
        }
        let mut section = |title: &str, opts: &[Opt]| {
            if opts.is_empty() {
                return;
            }
            out.push_str(&format!("\n{title}:\n"));
            for o in opts {
                let left = if o.flag.is_empty() {
                    "(nur Variable)".to_string()
                } else if o.arg.is_empty() {
                    o.flag.to_string()
                } else {
                    format!("{} {}", o.flag, o.arg)
                };
                let env = if o.env.is_empty() {
                    String::new()
                } else {
                    format!(" [Variable: {}]", o.env)
                };
                out.push_str(&format!("  {left:<28} {}{env}\n", o.help));
            }
        };
        section("Schalter", self.opts);
        section("Verzeichnisse", DIR_OPTS);
        section("Auskunft", INFO_OPTS);
        out.push_str("\nEin Schalter geht der Variable vor, die Variable der Vorgabe.\n");
        out
    }
}

/// Argumente eines Programms.
#[derive(Debug, Clone, Default)]
pub struct Args(pub Vec<String>);

impl Args {
    pub fn from_env() -> Args {
        Args(std::env::args().skip(1).collect())
    }

    /// Erstes Argument, das weder Schalter noch Wert eines der Schalter `with_value` ist:
    /// der Befehl, z. B. `check`.
    pub fn command(&self, with_value: &[Opt]) -> Option<&str> {
        let mut it = self.0.iter();
        while let Some(arg) = it.next() {
            if !arg.starts_with('-') {
                return Some(arg);
            }
            if with_value.iter().any(|o| o.flag == arg) {
                it.next();
            }
        }
        None
    }

    pub fn has(&self, flag: &str) -> bool {
        self.0.iter().any(|a| a == flag)
    }

    /// Wert eines Schalters (`--name wert`).
    pub fn value(&self, flag: &str) -> Option<String> {
        self.0
            .iter()
            .position(|a| a == flag)
            .and_then(|i| self.0.get(i + 1))
            .cloned()
    }

    /// Alle Werte eines mehrfach angebbaren Schalters.
    pub fn values(&self, flag: &str) -> Vec<String> {
        self.0
            .windows(2)
            .filter(|w| w.first().map(String::as_str) == Some(flag))
            .filter_map(|w| w.get(1).cloned())
            .collect()
    }

    /// Wert des Schalters, sonst der Variable; leere Werte gelten als nicht gesetzt.
    pub fn value_or_env(&self, flag: &str, env: &str) -> Option<String> {
        self.value(flag)
            .or_else(|| std::env::var(env).ok())
            .filter(|v| !v.is_empty())
    }

    pub fn number(&self, flag: &str) -> Option<u64> {
        self.value(flag).and_then(|v| v.parse().ok())
    }
}

/// Alle Verzeichnisse eines Programms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locations {
    pub dirs: DataDirs,
    pub paths: Paths,
}

/// Ordner neben dem Programm (DIST-019/AK8, E-032): Variable, Verzeichnis darunter.
pub const PROGRAM_FOLDERS: [(&str, &str); 4] = [
    ("INFVR_CONFIG_DIR", "konfiguration"),
    ("INFVR_DATA_DIR", "daten"),
    ("INFVR_CACHE_DIR", "zwischenspeicher"),
    ("INFVR_STATE_DIR", "protokolle"),
];

impl Locations {
    /// Aus der Umgebung, überschrieben von den Schaltern (DIST-016/AK1); liegt neben dem
    /// Programm ein Ordner `daten/`, gelten die Ordner dort (DIST-019/AK8).
    pub fn resolve(args: &Args) -> Locations {
        let exe = std::env::current_exe().ok();
        Locations::resolve_in(args, exe.as_deref().and_then(Path::parent))
    }

    /// Wie [`Locations::resolve`], mit dem Ordner des Programms als Angabe.
    pub fn resolve_in(args: &Args, program_dir: Option<&Path>) -> Locations {
        let mut dirs = DataDirs::from_env();
        let mut paths = Paths::from_env();
        if let Some(base) = program_dir.filter(|d| d.join("daten").is_dir()) {
            for (var, name) in PROGRAM_FOLDERS {
                if std::env::var_os(var).is_some_and(|v| !v.is_empty()) {
                    continue;
                }
                let target = match var {
                    "INFVR_CONFIG_DIR" => &mut dirs.config,
                    "INFVR_DATA_DIR" => &mut dirs.data,
                    "INFVR_CACHE_DIR" => &mut dirs.cache,
                    _ => &mut paths.state_dir,
                };
                *target = base.join(name);
            }
        }
        let apply = |flag: &str, target: &mut PathBuf| {
            if let Some(dir) = args.value(flag).filter(|v| !v.is_empty()) {
                *target = PathBuf::from(dir);
            }
        };
        apply("--config-dir", &mut dirs.config);
        apply("--data-dir", &mut dirs.data);
        apply("--cache-dir", &mut dirs.cache);
        apply("--state-dir", &mut paths.state_dir);
        apply("--runtime-dir", &mut paths.runtime_dir);
        Locations { dirs, paths }
    }

    /// Schalter, mit denen ein neu gestarteter Dienst dieselben Verzeichnisse verwendet wie
    /// das aufrufende Programm (DIST-016/AK1).
    pub fn dir_args(&self) -> Vec<String> {
        [
            ("--config-dir", &self.dirs.config),
            ("--data-dir", &self.dirs.data),
            ("--cache-dir", &self.dirs.cache),
            ("--state-dir", &self.paths.state_dir),
            ("--runtime-dir", &self.paths.runtime_dir),
        ]
        .into_iter()
        .flat_map(|(flag, dir)| [flag.to_string(), dir.display().to_string()])
        .collect()
    }

    /// Ausgabe von `--dirs`: je Zeile Variable und Verzeichnis.
    pub fn describe(&self) -> String {
        [
            ("INFVR_CONFIG_DIR", &self.dirs.config),
            ("INFVR_DATA_DIR", &self.dirs.data),
            ("INFVR_CACHE_DIR", &self.dirs.cache),
            ("INFVR_STATE_DIR", &self.paths.state_dir),
            ("INFVR_RUNTIME_DIR", &self.paths.runtime_dir),
        ]
        .iter()
        .map(|(name, dir)| format!("{name}={}\n", dir.display()))
        .collect()
    }
}

/// Beantwortet `--help`, `--version` und `--dirs`. Liefert den auszugebenden Text, wenn
/// das Programm danach enden soll.
pub fn answer(program: &Program, args: &Args) -> Option<String> {
    if args.has("--help") || args.has("-h") {
        Some(program.help())
    } else if args.has("--version") || args.has("-V") {
        Some(format!("{}\n", program.version()))
    } else if args.has("--dirs") {
        Some(Locations::resolve(args).describe())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    const PROGRAM: Program = Program {
        name: "infvr-test",
        summary: "Probe",
        usage: &["[Schalter]"],
        opts: &[Opt {
            flag: "--listen",
            arg: "ADRESSE",
            env: "INFVR_LISTEN",
            help: "Adresse",
        }],
    };

    fn args(list: &[&str]) -> Args {
        Args(list.iter().map(|s| s.to_string()).collect())
    }

    /// DIST-016/AK2: `--help` nennt die Schalter samt Variable, `--version` die Version.
    #[test]
    fn dist_016_ak2_hilfe_und_version() {
        let help = answer(&PROGRAM, &args(&["--help"])).unwrap();
        assert!(help.contains("--listen ADRESSE"));
        assert!(help.contains("[Variable: INFVR_LISTEN]"));
        for o in DIR_OPTS {
            assert!(help.contains(o.flag) && help.contains(o.env), "{}", o.flag);
        }
        assert_eq!(
            answer(&PROGRAM, &args(&["--version"])).unwrap(),
            format!("infvr-test {VERSION}\n")
        );
        assert!(answer(&PROGRAM, &args(&["serve"])).is_none());
    }

    /// DIST-016/AK1: Ein Schalter geht der Umgebung vor; die Namen sind überall dieselben.
    #[test]
    fn dist_016_ak1_schalter_vor_umgebung() {
        let loc = Locations::resolve(&args(&[
            "--config-dir",
            "/a/config",
            "--data-dir",
            "/a/data",
            "--cache-dir",
            "/a/cache",
            "--state-dir",
            "/a/state",
            "--runtime-dir",
            "/a/run",
        ]));
        assert_eq!(loc.dirs.config, PathBuf::from("/a/config"));
        assert_eq!(loc.dirs.data, PathBuf::from("/a/data"));
        assert_eq!(loc.dirs.cache, PathBuf::from("/a/cache"));
        assert_eq!(loc.paths.state_dir, PathBuf::from("/a/state"));
        assert_eq!(loc.paths.runtime_dir, PathBuf::from("/a/run"));
        let text = loc.describe();
        assert!(text.contains("INFVR_CONFIG_DIR=/a/config\n"));
        assert!(text.contains("INFVR_RUNTIME_DIR=/a/run\n"));
    }

    #[test]
    fn mehrfache_schalter() {
        let a = args(&["--allow-host", "a:1", "--x", "--allow-host", "b:2"]);
        assert_eq!(a.values("--allow-host"), vec!["a:1", "b:2"]);
        assert_eq!(a.number("--x"), None);
    }
}
