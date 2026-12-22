//! Container-Laufzeit über ihr Kommandozeilenprogramm (ENG-025, E-009; Spec v1.10 §2.2):
//! jedes Argument einzeln, ohne Shell. Gesprochen wird nie mit dem Socket der Laufzeit.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use infvr_core::container::{ContainerRuntime, ImageInfo, parse_image_inspect};

use crate::run::{Captured, run_capture};

const SHORT: Duration = Duration::from_secs(20);

/// Laufzeit über ihr Kommandozeilenprogramm, etwa `docker` oder `podman`.
#[derive(Debug, Clone)]
pub struct CliRuntime {
    pub program: String,
    /// zusätzliche Umgebung der Aufrufe
    pub env: BTreeMap<String, String>,
}

impl CliRuntime {
    pub fn new(program: &str) -> Self {
        CliRuntime {
            program: program.to_string(),
            env: BTreeMap::new(),
        }
    }

    fn call(&self, args: &[&str], timeout: Duration) -> Result<Captured, String> {
        run_capture(Path::new(&self.program), args, &self.env, timeout).map_err(|e| e.to_string())
    }

    fn checked(&self, args: &[&str], timeout: Duration) -> Result<Captured, String> {
        let out = self.call(args, timeout)?;
        if out.success() {
            Ok(out)
        } else {
            Err(format!(
                "{} {} endete mit Exit-Code {:?}: {}",
                self.program,
                args.first().copied().unwrap_or_default(),
                out.code,
                out.last_line()
            ))
        }
    }
}

impl CliRuntime {
    /// Präfix der Aufrufe an den gewählten Endpunkt (Docker-Kontext) (ENG-033/AK5)
    fn ctx_args(context: Option<&str>) -> Vec<String> {
        context.map_or_else(Vec::new, |c| vec!["--context".to_string(), c.to_string()])
    }

    /// Name des aktiven Kontexts der Laufzeit (`docker context show`); bei Laufzeiten
    /// ohne Kontexte oder ohne Antwort: `None` (ENG-033/AK1)
    pub fn active_context(&self) -> Option<String> {
        self.call(&["context", "show"], SHORT)
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

impl ContainerRuntime for CliRuntime {
    fn version(&self) -> Result<String, String> {
        let out = self
            .checked(&["version", "--format", "{{.Server.Version}}"], SHORT)
            .map_err(|e| format!("Container-Laufzeit {} nicht erreichbar: {e}", self.program))?;
        let v = out.stdout.trim().to_string();
        if v.is_empty() {
            return Err(format!(
                "Container-Laufzeit {} nennt keine Version",
                self.program
            ));
        }
        Ok(v)
    }

    fn operating_system(&self) -> Option<String> {
        self.checked(&["info", "--format", "{{.OperatingSystem}}"], SHORT)
            .ok()
            .map(|o| o.stdout.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn root_dir(&self) -> Option<String> {
        self.checked(&["info", "--format", "{{.DockerRootDir}}"], SHORT)
            .ok()
            .map(|o| o.stdout.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn image(&self, image: &str) -> Result<Option<ImageInfo>, String> {
        self.image_in(None, image)
    }

    fn image_in(&self, context: Option<&str>, image: &str) -> Result<Option<ImageInfo>, String> {
        let mut args = Self::ctx_args(context);
        args.extend([
            "image".to_string(),
            "inspect".to_string(),
            image.to_string(),
        ]);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.call(&refs, SHORT)?;
        if out.success() {
            return parse_image_inspect(&out.stdout)
                .map(Some)
                .map_err(|e| format!("Ausgabe von image inspect nicht lesbar: {e}"));
        }
        if infvr_core::container::missing_image(&out.stderr) {
            return Ok(None);
        }
        Err(format!(
            "{} image inspect endete mit Exit-Code {:?}: {}",
            self.program,
            out.code,
            out.last_line()
        ))
    }

    fn stop(&self, name: &str, grace_s: u64) -> Result<(), String> {
        self.stop_in(None, name, grace_s)
    }

    fn stop_in(&self, context: Option<&str>, name: &str, grace_s: u64) -> Result<(), String> {
        let secs = grace_s.to_string();
        let mut args = Self::ctx_args(context);
        args.extend(["stop".to_string(), "-t".to_string(), secs, name.to_string()]);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.checked(&refs, Duration::from_secs(grace_s + 30))
            .map(|_| ())
    }

    fn remove(&self, name: &str) -> Result<bool, String> {
        self.remove_in(None, name)
    }

    fn remove_in(&self, context: Option<&str>, name: &str) -> Result<bool, String> {
        let mut args = Self::ctx_args(context);
        args.extend(["rm".to_string(), "-f".to_string(), name.to_string()]);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.call(&refs, SHORT)?;
        if out.success() {
            return Ok(true);
        }
        if out
            .stderr
            .to_ascii_lowercase()
            .contains("no such container")
        {
            return Ok(false);
        }
        Err(format!(
            "{} rm endete mit Exit-Code {:?}: {}",
            self.program,
            out.code,
            out.last_line()
        ))
    }

    fn list(&self, label: &str) -> Result<Vec<String>, String> {
        self.list_in(None, label)
    }

    fn list_in(&self, context: Option<&str>, label: &str) -> Result<Vec<String>, String> {
        let filter = format!("label={label}");
        let mut args = Self::ctx_args(context);
        args.extend([
            "ps".to_string(),
            "-aq".to_string(),
            "--filter".to_string(),
            filter,
        ]);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.checked(&refs, SHORT)?;
        Ok(out
            .stdout
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect())
    }

    fn remove_image(&self, image: &str) -> Result<(), String> {
        self.checked(&["image", "rm", image], SHORT).map(|_| ())
    }
}
