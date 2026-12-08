//! Startpunkt der Desktop-Anwendung `infvr`.

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    infvr_app::run()
}

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("infvr läuft vorerst nur unter Linux (DIST-007 folgt später).");
    std::process::ExitCode::FAILURE
}
