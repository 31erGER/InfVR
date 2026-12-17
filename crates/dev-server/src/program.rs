//! Gemeinsamer Programmablauf von `infvr-server` (Server-Modus, DIST-012) und
//! `infvr-dev` (Entwicklungsmodus, DEV-001). Beide unterscheiden sich nur in der Herkunft
//! der Oberfläche und der gemeldeten Betriebsart (DIST-012/AK6).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use infvr_daemon::app::{App, SERVER_UNIT, server_unit, server_unit_path};
use infvr_daemon::cli::{Args, Locations, Opt, Program, answer};
use infvr_daemon::protocol::RunMode;
use infvr_daemon::server::LocalChannel;
use infvr_daemon::supervisor::{GuardSpec, Supervisor, SupervisorConfig};
use tokio::signal::unix::{SignalKind, signal};

use crate::access::{AccessPolicy, bind_warning};
use crate::protokoll::{self, Protokoll};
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
        help: "GPU-Telemetrie: system, simulated, none, file:PFAD (Werte aus einer JSON-Datei, für Tests)",
    },
    Opt {
        flag: "",
        arg: "",
        env: "INFVR_SECRETS_DIR",
        help: "Ordner eingehängter Geheimnis-Dateien für die Ablage environment; Vorgabe /run/secrets",
    },
    Opt {
        flag: "--ausgabe",
        arg: "",
        env: "INFVR_AUSGABE",
        help: "Ausgabe der Engine und der Schritte einer Installation zusätzlich im Terminal (Variable: 1)",
    },
    Opt {
        flag: "",
        arg: "",
        env: "INFVR_TERMINAL",
        help: "Terminal für Installationsbefehle der Systemprüfung, aufgerufen wie x-terminal-emulator -e",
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
        args.value("--container-program")
            .zip(args.value("--container-name")),
    );
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// `systemctl --user …`; `Err` mit dem Grund.
fn systemctl(args: &[&str]) -> Result<(), String> {
    match std::process::Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .status()
    {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!(
            "systemctl --user {} endete mit {s}",
            args.join(" ")
        )),
        Err(e) => Err(format!("systemctl nicht ausführbar: {e}")),
    }
}

