//! Gemeinsamer Programmablauf von `infvr-server` (Server-Modus, DIST-012) und
//! `infvr-dev` (Entwicklungsmodus, DEV-001). Beide unterscheiden sich nur in der Herkunft
//! der Oberfläche und der gemeldeten Betriebsart (DIST-012/AK6).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use infvr_daemon::app::App;
use infvr_daemon::cli::{Args, Locations, Opt, Program, answer};
use infvr_daemon::protocol::RunMode;
use infvr_daemon::server::LocalChannel;
use infvr_daemon::supervisor::{GuardSpec, Supervisor, SupervisorConfig};
use tokio::signal::unix::{SignalKind, signal};

use crate::access::{AccessPolicy, bind_warning};
use crate::ui::{Asset, Ui};
use crate::{listen_addr, serve_router};

/// Schalter beider Programme.
pub const OPTS: &[Opt] = &[
    Opt {
        flag: "--listen",
        arg: "ADRESSE:PORT",
        env: "INFVR_LISTEN",
        help: "Adresse zum Lauschen; Vorgabe 127.0.0.1:8787 (nur der eigene Rechner)",
    },
    Opt {
        flag: "--allow-host",
        arg: "NAME:PORT",
        env: "INFVR_ERLAUBTE_NAMEN",
        help: "weiterer erlaubter Name für Host und Origin; mehrfach, in der Variable mit Komma",
    },
    Opt {
        flag: "",
        arg: "",
        env: "INFVR_ZUGANG",
        help: "Zugangsschlüssel; ist er gesetzt, verlangt jede Anfrage ihn",
    },
    Opt {
        flag: "",
        arg: "",
        env: "INFVR_VEROEFFENTLICHT_AN",
        help: "Adresse des Rechners, an die der Container den Port veröffentlicht (setzt die Compose-Datei)",
    },
    Opt {
        flag: "--static",
        arg: "ORDNER",
        env: "",
        help: "Oberfläche aus diesem Ordner statt der eingebauten",
    },
    Opt {
        flag: "--secret-store",
        arg: "ABLAGE",
        env: "INFVR_SECRET_STORE",
        help: "geheime Werte: keyring, environment (Container), memory, unavailable",
    },
    Opt {
        flag: "--telemetry",
        arg: "QUELLE",
        env: "INFVR_TELEMETRY",
        help: "GPU-Telemetrie: system, simulated, none",
    },
    Opt {
        flag: "",
        arg: "",
        env: "INFVR_SECRETS_DIR",
        help: "Ordner eingehängter Geheimnis-Dateien für die Ablage environment; Vorgabe /run/secrets",
    },
    Opt {
        flag: "",
        arg: "",
        env: "INFVR_CONTAINER",
        help: "1 im Container-Image: Die Systemprüfung betrachtet zusätzlich die durchgereichten GPU-Geräte",
    },
];

/// Was die beiden Programme unterscheidet.
#[derive(Debug, Clone, Copy)]
pub struct Setup {
    pub program: Program,
    pub mode: RunMode,
    /// eingebaute Oberfläche; leer im Entwicklungsmodus
    pub assets: &'static [Asset],
}

struct Config {
    listen: SocketAddr,
    policy: AccessPolicy,
    /// erlaubte Namen und Schlüssel, auch für den Modell-Endpunkt (GW-015/AK1, AK4)
    names: Vec<String>,
    key: Option<String>,
    warning: Option<String>,
    ui: Ui,
}

fn config(setup: &Setup, args: &Args) -> Result<Config, String> {
    let listen = listen_addr(args.value_or_env("--listen", "INFVR_LISTEN").as_deref())?;
    let mut names = args.values("--allow-host");
    if let Ok(list) = std::env::var("INFVR_ERLAUBTE_NAMEN") {
        names.extend(list.split(',').map(str::to_string));
    }
    let key = std::env::var("INFVR_ZUGANG").ok().filter(|k| !k.is_empty());
    let published = std::env::var("INFVR_VEROEFFENTLICHT_AN").ok();
    let warning = bind_warning(listen, key.is_some(), published.as_deref());
    let ui = match args.value("--static") {
        Some(dir) => Ui::Dir(PathBuf::from(dir)),
        None if setup.mode == RunMode::Dev => Ui::None,
        None => Ui::Embedded(setup.assets),
    };
    Ok(Config {
        listen,
        policy: AccessPolicy::new(listen.port(), &names, key.clone()),
        names,
        key,
        warning,
        ui,
    })
}

