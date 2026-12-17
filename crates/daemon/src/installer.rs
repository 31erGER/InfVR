//! Ausführen der Schritte eines Bezugs oder einer Aktualisierung (ENG-014/AK3, AK7).
//!
//! Jeder Schritt läuft ohne Shell in einem eigenen Pseudo-Terminal, damit Fortschritts-
//! anzeigen wie im Terminal erscheinen; die Ausgabe geht über den Supervisor an alle
//! Oberflächen und überlebt deren Schließen. Ein Abbruch beendet die Prozessgruppe des
//! laufenden Schritts.

use std::time::Duration;

use infvr_adapters::process::{signal_group, spawn_in_pty};
use infvr_core::cmdline::CommandSpec;
use infvr_core::output::strip_ansi;
use infvr_core::recipe::InstallPlan;
use nix::sys::signal::Signal;
use tokio::sync::watch;

use crate::protocol::{JobState, JobView};
use crate::supervisor::Supervisor;

/// Wie lange nach dem Ende eines Schritts auf seine letzte Ausgabe gewartet wird.
pub(crate) const DRAIN: Duration = Duration::from_secs(1);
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

/// Befehl für die Ausgabe. Ein mehrzeiliges Skript steht im Rezept; in voller Länge verdeckte
/// es die Ausgabe, um die es hier geht.
fn shown(line: &str) -> String {
    match line.lines().count() {
        0 | 1 => line.to_string(),
        n => format!("Skript aus dem Rezept ({n} Zeilen, dort einsehbar)"),
    }
}

/// Letzte nicht leere Zeile der Ausgabe eines Schritts, für die Meldung eines Fehlers
/// (ENG-014/AK7). Gehalten wird nur das Ende der Ausgabe.
#[derive(Default)]
struct LastLine(Vec<u8>);

impl LastLine {
    const KEPT: usize = 4096;
    const SHOWN: usize = 300;

    fn feed(&mut self, chunk: &[u8]) {
        self.0.extend_from_slice(chunk);
        let excess = self.0.len().saturating_sub(Self::KEPT);
        self.0.drain(..excess);
    }

    fn get(&self) -> Option<String> {
        let text = String::from_utf8_lossy(&self.0);
        text.lines()
            .rev()
            .map(|l| strip_ansi(l).trim().to_string())
            .find(|l| !l.is_empty())
            .map(|l| l.chars().take(Self::SHOWN).collect())
    }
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
        sup.job_output(format!("$ {}\r\n", shown(&step.line)).as_bytes());
        let mut last = LastLine::default();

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
                    Some(bytes) => {
                        last.feed(&bytes);
                        sup.job_output(&bytes);
                    }
                    None => break (&mut process.exit).await.ok(),
                },
                exit = &mut process.exit => {
                    // Restliche Ausgabe übernehmen: Das Ende kann vor den letzten Zeilen
                    // eintreffen, und gerade die nennen den Grund. Begrenzt, weil ein
                    // zurückgelassener Kindprozess das Terminal offen halten kann.
                    let until = tokio::time::Instant::now() + DRAIN;
                    while let Ok(Some(bytes)) =
                        tokio::time::timeout_at(until, process.output.recv()).await
                    {
                        last.feed(&bytes);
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
                let detail = last.get().map(|l| format!(": {l}")).unwrap_or_default();
                return StepsOutcome::Failed(format!(
                    "Schritt {number} „{}“ endete mit {cause}{detail}",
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

#[cfg(test)]
mod tests {
    use super::{LastLine, shown};

    /// ENG-014/AK7: Die Meldung nennt die letzte Zeile mit Inhalt, ohne Farben und ohne die
    /// überschriebenen Stände einer Fortschrittsanzeige.
    #[test]
    fn eng_014_ak7_letzte_zeile() {
        let mut l = LastLine::default();
        assert_eq!(l.get(), None);
        l.feed(b"erste\r\n#  10%\r## 20%\r\n\x1b[31mkein Platz");
        l.feed(b" mehr\x1b[0m\r\n\r\n");
        assert_eq!(l.get().as_deref(), Some("kein Platz mehr"));
        l.feed(&[b'x'; 10_000]);
        assert_eq!(l.get().map(|t| t.len()), Some(LastLine::SHOWN));
    }

    #[test]
    fn skript_verdeckt_die_ausgabe_nicht() {
        assert_eq!(shown("uv venv /x"), "uv venv /x");
        assert_eq!(
            shown("sh -c 'a\nb\n'"),
            "Skript aus dem Rezept (3 Zeilen, dort einsehbar)"
        );
    }
}
