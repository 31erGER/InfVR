//! `vllm-deck-daemon` – Hintergrunddienst.
//!
//!   vllm-deck-daemon [serve] [--runtime-dir D] [--state-dir D] [--idle-timeout-ms N]
//!                            [--ring-lines N] [--config-dir D] [--cache-dir D] [--data-dir D]
//!                            [--secret-store keyring|memory|unavailable]
//!                            [--telemetry system|simulated|none]
//!                            [--set-env NAME=WERT …]
//!   vllm-deck-daemon guard --pgid N --grace-ms N     (intern: Wächterprozess, PROC-008)

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

#[cfg(unix)]
fn main() -> ExitCode {
    use deck_daemon::paths::Paths;
    use deck_daemon::server::{DaemonOptions, RunOutcome, run};
    use deck_daemon::supervisor::{DEFAULT_RING_LINES, GuardSpec};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let number = |name: &str| value(name).and_then(|v| v.parse::<u64>().ok());

    // `--set-env NAME=WERT` (mehrfach): Umgebung des Dienstes, z. B. HF_HUB_CACHE für
    // Tests mit eigenem Modell-Cache. Gesetzt, bevor weitere Fäden entstehen.
    for pair in args
        .windows(2)
        .filter(|w| w.first().map(String::as_str) == Some("--set-env"))
        .filter_map(|w| w.get(1))
    {
        if let Some((k, v)) = pair.split_once('=') {
            // SAFETY: noch einfädig; niemand liest gleichzeitig die Umgebung.
            unsafe { std::env::set_var(k, v) };
        }
    }

    if args.first().map(String::as_str) == Some("guard") {
        let (Some(pgid), Some(grace)) = (number("--pgid"), number("--grace-ms")) else {
            eprintln!("guard: --pgid und --grace-ms erforderlich");
            return ExitCode::from(2);
        };
        let Ok(pgid) = u32::try_from(pgid) else {
            return ExitCode::from(2);
        };
        let code = deck_adapters::guard::run_guard(
            std::io::stdin().lock(),
            pgid,
            Duration::from_millis(grace),
        );
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }

    let mut paths = Paths::from_env();
    if let Some(dir) = value("--runtime-dir") {
        paths.runtime_dir = PathBuf::from(dir);
    }
    if let Some(dir) = value("--state-dir") {
        paths.state_dir = PathBuf::from(dir);
    }
    let guard = std::env::current_exe().ok().map(|program| GuardSpec {
        program,
        args: vec!["guard".into()],
    });
    let mut dirs = deck_adapters::files::DataDirs::from_env();
    if let Some(dir) = value("--config-dir") {
        dirs.config = PathBuf::from(dir);
    }
    if let Some(dir) = value("--cache-dir") {
        dirs.cache = PathBuf::from(dir);
    }
    if let Some(dir) = value("--data-dir") {
        dirs.data = PathBuf::from(dir);
    }
    let opts = DaemonOptions {
        paths,
        dirs,
        idle_timeout: Duration::from_millis(number("--idle-timeout-ms").unwrap_or(30_000)),
        ring_lines: number("--ring-lines")
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(DEFAULT_RING_LINES),
        guard,
        secret_store: value("--secret-store").unwrap_or_else(|| "keyring".into()),
        telemetry: value("--telemetry").unwrap_or_else(|| "system".into()),
    };

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("Laufzeit konnte nicht gestartet werden: {e}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(run(opts)) {
        Ok(RunOutcome::Finished) => ExitCode::SUCCESS,
        Ok(RunOutcome::AlreadyRunning) => {
            eprintln!("Dienst läuft bereits");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Dienst: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("Der Hintergrunddienst ist im MVP nur unter Linux verfügbar.");
    let _ = (PathBuf::new(), Duration::ZERO);
    ExitCode::FAILURE
}