/// Wächterprozess gegen verwaiste Engines (PROC-008); intern vom Programm selbst gestartet.
fn guard(args: &Args) -> ExitCode {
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
    );
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// Startet das Programm und kehrt zurück, wenn es beendet wird.
pub fn run(setup: Setup) -> ExitCode {
    let args = Args::from_env();
    if args.0.first().map(String::as_str) == Some("guard") {
        return guard(&args);
    }
    if let Some(text) = answer(&setup.program, &args) {
        print!("{text}");
        return ExitCode::SUCCESS;
    }
    let name = setup.program.name;
    let config = match config(&setup, &args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{name}: {e}");
            return ExitCode::from(2);
        }
    };
    let locations = Locations::resolve(&args);

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("{name}: Laufzeit: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(async move {
        // Derselbe lokale Kanal wie beim Hintergrunddienst: eine Instanz je Benutzer, und
        // `infvr-ctl` erreicht das Programm (z. B. für die Systemprüfung im Container).
        let Some(channel) = LocalChannel::open(&locations.paths)? else {
            return Err(std::io::Error::other(format!(
                "es läuft bereits ein Dienst mit dem Laufzeitverzeichnis {}",
                locations.paths.runtime_dir.display()
            )));
        };
        let guard = std::env::current_exe().ok().map(|program| GuardSpec {
            program,
            args: vec!["guard".into()],
        });
        let supervisor = Supervisor::new(SupervisorConfig {
            guard,
            crash_report: Some(locations.paths.crash_report()),
            ..SupervisorConfig::default()
        });
        let secrets = args
            .value_or_env("--secret-store", "INFVR_SECRET_STORE")
            .and_then(|s| infvr_adapters::secrets::store_by_name(&s))
            .unwrap_or_else(|| Box::new(infvr_adapters::secrets::KeyringStore));
        let app = App::with_secrets(
            locations.dirs.clone(),
            locations.paths.clone(),
            supervisor.clone(),
            secrets,
        );
        app.set_mode(setup.mode);
        if let Some(source) = args
            .value_or_env("--telemetry", "INFVR_TELEMETRY")
            .and_then(|t| infvr_adapters::telemetry::source_by_name(&t))
        {
            app.set_telemetry_source(source);
        }

        // GW-001/AK2: Der Modell-Endpunkt lauscht an derselben Adresse wie die Oberfläche;
        // im Container veröffentlicht die Compose-Datei ihn nur an 127.0.0.1 (DIST-013/AK3).
        app.set_gateway_host(config.listen.ip());
        app.set_gateway_access(config.names.clone(), config.key.clone());
        app.apply_gateway().await;
        let listener = tokio::net::TcpListener::bind(config.listen).await?;
        eprintln!("{name} lauscht auf http://{}", config.listen);
        eprintln!("{name}: {}", config.policy.describe());
        if let Some(warning) = &config.warning {
            eprintln!("{warning}");
        }
        let router = serve_router(app.clone(), config.ui, config.policy);

        let local = tokio::spawn({
            let app = app.clone();
            async move { channel.serve(app).await }
        });
        let mut sigterm = signal(SignalKind::terminate())?;
        let mut sigint = signal(SignalKind::interrupt())?;
        // Kein Warten auf offene Verbindungen: Der Kanal der Terminalausgabe bliebe sonst
        // bestehen und hielte das Programm am Leben.
        tokio::select! {
            served = async { axum::serve(listener, router).await } => served?,
            _ = sigterm.recv() => {}
            _ = sigint.recv() => {}
            () = app.retired() => {}
        }
        // Ein laufender Server der Engine endet mit dem Programm (PROC-008).
        let _ = supervisor.stop().await;
        local.abort();
        Ok::<(), std::io::Error>(())
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{name}: {e}");
            ExitCode::FAILURE
        }
    }
}