/// `dienst einrichten [Schalter]` und `dienst entfernen` (DIST-019/AK3): ein Dienst des
/// Benutzers, der mit der Anmeldung startet, ohne Administratorrechte und nur auf diesen
/// Befehl hin.
fn service(name: &str, raw: &[String]) -> ExitCode {
    let env = |k: &str| std::env::var(k).ok();
    let Some(path) = server_unit_path(&env) else {
        eprintln!("{name}: kein Konfigurationsverzeichnis des Benutzers (HOME, XDG_CONFIG_HOME)");
        return ExitCode::FAILURE;
    };
    match raw.get(1).map(String::as_str) {
        Some("einrichten") => {
            let exe = match std::env::current_exe() {
                Ok(exe) => exe,
                Err(e) => {
                    eprintln!("{name}: eigener Pfad unbekannt: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let text = server_unit(&exe, raw.get(2..).unwrap_or_default());
            let written = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, text));
            if let Err(e) = written {
                eprintln!("{name}: {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
            println!("Dienstdatei angelegt: {}", path.display());
            let enabled = systemctl(&["daemon-reload"])
                .and_then(|()| systemctl(&["enable", "--now", SERVER_UNIT]));
            match enabled {
                Ok(()) => {
                    println!(
                        "Benutzerdienst {SERVER_UNIT} eingeschaltet: Er startet jetzt und mit jeder Anmeldung. Entfernen mit „{name} dienst entfernen“."
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!(
                        "{name}: {e}. Die Dienstdatei liegt bereit; einschalten mit „systemctl --user enable --now {SERVER_UNIT}“."
                    );
                    ExitCode::FAILURE
                }
            }
        }
        Some("entfernen") => {
            let disabled = systemctl(&["disable", "--now", SERVER_UNIT]);
            let existed = match std::fs::remove_file(&path) {
                Ok(()) => true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                Err(e) => {
                    eprintln!("{name}: {}: {e}", path.display());
                    return ExitCode::FAILURE;
                }
            };
            let _ = systemctl(&["daemon-reload"]);
            match (existed, disabled) {
                (true, _) => {
                    println!(
                        "Benutzerdienst {SERVER_UNIT} entfernt ({}).",
                        path.display()
                    );
                    ExitCode::SUCCESS
                }
                (false, Ok(())) => {
                    println!(
                        "Benutzerdienst {SERVER_UNIT} ausgeschaltet; eine Dienstdatei gab es nicht."
                    );
                    ExitCode::SUCCESS
                }
                (false, Err(_)) => {
                    println!("Kein Benutzerdienst {SERVER_UNIT} eingerichtet.");
                    ExitCode::SUCCESS
                }
            }
        }
        _ => {
            eprintln!("Aufruf: {name} dienst einrichten [Schalter] | {name} dienst entfernen");
            ExitCode::from(2)
        }
    }
}

/// Sperre der Instanz je Datenverzeichnis (DIST-019/AK5); die Datei nennt die Adresse.
enum Instance {
    Own(nix::fcntl::Flock<std::fs::File>, PathBuf),
    /// es läuft schon eine; ihre Adresse, leer während sie startet
    Running(String),
}

/// DIST-019/AK7: belegte Adresse mit Ursachen und Abhilfe statt nur des Fehlers des
/// Betriebssystems.
fn busy_address(e: std::io::Error, listen: std::net::SocketAddr) -> std::io::Error {
    if e.kind() != std::io::ErrorKind::AddrInUse {
        return e;
    }
    let port = listen.port();
    std::io::Error::new(
        e.kind(),
        format!(
            "Adresse {listen} ist belegt ({e}).
             Wahrscheinliche Ursachen:
             - InfVR läuft schon im Container (Container-Weg; startet mit `restart: unless-stopped`              nach jedem Neustart wieder): `docker compose ls -a`, dann              `docker compose -p <Projekt> down`
             - ein anderes Programm nutzt den Port: `ss -ltnp | grep :{port}`
             Oder einen anderen Port wählen: --listen 127.0.0.1:<Port> (bzw. INFVR_LISTEN)"
        ),
    )
}

fn lock_instance(data: &std::path::Path) -> std::io::Result<Instance> {
    std::fs::create_dir_all(data)?;
    let path = data.join("infvr-server.lock");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;
    match nix::fcntl::Flock::lock(file, nix::fcntl::FlockArg::LockExclusiveNonblock) {
        Ok(lock) => Ok(Instance::Own(lock, path)),
        Err((_, nix::errno::Errno::EWOULDBLOCK)) => Ok(Instance::Running(
            std::fs::read_to_string(&path)
                .unwrap_or_default()
                .trim()
                .to_string(),
        )),
        Err((_, e)) => Err(std::io::Error::from(e)),
    }
}

/// Startet das Programm und kehrt zurück, wenn es beendet wird.
pub fn run(setup: Setup) -> ExitCode {
    let args = Args::from_env();
    if args.0.first().map(String::as_str) == Some("guard") {
        return guard(&args);
    }
    if setup.mode == RunMode::Server && args.0.first().map(String::as_str) == Some("dienst") {
        return service(setup.program.name, &args.0);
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
    // DIST-019/AK5: keine zweite Instanz mit demselben Datenverzeichnis
    let (_instance, lock_path) = match lock_instance(&locations.dirs.data) {
        Ok(Instance::Own(file, path)) => (file, path),
        Ok(Instance::Running(address)) => {
            let dir = locations.dirs.data.display();
            if address.is_empty() {
                println!("{name} startet bereits mit dem Datenverzeichnis {dir}.");
            } else {
                println!("{name} läuft bereits mit dem Datenverzeichnis {dir}: {address}");
            }
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!(
                "{name}: Sperre im Datenverzeichnis {}: {e}",
                locations.dirs.data.display()
            );
            return ExitCode::FAILURE;
        }
    };

    // DIST-021/AK7: Ausgabe von Engine und Bezug nur auf Wunsch
    let ausgabe = args.has("--ausgabe") || std::env::var("INFVR_AUSGABE").is_ok_and(|v| v == "1");
    let data_dir = locations.dirs.data.clone();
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

        // DIST-021: Protokoll im Terminal auf eigenem Strang (AK8), vor dem Modell-Endpunkt,
        // damit auch dessen erster Stand erscheint
        let (start, events) = supervisor.attach();
        let sup = supervisor.clone();
        let _ = std::thread::Builder::new()
            .name("protokoll".into())
            .spawn(move || {
                protokoll::lauschen(
                    events,
                    Protokoll::new(ausgabe, &start.state),
                    move || sup.run_info(),
                    protokoll::schreibe,
                );
            });

        // ENG-025/AK4: verbliebene Engine-Container entfernen, bevor Befehle angenommen werden
        app.remove_container_leftovers().await;
        // GW-001/AK2: Der Modell-Endpunkt lauscht an derselben Adresse wie die Oberfläche;
        // im Container veröffentlicht die Compose-Datei ihn nur an 127.0.0.1 (DIST-013/AK3).
        app.set_gateway_host(config.listen.ip());
        app.set_gateway_access(config.names.clone(), config.key.clone());
        app.apply_gateway().await;
        let listener = tokio::net::TcpListener::bind(config.listen)
            .await
            .map_err(|e| busy_address(e, config.listen))?;
        // DIST-021/AK2: Version, Adresse, Datenverzeichnis
        protokoll::schreibe(&(
            "server",
            format!(
                "{name} {} lauscht auf http://{}",
                env!("CARGO_PKG_VERSION"),
                config.listen
            ),
        ));
        // DIST-019/AK5: ein zweiter Start nennt diese Adresse
        let _ = std::fs::write(&lock_path, format!("http://{}\n", config.listen));
        protokoll::schreibe(&("server", format!("Daten in {}", data_dir.display())));
        protokoll::schreibe(&("server", config.policy.describe()));
        if let Some(warning) = &config.warning {
            protokoll::schreibe(&("server", warning.clone()));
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
        let reason = tokio::select! {
            served = async { axum::serve(listener, router).await } => {
                served?;
                "Oberfläche beendet"
            }
            _ = sigterm.recv() => "SIGTERM",
            _ = sigint.recv() => "Strg+C",
            () = app.retired() => "abgelöst durch einen anderen Dienst",
        };
        // Ein laufender Server der Engine endet mit dem Programm (PROC-008).
        let engine = supervisor.has_process();
        let _ = supervisor.stop().await;
        local.abort();
        // DIST-021/AK2: Anlass und ob ein Engine-Server beendet wurde
        protokoll::schreibe(&(
            "server",
            if engine {
                format!("beendet ({reason}); Engine-Server beendet")
            } else {
                format!("beendet ({reason})")
            },
        ));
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
