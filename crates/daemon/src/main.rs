//! `infvr-daemon` – Hintergrunddienst. Schalter: `infvr-daemon --help`.
//!
//!   infvr-daemon [serve] [Schalter]
//!   infvr-daemon guard --pgid N --grace-ms N     (intern: Wächterprozess, PROC-008)

use std::process::ExitCode;
use std::time::Duration;

#[cfg(unix)]
const PROGRAM: infvr_daemon::cli::Program = infvr_daemon::cli::Program {
    name: "infvr-daemon",
    summary: "Hintergrunddienst von InfVR: besitzt den Engine-Prozess und dessen Ausgabe",
    usage: &["[serve] [Schalter]"],
    opts: &[
        infvr_daemon::cli::Opt {
            flag: "--idle-timeout-ms",
            arg: "N",
            env: "",
            help: "Wartezeit ohne Server und Oberfläche bis zum Beenden; Vorgabe 30000",
        },
        infvr_daemon::cli::Opt {
            flag: "--ring-lines",
            arg: "N",
            env: "",
            help: "Zeilen des Ausgabeverlaufs, bis die Einstellungen gelesen sind",
        },
        infvr_daemon::cli::Opt {
            flag: "--secret-store",
            arg: "ABLAGE",
            env: "INFVR_SECRET_STORE",
            help: "geheime Werte: keyring, environment (Container), memory, unavailable",
        },
        infvr_daemon::cli::Opt {
            flag: "--telemetry",
            arg: "QUELLE",
            env: "INFVR_TELEMETRY",
            help: "GPU-Telemetrie: system, simulated, none, file:PFAD (Werte aus einer JSON-Datei, für Tests)",
        },
        infvr_daemon::cli::Opt {
            flag: "",
            arg: "",
            env: "INFVR_SECRETS_DIR",
            help: "Ordner eingehängter Geheimnis-Dateien für die Ablage environment; Vorgabe /run/secrets",
        },
        infvr_daemon::cli::Opt {
            flag: "",
            arg: "",
            env: "INFVR_CONTAINER",
            help: "1 im Container-Image: Die Systemprüfung betrachtet zusätzlich die durchgereichten GPU-Geräte",
        },
        infvr_daemon::cli::Opt {
            flag: "--set-env",
            arg: "NAME=WERT",
            env: "",
            help: "Umgebungsvariable des Dienstes setzen; mehrfach",
        },
    ],
};

#[cfg(unix)]
fn main() -> ExitCode {
    use infvr_daemon::cli::{Args, Locations, answer};
    use infvr_daemon::server::{DaemonOptions, RunOutcome, run};
    use infvr_daemon::supervisor::{DEFAULT_RING_LINES, GuardSpec};

    let args = Args::from_env();

    // `--set-env NAME=WERT` (mehrfach): Umgebung des Dienstes, z. B. HF_HUB_CACHE für
    // Tests mit eigenem Modell-Cache. Gesetzt, bevor weitere Fäden entstehen.
    for pair in args.values("--set-env") {
        if let Some((k, v)) = pair.split_once('=') {
            // SAFETY: noch einfädig; niemand liest gleichzeitig die Umgebung.
            unsafe { std::env::set_var(k, v) };
        }
    }

    if args.0.first().map(String::as_str) == Some("guard") {
        let (Some(pgid), Some(grace)) = (args.number("--pgid"), args.number("--grace-ms")) else {
            eprintln!("guard: --pgid und --grace-ms erforderlich");
            return ExitCode::from(2);
        };
        let Ok(pgid) = u32::try_from(pgid) else {
            return ExitCode::from(2);
        };
        let code = infvr_adapters::guard::run_guard(
            std::io::stdin().lock(),
            pgid,
            Duration::from_millis(grace),
            args.value("--container-program")
                .zip(args.value("--container-name")),
        );
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    if let Some(text) = answer(&PROGRAM, &args) {
        print!("{text}");
        return ExitCode::SUCCESS;
    }

    let Locations { dirs, paths } = Locations::resolve(&args);
    let guard = std::env::current_exe().ok().map(|program| GuardSpec {
        program,
        args: vec!["guard".into()],
    });
    let opts = DaemonOptions {
        paths,
        dirs,
        idle_timeout: Duration::from_millis(args.number("--idle-timeout-ms").unwrap_or(30_000)),
        ring_lines: args
            .number("--ring-lines")
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(DEFAULT_RING_LINES),
        guard,
        secret_store: args
            .value_or_env("--secret-store", "INFVR_SECRET_STORE")
            .unwrap_or_else(|| "keyring".into()),
        telemetry: args
            .value_or_env("--telemetry", "INFVR_TELEMETRY")
            .unwrap_or_else(|| "system".into()),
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
    let _ = Duration::ZERO;
    ExitCode::FAILURE
}
