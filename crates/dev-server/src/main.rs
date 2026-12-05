//! `vllm-deck-dev` – Entwicklungsserver.
//!
//!   vllm-deck-dev [--listen 127.0.0.1:8787] [--static frontend/dist]
//!                 [--config-dir D] [--cache-dir D] [--data-dir D] [--runtime-dir D] [--state-dir D]
//!
//! Ohne `--listen` nur Loopback (DEV-001/AK2). Im Container wird ausdrücklich `0.0.0.0`
//! angegeben und der Port nur an die Loopback-Adresse des Wirts veröffentlicht.

use std::path::PathBuf;
use std::process::ExitCode;

#[cfg(unix)]
fn main() -> ExitCode {
    use deck_adapters::files::DataDirs;
    use deck_daemon::app::App;
    use deck_daemon::paths::Paths;
    use deck_daemon::supervisor::{GuardSpec, Supervisor, SupervisorConfig};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let addr = match deck_dev_server::listen_addr(value("--listen").as_deref()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let mut dirs = DataDirs::from_env();
    let mut paths = Paths::from_env();
    if let Some(d) = value("--config-dir") {
        dirs.config = d.into();
    }
    if let Some(d) = value("--cache-dir") {
        dirs.cache = d.into();
    }
    if let Some(d) = value("--data-dir") {
        dirs.data = d.into();
    }
    if let Some(d) = value("--runtime-dir") {
        paths.runtime_dir = d.into();
    }
    if let Some(d) = value("--state-dir") {
        paths.state_dir = d.into();
    }
    // Wächter gegen verwaiste Engines: das Dienstprogramm neben diesem (PROC-008).
    let guard = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("vllm-deck-daemon")))
        .filter(|p| p.is_file())
        .map(|program| GuardSpec {
            program,
            args: vec!["guard".into()],
        });
    let supervisor = Supervisor::new(SupervisorConfig {
        guard,
        crash_report: Some(paths.crash_report()),
        ..SupervisorConfig::default()
    });
    let secrets = value("--secret-store")
        .and_then(|s| deck_adapters::secrets::store_by_name(&s))
        .unwrap_or_else(|| Box::new(deck_adapters::secrets::KeyringStore));
    let app = App::with_secrets(dirs, paths, supervisor.clone(), secrets);
    if let Some(source) =
        value("--telemetry").and_then(|t| deck_adapters::telemetry::source_by_name(&t))
    {
        app.set_telemetry_source(source);
    }
    let router = deck_dev_server::router(app, value("--static").map(PathBuf::from));

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("Laufzeit: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(addr).await?;
        eprintln!("vllm-deck-dev lauscht auf http://{addr}");
        let shutdown = async {
            let _ = tokio::signal::ctrl_c().await;
        };
        axum::serve(listener, router)
            .with_graceful_shutdown(shutdown)
            .await?;
        // Ein laufender Server wird mit dem Entwicklungsserver beendet.
        let _ = supervisor.stop().await;
        Ok::<(), std::io::Error>(())
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("vllm-deck-dev: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("Der Entwicklungsserver ist im MVP nur unter Linux nachgewiesen (DEV-001/AK3).");
    let _ = PathBuf::new();
    ExitCode::FAILURE
}
