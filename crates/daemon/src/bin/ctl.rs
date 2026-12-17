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
            "[Schalter] check                    Systemprüfung als Text",
            "[Schalter] attach                   Stand und danach alle Ereignisse als JSON-Zeilen",
            "[Schalter] hold                     verbunden bleiben wie eine Oberfläche",
            "[Schalter] start [--health URL] [--endpoint URL] [--grace-ms N] [--env K=V]… -- PROGRAMM ARG…",
            "[Schalter] stop | ack",
            "[Schalter] call METHODE [JSON|-]    beliebige Methode aufrufen (- liest JSON von der Eingabe)",
            "[Schalter] ziel [PRESET|keins] [--starten]",
            "                                    Ziel des festen Modellnamens zeigen oder setzen (Name oder Kennung)",
            "[Schalter] empfehlungen             Empfehlungsliste mit Zustand, Pfad und freiem Platz",
            "[Schalter] laden EINTRAG [--ja]     Eintrag laden; ohne --ja nur Quelle, Größe und Ziel",
            "[Schalter] laden --stand | --abbrechen AUFTRAG",
            "                                    Aufträge mit Fortschritt zeigen oder einen abbrechen",
            "[Schalter] vorlagen                 Vorlagen der Standard-Templates mit Quelle und Prüfstand",
            "[Schalter] vorlage VORLAGE --installation ID [--eintrag E] [--karte cardN] [--name NAME]",
            "                                    eigenes Template aus einer Vorlage anlegen",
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
            "ziel" => {
                // GW-016/AK1 (Spec v1.9 §2.5)
                let start = args.iter().any(|a| a == "--starten");
                let chosen: Vec<&String> = args.iter().filter(|a| *a != "--starten").collect();
                let target = match chosen.as_slice() {
                    [] if !start => {
                        print(
                            &client
                                .call::<serde_json::Value>(
                                    "gateway.target",
                                    serde_json::Value::Null,
                                )
                                .await?,
                        );
                        return Ok(0);
                    }
                    [] => return Err(ClientError::Protocol("ziel PRESET --starten".into())),
                    [word] if word.as_str() == "keins" => serde_json::Value::Null,
                    [word] => serde_json::Value::String(preset_id(&mut client, word).await?),
                    _ => {
                        return Err(ClientError::Protocol(
                            "ziel [PRESET|keins] [--starten]".into(),
                        ));
                    }
                };
                let params = serde_json::json!({"preset_id": target, "start": start});
                print(
                    &client
                        .call::<serde_json::Value>("gateway.set_target", params)
                        .await?,
                );
            }
            "empfehlungen" => print(
                &client
                    .call::<serde_json::Value>("recommendations.list", serde_json::Value::Null)
                    .await?,
            ),
            "laden" => {
                // Spec v1.10 §8.4
                let (method, params) = match args
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .as_slice()
                {
                    ["--stand"] => ("downloads.list", serde_json::Value::Null),
                    ["--abbrechen", id] => ("downloads.cancel", serde_json::json!({ "id": id })),
                    [entry] if !entry.starts_with('-') => (
                        "downloads.start",
                        serde_json::json!({ "entry": entry, "confirm": false }),
                    ),
                    [entry, "--ja"] | ["--ja", entry] => (
                        "downloads.start",
                        serde_json::json!({ "entry": entry, "confirm": true }),
                    ),
                    _ => {
                        return Err(ClientError::Protocol(
                            "laden EINTRAG [--ja] | laden --stand | laden --abbrechen AUFTRAG"
                                .into(),
                        ));
                    }
                };
                let answer: serde_json::Value = client.call(method, params).await?;
                print(&answer);
                if answer.get("confirm").is_some() {
                    eprintln!("Nichts geladen. Mit --ja wird der Auftrag angelegt.");
                }
            }
            "vorlagen" => print(
                &client
                    .call::<serde_json::Value>("templates.list", serde_json::Value::Null)
                    .await?,
            ),
            "vorlage" => {
                let usage = || {
                    ClientError::Protocol(
                        "vorlage VORLAGE --installation ID [--eintrag E] [--karte cardN] [--name NAME]".into(),
                    )
                };
                let mut it = args.iter();
                let template = it
                    .next()
                    .filter(|t| !t.starts_with('-'))
                    .ok_or_else(usage)?;
                let mut params = serde_json::Map::new();
                params.insert(
                    "template".into(),
                    serde_json::Value::String(template.clone()),
                );
                while let Some(flag) = it.next() {
                    let key = match flag.as_str() {
                        "--installation" => "installation",
                        "--eintrag" => "entry",
                        "--karte" => "card",
                        "--name" => "name",
                        _ => return Err(usage()),
                    };
                    let value = it.next().ok_or_else(usage)?;
                    params.insert(key.into(), serde_json::Value::String(value.clone()));
                }
                if !params.contains_key("installation") {
                    return Err(usage());
                }
                print(
                    &client
                        .call::<serde_json::Value>(
                            "templates.preset",
                            serde_json::Value::Object(params),
                        )
                        .await?,
                );
            }
            "stop" => print(&client.stop().await?),
            "ack" => print(&client.acknowledge().await?),
            other => {
                return Err(ClientError::Protocol(format!(
                    "unbekannter Befehl {other:?} (status, check, attach, hold, start, stop, ack, call, ziel, empfehlungen, laden, vorlagen, vorlage)"
                )));
            }
        }
        Ok(0)
    }

    /// Kennung eines Presets aus Kennung oder genauem Namen.
    async fn preset_id(client: &mut Client, word: &str) -> Result<String, ClientError> {
        if uuid::Uuid::parse_str(word).is_ok() {
            return Ok(word.to_string());
        }
        let listing: serde_json::Value =
            client.call("presets.list", serde_json::Value::Null).await?;
        let all = |v: &serde_json::Value, key: &str| -> Vec<serde_json::Value> {
            v[key].as_array().cloned().unwrap_or_default()
        };
        let presets: Vec<serde_json::Value> = all(&listing, "groups")
            .iter()
            .flat_map(|g| all(g, "presets"))
            .collect();
        let named = |p: &&serde_json::Value| p["name"] == word;
        let mut found: Vec<&str> = presets
            .iter()
            .filter(named)
            .filter_map(|p| p["id"].as_str())
            .collect();
        // CMD-010: ein Standard-Template, wenn kein eigenes so heißt
        let standards = all(&listing, "standards");
        if found.is_empty() {
            found = standards
                .iter()
                .map(|s| &s["preset"])
                .filter(named)
                .filter_map(|p| p["id"].as_str())
                .collect();
        }
        match found.as_slice() {
            [id] => Ok((*id).to_string()),
            [] => Err(ClientError::Protocol(format!(
                "kein Template mit dem Namen „{word}“"
            ))),
            _ => Err(ClientError::Protocol(format!(
                "mehrere Templates heißen „{word}“; bitte die Kennung angeben"
            ))),
        }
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
            container: None,
        })
    }
}
