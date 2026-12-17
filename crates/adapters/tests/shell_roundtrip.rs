//! Die Befehlsvorschau startet, in eine Shell kopiert, die Engine mit denselben Parametern
//! (FLAG-006/AK3).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpListener;
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_core::cmdline::{CliLayout, ModelArg, build_cli};
use infvr_core::schema::{ParamSchema, SchemaSource};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

/// FLAG-006/AK3: POSIX-korrekt maskiert – `sh -c <vorschau>` ergibt exakt dieselben
/// Argumente und Umgebungsvariablen wie der Start aus dem Produkt.
#[test]
fn flag_006_ak3_vorschau_in_der_shell() {
    let mock = std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .unwrap();
    let out = Command::new(&mock).arg("introspect").output().unwrap();
    let schema = ParamSchema::from_json(
        &String::from_utf8_lossy(&out.stdout),
        SchemaSource::Introspection,
    )
    .unwrap();
    let dir = std::env::temp_dir().join(format!("infvr-shell-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dump = dir.join("argv.json");
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let mut s = LaunchSettings {
        model_ref: Some("org/modell mit leerzeichen".into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--port"), json!(port));
    s.set(ParamPath::top("--host"), json!("127.0.0.1"));
    s.set(
        ParamPath::top("--mock-origins"),
        json!(["a b", "$HOME", "it's"]),
    );
    s.set(
        ParamPath::top("--mock-overrides"),
        json!({"x": "\"q\"", "y": [1, 2]}),
    );
    s.set(ParamPath::top("--mock-cache"), json!(false));
    s.env.insert("INFVR_TEST".into(), "`id` ; | & *".into());
    s.raw_extra = vec!["--dump-invocation".into(), dump.display().to_string()];
    let layout = CliLayout {
        launcher: vec![mock.display().to_string(), "serve".into()],
        model: ModelArg::Positional,
        separate_values: false,
    };
    let cmd = build_cli(&s, &schema, &layout).unwrap();

    let mut child = Command::new("sh")
        .arg("-c")
        .arg(cmd.to_shell_line())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !dump.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(50));
    let _ = child.kill();
    let _ = Command::new("pkill")
        .arg("-f")
        .arg(dump.display().to_string())
        .status();
    let _ = child.wait();

    let dumped: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&dump).unwrap()).unwrap();
    let argv: Vec<String> = serde_json::from_value(dumped["argv"].clone()).unwrap();
    assert_eq!(&argv[1..], &cmd.args[..]);
    assert_eq!(dumped["env"]["INFVR_TEST"], "`id` ; | & *");
    let _ = std::fs::remove_dir_all(dir);
}
