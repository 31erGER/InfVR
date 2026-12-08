//! Ausführen der Schritte eines Bezugs oder einer Aktualisierung (ENG-014/AK3, AK7).
//!
//! Jeder Schritt läuft ohne Shell in einem eigenen Pseudo-Terminal, damit Fortschritts-
//! anzeigen wie im Terminal erscheinen; die Ausgabe geht über den Supervisor an alle
//! Oberflächen und überlebt deren Schließen. Ein Abbruch beendet die Prozessgruppe des
//! laufenden Schritts.

use std::time::Duration;

use infvr_adapters::process::{signal_group, spawn_in_pty};
use infvr_core::cmdline::CommandSpec;
use infvr_core::recipe::InstallPlan;
use nix::sys::signal::Signal;
use tokio::sync::watch;

use crate::protocol::{JobState, JobView};
use crate::supervisor::Supervisor;

/// Wie lange ein Schritt nach SIGTERM Zeit hat, bevor SIGKILL folgt.
const CANCEL_GRACE: Duration = Duration::from_secs(5);

/// Ergebnis der Schritte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepsOutcome {
    Done,
    /// mit Schritt und Ursache (ENG-014/AK7)
    Failed(String),
    Cancelled,
}

fn banner(sup: &Supervisor, text: &str) {
    sup.job_output(format!("\r\n\x1b[1;36m{text}\x1b[0m\r\n").as_bytes());
}

/// Führt die Schritte nacheinander aus; `cancel` bricht ab.
pub async fn run_steps(
    sup: &Supervisor,
    view: &mut JobView,
    plan: &InstallPlan,
    cancel: &mut watch::Receiver<bool>,
) -> StepsOutcome {
    let count = u32::try_from(plan.steps.len()).unwrap_or(u32::MAX);
    for (i, step) in plan.steps.iter().enumerate() {
        let number = u32::try_from(i + 1).unwrap_or(u32::MAX);
        view.state = JobState::Running {
            step: number,
            step_count: count,
            step_title: step.title.clone(),
        };
        sup.job_update(view.clone());
        banner(sup, &format!("▶ Schritt {number}/{count}: {}", step.title));
        sup.job_output(format!("$ {}\r\n", step.line).as_bytes());

        let spec = CommandSpec {
            env: step.env.clone(),
            program: step.program.clone(),
            args: step.args.clone(),
            segments: Vec::new(),
        };
        let mut process = match spawn_in_pty(&spec) {
            Ok(p) => p,
            Err(e) => {
                return StepsOutcome::Failed(format!(
                    "Schritt {number} „{}“ ließ sich nicht starten: {e}",
                    step.title
                ));
            }
        };
        let pgid = process.pid;
        let exit = loop {
            tokio::select! {
                chunk = process.output.recv() => match chunk {
                    Some(bytes) => sup.job_output(&bytes),
                    None => break (&mut process.exit).await.ok(),
                },
                exit = &mut process.exit => {
                    // Restliche Ausgabe übernehmen
                    while let Ok(bytes) = process.output.try_recv() {
                        sup.job_output(&bytes);
                    }
                    break exit.ok();
                }
                changed = cancel.changed() => {
                    if changed.is_ok() && *cancel.borrow() {
                        let _ = signal_group(pgid, Signal::SIGTERM);
                        if tokio::time::timeout(CANCEL_GRACE, &mut process.exit).await.is_err() {
                            let _ = signal_group(pgid, Signal::SIGKILL);
                        }
                        banner(sup, "■ abgebrochen");
                        return StepsOutcome::Cancelled;
                    }
                }
            }
        };
        match exit {
            Some(info) if info.code == Some(0) => {}
            Some(info) => {
                let cause = match (info.code, info.signal) {
                    (Some(code), _) => format!("Exit-Code {code}"),
                    (None, Some(sig)) => format!("Signal {sig}"),
                    _ => "unbekanntem Ende".into(),
                };
                banner(sup, &format!("✗ Schritt {number} endete mit {cause}"));
                return StepsOutcome::Failed(format!(
                    "Schritt {number} „{}“ endete mit {cause}",
                    step.title
                ));
            }
            None => {
                return StepsOutcome::Failed(format!(
                    "Schritt {number} „{}“: Ende nicht feststellbar",
                    step.title
                ));
            }
        }
    }
    banner(sup, "✓ alle Schritte ausgeführt");
    StepsOutcome::Done
}
