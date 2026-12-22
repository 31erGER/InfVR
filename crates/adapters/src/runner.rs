//! Wo die Aufrufe eines Adapters laufen (ENG-027/AK4): Befehl und Auswertung sind für beide
//! Laufzeiten dieselben, nur die Ausführung unterscheidet sich – lokal als Programm, im
//! Container in einem kurzlebigen Container ohne Geräte und ohne Netz (ENG-027/AK1).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use crate::run::{Captured, RunError, run_capture};

/// Ausführung der Aufrufe eines Adapters.
pub trait Runner: Sync {
    /// Programm der Engine (lokal) bzw. Startprogramm des Images (Container) mit `args`
    fn engine(
        &self,
        args: &[&str],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Captured, RunError>;
    /// Anderes Programm in der Umgebung der Engine, etwa ihr Python-Interpreter; im Container
    /// über `--entrypoint`
    fn tool(
        &self,
        program: &str,
        args: &[&str],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Captured, RunError>;
    /// Programm der Engine auf dem Rechner; `None` im Container
    fn local_program(&self) -> Option<&Path>;
    /// Bezeichnung für Meldungen: Programm oder Image
    fn describe(&self) -> String;
}

/// Lokal installierte Engine.
#[derive(Debug, Clone, Copy)]
pub struct Local<'a>(pub &'a Path);

impl Runner for Local<'_> {
    fn engine(
        &self,
        args: &[&str],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Captured, RunError> {
        run_capture(self.0, args, env, timeout)
    }

    fn tool(
        &self,
        program: &str,
        args: &[&str],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Captured, RunError> {
        run_capture(Path::new(program), args, env, timeout)
    }

    fn local_program(&self) -> Option<&Path> {
        Some(self.0)
    }

    fn describe(&self) -> String {
        self.0.display().to_string()
    }
}

/// Engine in einem Image: jeder Aufruf in einem kurzlebigen Container (ENG-027/AK1).
#[derive(Debug, Clone)]
pub struct InImage {
    /// Kommandozeilenprogramm der Laufzeit
    pub program: String,
    /// Image, möglichst über die Kennung seines Inhalts (ENG-028/AK4)
    pub image: String,
    /// Startprogramm, falls nicht das des Images
    pub entrypoint: Option<String>,
    /// Name des Images mit Marke, für Meldungen und Erkennung
    pub label: String,
    /// gewählter Endpunkt der Laufzeit (Docker-Kontext); `None`: der aktive (ENG-033/AK5)
    pub context: Option<String>,
}

impl InImage {
    fn run(
        &self,
        entrypoint: Option<&str>,
        args: &[&str],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Captured, RunError> {
        let names: Vec<String> = env.keys().cloned().collect();
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let mut all = infvr_core::container::capture_args(&self.image, entrypoint, &names, &args);
        if let Some(c) = &self.context {
            all.splice(0..0, ["--context".to_string(), c.clone()]);
        }
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        // Werte der Umgebung nur für das Laufzeitprogramm, nie als Argument (FLAG-011)
        let out = run_capture(Path::new(&self.program), &all, env, timeout)?;
        if !out.success() && infvr_core::container::missing_image(&out.stderr) {
            return Err(RunError::Io {
                program: self.image.clone(),
                source: std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!(
                        "das Image {} ist bei der Container-Laufzeit nicht vorhanden – zuerst unter „Engines“ oder „Modelle“ laden; von selbst lädt InfVR nichts",
                        if self.label.is_empty() {
                            &self.image
                        } else {
                            &self.label
                        }
                    ),
                ),
            });
        }
        Ok(out)
    }
}

impl Runner for InImage {
    fn engine(
        &self,
        args: &[&str],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Captured, RunError> {
        self.run(self.entrypoint.as_deref(), args, env, timeout)
    }

    fn tool(
        &self,
        program: &str,
        args: &[&str],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Captured, RunError> {
        self.run(Some(program), args, env, timeout)
    }

    fn local_program(&self) -> Option<&Path> {
        None
    }

    fn describe(&self) -> String {
        format!(
            "Image {}",
            if self.label.is_empty() {
                &self.image
            } else {
                &self.label
            }
        )
    }
}
