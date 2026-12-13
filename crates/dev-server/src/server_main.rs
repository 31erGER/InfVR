//! `infvr-server` – Server-Modus (DIST-012): ein Programm ohne Fenster, das
//! Hintergrunddienst und Oberfläche über einen Port bereitstellt. Die Oberfläche ist
//! eingebaut; zum Start sind weder Quellcode noch ein Build noch Node nötig.
//! Schalter: `infvr-server --help`.

use std::process::ExitCode;

#[cfg(unix)]
mod assets {
    use infvr_dev_server::ui::Asset;
    // Erzeugt von build.rs aus frontend/dist (bzw. INFVR_UI_DIST).
    include!(concat!(env!("OUT_DIR"), "/ui_assets.rs"));
}

#[cfg(unix)]
fn main() -> ExitCode {
    use infvr_daemon::cli::Program;
    use infvr_daemon::protocol::RunMode;
    use infvr_dev_server::program::{OPTS, Setup, run};

    run(Setup {
        program: Program {
            name: "infvr-server",
            summary: "InfVR im Server-Modus: Dienst und Oberfläche über einen Port, Bedienung im Browser",
            usage: &[
                "[Schalter]",
                "dienst einrichten [Schalter]",
                "dienst entfernen",
            ],
            opts: OPTS,
        },
        mode: RunMode::Server,
        assets: assets::ASSETS,
    })
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("Der Server-Modus läuft vorerst nur unter Linux.");
    ExitCode::FAILURE
}
