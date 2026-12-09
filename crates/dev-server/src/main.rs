//! `infvr-dev` – Entwicklungsserver (DEV-001). Schalter: `infvr-dev --help`.
//!
//! Ohne `--listen` nur Loopback (DEV-001/AK2). Im Container wird ausdrücklich `0.0.0.0`
//! angegeben und der Port nur an die Loopback-Adresse des Rechners veröffentlicht. Die
//! Oberfläche läuft daneben in Vite; deren Adresse wird mit `--allow-host` erlaubt
//! (DIST-015/AK1).

use std::process::ExitCode;

#[cfg(unix)]
fn main() -> ExitCode {
    use infvr_daemon::cli::Program;
    use infvr_daemon::protocol::RunMode;
    use infvr_dev_server::program::{OPTS, Setup, run};

    run(Setup {
        program: Program {
            name: "infvr-dev",
            summary: "Entwicklungsserver von InfVR: Dienst über HTTP und WebSocket",
            usage: &["[Schalter]"],
            opts: OPTS,
        },
        mode: RunMode::Dev,
        assets: &[],
    })
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("Der Entwicklungsserver ist im MVP nur unter Linux nachgewiesen (DEV-001/AK3).");
    ExitCode::FAILURE
}
