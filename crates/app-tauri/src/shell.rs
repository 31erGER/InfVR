//! Fenster, Befehle und Ereignisse der Hülle.
//!
//! Befehle für die Oberfläche (TauriTransport in `frontend/src/lib/transport.ts`):
//! - `rpc(method, params)`: Aufruf der Anwendungslogik, Ergebnis oder `RemoteError`;
//!   `app.menu.*` (Menüeintrag des AppImage, DIST-010/AK4) und `daemon.*` (Dienst einer
//!   anderen Version, DIST-017) beantwortet die Hülle selbst
//! - `resync()`: vollständigen Stand erneut senden
//! - `exit_app()`: Oberfläche vollständig beenden; der Dienst läuft weiter (PROC-013/AK2)
//!
//! Ereignisse an die Oberfläche: `infvr-event` (wie beim Entwicklungsserver),
//! `infvr-connection` (verbunden ja/nein) und `infvr-close-requested` (Name des laufenden
//! Servers, PROC-013/AK1).

// `#[tauri::command]` erzeugt intern `unreachable!` für Rückgabetypen, die nie eintreten;
// dieses Modul enthält selbst keinen Programmabbruch (RES-005/AK3).
#![allow(clippy::unreachable)]

use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use infvr_core::syscheck::SystemReport;
use infvr_daemon::cli::{Args, DIR_OPTS, Locations, Program, answer};
use infvr_daemon::client::Client;
use infvr_daemon::protocol::{Event, RemoteError};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

use crate::bridge::{Bridge, CloseRequest, EventSink};
use crate::daemon_bin;
use crate::menu_entry::MenuEntry;
use crate::single_instance::{self, Instance, Primary};

#[tauri::command]
async fn rpc(
    bridge: tauri::State<'_, Arc<Bridge>>,
    menu: tauri::State<'_, MenuEntry>,
    method: String,
    params: Value,
) -> Result<Value, RemoteError> {
    if let Some(result) = menu.rpc(&method, &params) {
        return result;
    }
    bridge.rpc(&method, params).await
}

/// Erste Anfrage der Oberfläche: Sie ist geladen und über IPC verbunden.
static LOADED: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn resync(bridge: tauri::State<'_, Arc<Bridge>>) {
    if !LOADED.swap(true, Ordering::Relaxed) {
        eprintln!("infvr: Oberfläche geladen");
    }
    bridge.request_resync();
}

/// Zeigt einen Ort im Dateimanager des Systems (MDL-010/AK6): bei einer Datei ihren Ordner.
#[tauri::command]
fn show_in_folder(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    let dir = if p.is_dir() {
        p
    } else {
        p.parent().unwrap_or(p)
    };
    std::process::Command::new("xdg-open")
        .arg(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Dateimanager nicht startbar: {e}"))
}

/// Öffnet eine Adresse über HTTP(S) im Standardbrowser des Systems (DIST-020/AK4); die
/// Web-Ansicht selbst öffnet keine weiteren Fenster.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    crate::links::open(&url)
}

#[tauri::command]
fn exit_app(app: AppHandle) {
    eprintln!("infvr: Oberfläche wird beendet");
    app.exit(0);
}

struct Emit(AppHandle);

impl EventSink for Emit {
    fn event(&self, event: &Event) {
        let _ = self.0.emit("infvr-event", event);
    }
    fn connection(&self, connected: bool) {
        let _ = self.0.emit("infvr-connection", connected);
    }
}

/// Hält die Einzelinstanz, solange das Fenster lebt.
struct InstanceGuard(#[allow(dead_code)] Primary);

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    eprintln!("infvr: weiterer Start – Fenster nach vorn geholt");
}

/// Sparsame Einstellungen der Web-Ansicht (RES-001/AK2): Die Oberfläche besteht aus
/// Formularen und Text und braucht weder Hardwarebeschleunigung noch Seiten-Caches.
#[cfg(target_os = "linux")]
fn tune_webview(app: &AppHandle) {
    use webkit2gtk::{
        CacheModel, HardwareAccelerationPolicy, SettingsExt, WebContextExt, WebViewExt,
    };
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.with_webview(|platform| {
            let view = platform.inner();
            if let Some(context) = view.context() {
                context.set_cache_model(CacheModel::DocumentViewer);
            }
            if let Some(settings) = WebViewExt::settings(&view) {
                settings.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Never);
                settings.set_enable_page_cache(false);
            }
        });
    }
}

