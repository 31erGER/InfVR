//! Freigabe des GPU-Speichers vor dem nächsten Start (PROC-014, Spec v1.9 §6).
//!
//! Läuft als Schritt des Supervisors unmittelbar vor dem Start eines Engine-Prozesses, im
//! Zustand „prüft“: Gab es in dieser Laufzeit des Dienstes schon einen Server, wartet er, bis
//! jede GPU höchstens die Grundlast vor dessen Start zuzüglich Toleranz belegt; danach merkt
//! er sich die Grundlast für den nächsten Wechsel.

use std::time::{Duration, Instant};

use infvr_core::app_settings::{AppSettings, ReleaseTimeout};
use infvr_core::gpu_release::{
    Check, GpuMem, check, freed_line, readings, timeout_message, unknown_line, waiting_line,
};
use infvr_core::state::StateKind;

use super::{App, blocking};

/// Takt der Abfrage während des Wartens (Spec v1.9 §6, RES-003/AK3)
const POLL: Duration = Duration::from_millis(250);

impl App {
    /// Belegter Speicher je GPU, frisch abgefragt, mit den Hinweisen der Quelle.
    async fn gpu_memory(&self) -> (Vec<GpuMem>, Vec<String>) {
        let app = self.clone();
        blocking(move || {
            let t = app.telemetry_now();
            Ok((readings(&t.gpus), t.notes))
        })
        .await
        .unwrap_or_default()
    }

    /// Schritt vor dem Start (PROC-014): warten, dann die Grundlast merken. `Err` verhindert
    /// den Start mit der Meldung (AK3).
    pub(super) async fn gpu_release(&self) -> Result<(), String> {
        let settings = self.settings();
        // AK4: nur, wenn in dieser Laufzeit schon ein Server gestartet war; der ist jetzt
        // beendet, denn es läuft höchstens einer
        let baseline = self.inner.gpu_baseline.lock().ok().and_then(|b| b.clone());
        if let Some(base) = baseline {
            self.wait_for_release(&base, &settings).await?;
        }
        // AK2: Grundlast unmittelbar vor dem Start
        let (now, _) = self.gpu_memory().await;
        if let Ok(mut b) = self.inner.gpu_baseline.lock() {
            *b = Some(now);
        }
        Ok(())
    }

    async fn wait_for_release(&self, base: &[GpuMem], s: &AppSettings) -> Result<(), String> {
        let began = Instant::now();
        let wait = Duration::from_secs(s.gpu_release_wait_s);
        let mut announced = false;
        loop {
            let (now, notes) = self.gpu_memory().await;
            let waited = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
            match check(base, &now, s.gpu_release_tolerance_mib) {
                Check::Unknown => {
                    // AK5: nichts blockieren
                    self.supervisor().announce(unknown_line(&notes));
                    return Ok(());
                }
                Check::Free(levels) => {
                    // AK6: Dauer und Werte
                    self.supervisor()
                        .announce_routine(freed_line(waited, &levels));
                    return Ok(());
                }
                Check::Busy(levels) => {
                    if !announced {
                        self.supervisor()
                            .announce_routine(waiting_line(&levels, s.gpu_release_wait_s));
                        announced = true;
                    }
                    if began.elapsed() >= wait {
                        // AK3
                        let start = s.gpu_release_on_timeout == ReleaseTimeout::Start;
                        let message = timeout_message(&levels, s.gpu_release_wait_s, start);
                        if start {
                            self.supervisor().announce(message);
                            return Ok(());
                        }
                        return Err(message);
                    }
                }
            }
            tokio::time::sleep(POLL).await;
            if self.supervisor().state().kind() != StateKind::Inspecting {
                // abgebrochen; der Supervisor startet dann nicht
                return Ok(());
            }
        }
    }
}
