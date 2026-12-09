//! `infvr-ctl` – schlanker Client des Dienstes für Entwicklung und Tests.
//! Bis zur Oberfläche (Phase 2) zugleich die einfachste Art, den Dienst zu bedienen.
//!
//! Befehle und Schalter: `infvr-ctl --help`.

use std::process::ExitCode;

#[cfg(unix)]
fn main() -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(unix::run(std::env::args().skip(1).collect())) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("FEHLER: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("Der Dienst ist im MVP nur unter Linux verfügbar.");
    ExitCode::FAILURE
}

#[cfg(unix)]
mod unix {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::time::Duration;

    use infvr_core::cmdline::{CommandSpec, Segment, SegmentKind};
    use infvr_core::syscheck::SystemReport;
    use infvr_daemon::cli::{Args, DIR_OPTS, Locations, Opt, Program, answer};
    use infvr_daemon::client::{Client, ClientError};
    use infvr_daemon::protocol::LaunchRequest;

    fn daemon_program() -> PathBuf {
        if let Some(p) = std::env::var_os("INFVR_DAEMON") {
            return p.into();
        }
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|d| d.join("infvr-daemon")))
            .unwrap_or_else(|| "infvr-daemon".into())
    }

    fn print(value: &impl serde::Serialize) {
        println!("{}", serde_json::to_string(value).unwrap_or_default());
    }

    const PROGRAM: Program = Program {
        name: "infvr-ctl",
        summary: "Befehle an den Hintergrunddienst von InfVR",
        usage: &[
            "[Schalter] status                   Stand als JSON",
            "[Schalter] check                    Systemprüfung als Text (START-005)",
            "[Schalter] attach                   Stand und danach alle Ereignisse als JSON-Zeilen",
            "[Schalter] hold                     verbunden bleiben wie eine Oberfläche",
            "[Schalter] start [--health URL] [--endpoint URL] [--grace-ms N] [--env K=V]… -- PROGRAMM ARG…",
            "[Schalter] stop | ack",
            "[Schalter] call METHODE [JSON|-]    beliebige Methode aufrufen (- liest JSON von der Eingabe)",
        ],
        opts: &[Opt {
            flag: "",
            arg: "",
            env: "INFVR_DAEMON",
            help: "Dienstprogramm, das bei Bedarf gestartet wird; Vorgabe infvr-daemon neben diesem Programm",
        }],
    };

    /// Führt den Befehl aus und liefert den Exit-Code.
    pub async fn run(mut args: Vec<String>) -> Result<u8, ClientError> {
        // Schalter stehen vor dem Befehl; dahinter können Argumente der Engine folgen.
        let split = {
            let mut i = 0;
            while let Some(a) = args.get(i) {
                if !a.starts_with('-') {
                    break;
                }
                let takes_value = DIR_OPTS.iter().any(|o| o.flag == a);
                i += if takes_value { 2 } else { 1 };
            }
            i.min(args.len())
        };
        let rest = args.split_off(split);
        let leading = Args(args);
        let mut args = rest;
        if let Some(text) = answer(&PROGRAM, &leading) {
            print!("{text}");
            return Ok(0);
        }
        let locations = Locations::resolve(&leading);
        let command = if args.is_empty() {
            String::new()
        } else {
            args.remove(0)
        };
        // Ein bei Bedarf gestarteter Dienst verwendet dieselben Verzeichnisse (DIST-016/AK1).
        let mut client = Client::connect_or_spawn_with(
            &locations.paths,
            &daemon_program(),
            &locations.dir_args(),
        )
        .await?;

        match command.as_str() {
            "status" => print(&client.status().await?),
            "check" => {
                // START-005/AK4: derselbe Bericht wie in der Oberfläche.
                let report: SystemReport =
                    client.call("system.check", serde_json::Value::Null).await?;
                print!("{}", report.text);
                return Ok(u8::from(report.has_errors()));
            }
            "attach" | "hold" => {
                let snapshot = client.attach().await?;
                if command == "attach" {
                    print(&snapshot);
                }
                loop {
                    if let Some(event) = client.next_event(Duration::from_secs(3600)).await {
                        if command == "attach" {
                            print(&event);
                        }
                    }
                }
            }
            "start" => {
                let req = parse_start(&args).ok_or_else(|| {
                    ClientError::Protocol(
                        "start [--health URL] [--endpoint URL] [--grace-ms N] [--env K=V]… -- PROGRAMM ARG…".into(),
                    )
                })?;
                print(&client.start(&req).await?);
            }
            "call" => {
                let method = args
                    .first()
                    .ok_or_else(|| ClientError::Protocol("call METHODE [JSON|-]".into()))?;
                let text = match args.get(1).map(String::as_str) {
                    None => "null".to_string(),
                    Some("-") => std::io::read_to_string(std::io::stdin())?,
                    Some(text) => text.to_string(),
                };
                let params: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|e| ClientError::Protocol(format!("Parameter sind kein JSON: {e}")))?;
                print(&client.call::<serde_json::Value>(method, params).await?);
            }
            "stop" => print(&client.stop().await?),
            "ack" => print(&client.acknowledge().await?),
            other => {
                return Err(ClientError::Protocol(format!(
                    "unbekannter Befehl {other:?} (status, check, attach, hold, start, stop, ack, call)"
                )));
            }
        }
        Ok(0)
    }

    fn parse_start(args: &[String]) -> Option<LaunchRequest> {
        let split = args.iter().position(|a| a == "--")?;
        let (opts, rest) = args.split_at(split);
        let mut words = rest.iter().skip(1).cloned();
        let program = words.next()?;
        let argv: Vec<String> = words.collect();

        let mut health = "http://127.0.0.1:8000/health".to_string();
        let mut endpoint = None;
        let mut grace = 10_000u64;
        let mut env = BTreeMap::new();
        let mut it = opts.iter();
        while let Some(o) = it.next() {
            match o.as_str() {
                "--health" => health = it.next()?.clone(),
                "--endpoint" => endpoint = Some(it.next()?.clone()),
                "--grace-ms" => grace = it.next()?.parse().ok()?,
                "--env" => {
                    let (k, v) = it.next()?.split_once('=')?;
                    env.insert(k.to_string(), v.to_string());
                }
                _ => return None,
            }
        }
        let endpoint = endpoint.unwrap_or_else(|| {
            health
                .strip_suffix("/health")
                .unwrap_or(&health)
                .to_string()
        });

        let mut segments: Vec<Segment> = env
            .iter()
            .map(|(k, v)| Segment {
                kind: SegmentKind::Env,
                text: format!("{k}={v}"),
            })
            .collect();
        segments.push(Segment {
            kind: SegmentKind::Program,
            text: program.clone(),
        });
        segments.extend(argv.iter().map(|a| Segment {
            kind: SegmentKind::Raw,
            text: a.clone(),
        }));
        Some(LaunchRequest {
            command: CommandSpec {
                env,
                program,
                args: argv,
                segments,
            },
            health_url: health,
            endpoint_url: endpoint,
            stop_grace_ms: grace,
            label: String::new(),
            config_file: None,
            settings: None,
            preset_id: None,
            session_log: None,
            precheck: None,
            display: None,
            mask: vec![],
            banner: None,
        })
    }
}