/// Vor dem Start von GTK und WebKit: Der DMA-BUF-Renderer von WebKitGTK verdoppelt den
/// Speicher des Web-Prozesses (gemessen unter Xvfb: 205 → 87 MB PSS). Eine Vorgabe des
/// Benutzers in der Umgebung hat Vorrang.
fn prepare_environment() {
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: Aufruf vor dem Start weiterer Fäden; niemand liest gleichzeitig die Umgebung.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
}

const PROGRAM: Program = Program {
    name: "infvr",
    summary: "InfVR: Steuerzentrale für lokale Inferenz-Engines (Desktop-Anwendung)",
    usage: &[
        "[Schalter]            Fenster öffnen; der Hintergrunddienst startet bei Bedarf",
        "[Schalter] check      Systemprüfung als Text ausgeben (START-005)",
    ],
    opts: &[],
};

/// `infvr check`: Systemprüfung als Text, ohne Fenster. Derselbe Bericht wie in der
/// Oberfläche und bei `infvr-ctl check` (START-005/AK4); Exit-Code 1 bei einem Fehler.
fn check(locations: &Locations, daemon: &std::path::Path) -> ExitCode {
    let report = tauri::async_runtime::block_on(async {
        let mut client =
            Client::connect_or_spawn_with(&locations.paths, daemon, &locations.dir_args()).await?;
        client
            .call::<SystemReport>("system.check", Value::Null)
            .await
    });
    match report {
        Ok(report) => {
            print!("{}", report.text);
            ExitCode::from(u8::from(report.has_errors()))
        }
        Err(e) => {
            eprintln!("infvr: Systemprüfung nicht möglich: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Startet die Anwendung. Ein zweiter Start holt das bestehende Fenster nach vorn und
/// endet sofort (PROC-011/AK6).
pub fn run() -> ExitCode {
    let args = Args::from_env();
    if let Some(text) = answer(&PROGRAM, &args) {
        print!("{text}");
        return ExitCode::SUCCESS;
    }
    let locations = Locations::resolve(&args);
    let daemon = match std::env::current_exe().and_then(|exe| {
        daemon_bin::locate(
            &exe,
            std::env::var_os("APPIMAGE").is_some(),
            &locations.dirs.data,
        )
    }) {
        Ok(path) => path,
        Err(e) => {
            eprintln!("infvr: {e}");
            return ExitCode::FAILURE;
        }
    };
    match args.command(DIR_OPTS) {
        None => {}
        Some("check") => return check(&locations, &daemon),
        Some(other) => {
            eprintln!("infvr: unbekannter Befehl {other:?}; siehe infvr --help");
            return ExitCode::from(2);
        }
    }
    // Der Dienst verwendet dieselben Verzeichnisse wie die Oberfläche (DIST-016/AK1).
    let daemon_args = daemon_bin::dir_args(&locations);
    let paths = locations.paths.clone();
    prepare_environment();
    let primary = match single_instance::acquire(&paths.runtime_dir) {
        Ok(Instance::Primary(p)) => p,
        Ok(Instance::Secondary) => {
            eprintln!("infvr läuft bereits; das Fenster wurde nach vorn geholt.");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!(
                "infvr: Laufzeitverzeichnis {}: {e}",
                paths.runtime_dir.display()
            );
            return ExitCode::FAILURE;
        }
    };
    let bridge = Arc::new(Bridge::new(paths, daemon, daemon_args));
    let events = bridge.clone();

    let result = tauri::Builder::default()
        .manage(bridge)
        .manage(MenuEntry::from_env())
        .invoke_handler(tauri::generate_handler![
            rpc,
            resync,
            exit_app,
            show_in_folder,
            open_url
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            primary.serve(move || show_main_window(&handle));
            app.manage(InstanceGuard(primary));
            #[cfg(target_os = "linux")]
            tune_webview(app.handle());
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move { events.run_events(&Emit(handle)).await });
            Ok(())
        })
        .on_window_event(|window, event| {
            // PROC-013: Schließen erst nach der Entscheidung der Brücke.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let app = window.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let bridge = app.state::<Arc<Bridge>>().inner().clone();
                    match bridge.close_request().await {
                        CloseRequest::Exit => app.exit(0),
                        CloseRequest::Ask { label } => {
                            eprintln!("infvr: Schließen angefragt, Server läuft: {label}");
                            let _ = app.emit("infvr-close-requested", label);
                        }
                    }
                });
            }
        })
        .run(tauri::generate_context!());
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("infvr: {e}");
            ExitCode::FAILURE
        }
    }
}
