//! Schutz vor verwaisten Engine-Prozessen (PROC-008).
//!
//! Ein kleiner Wächterprozess hält das Leseende einer Pipe, deren Schreibende nur der
//! Hintergrunddienst besitzt. Endet der Dienst – auch durch SIGKILL –, schließt der Kernel
//! das Schreibende, der Wächter liest Dateiende und beendet die Prozessgruppe der Engine.
//! Beendet der Dienst die Engine selbst, entschärft er den Wächter vorher.
//!
//! Anders als `PR_SET_PDEATHSIG` hängt das nicht an einem Thread des Dienstes
//! (req/18, Abweichungen Nr. 4; PROC-008/AK3) und erfasst auch Enkelprozesse der Engine.

use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use nix::sys::signal::Signal;

use crate::process::{group_members, signal_group};

/// Byte, mit dem der Dienst den Wächter entschärft.
const DISARM: u8 = b'D';

/// Verbindung des Dienstes zu seinem Wächter.
#[derive(Debug)]
pub struct Guard {
    child: Child,
    pipe: Option<ChildStdin>,
}

impl Guard {
    /// Startet `program args…` als Wächter in eigener Sitzung. Das Programm muss
    /// [`run_guard`] ausführen.
    pub fn spawn(program: &Path, args: &[String]) -> io::Result<Guard> {
        let mut cmd = Command::new(program);
        for name in crate::process::PRIVATE_ENV {
            cmd.env_remove(name);
        }
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: nur setsid zwischen fork und exec (async-signal-sicher).
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = cmd.spawn()?;
        let pipe = child.stdin.take();
        Ok(Guard { child, pipe })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Entschärft den Wächter und wartet auf sein Ende.
    pub fn disarm(mut self) {
        if let Some(mut pipe) = self.pipe.take() {
            let _ = pipe.write_all(&[DISARM]);
        }
        let _ = self.child.wait();
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        // Ohne Entschärfen schließt das Fallenlassen die Pipe: Der Wächter beendet die Engine.
        // Den Wächter danach abholen, damit kein Zombie bleibt.
        if self.pipe.take().is_some() {
            let _ = self.child.wait();
        }
    }
}

/// Hauptschleife des Wächters: wartet auf Entschärfen oder Dateiende auf `input`.
/// Bei Dateiende ohne Entschärfen wird die Gruppe `pgid` beendet (SIGTERM, nach `grace`
/// SIGKILL), danach ein Engine-Container `(Programm der Laufzeit, Name)` entfernt.
/// Rückgabe: Exit-Code des Wächters.
pub fn run_guard(
    mut input: impl Read,
    pgid: u32,
    grace: Duration,
    container: Option<(String, String)>,
) -> i32 {
    let mut byte = [0u8; 1];
    loop {
        match input.read(&mut byte) {
            Ok(0) => break,
            Ok(_) if byte == [DISARM] => return 0,
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    kill_group_blocking(pgid, grace);
    // ENG-025/AK4: Ob die Laufzeit das Signal an den Container weitergibt, ist offen (E-009);
    // der Container wird deshalb zusätzlich entfernt.
    if let Some((program, name)) = container {
        use infvr_core::container::ContainerRuntime;
        let _ = crate::container::CliRuntime::new(&program).remove(&name);
    }
    if group_members(pgid).is_empty() { 0 } else { 1 }
}

fn kill_group_blocking(pgid: u32, grace: Duration) {
    if signal_group(pgid, Signal::SIGTERM).is_err() {
        return;
    }
    let start = Instant::now();
    while start.elapsed() < grace {
        if group_members(pgid).is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = signal_group(pgid, Signal::SIGKILL);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) && !group_members(pgid).is_empty() {
        std::thread::sleep(Duration::from_millis(25));
    }
}
