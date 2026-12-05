//! Startpunkt der Desktop-Anwendung `vllm-deck`.

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    deck_app::run()
}

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("vllm-deck läuft vorerst nur unter Linux (DIST-007 folgt später).");
    std::process::ExitCode::FAILURE
}
