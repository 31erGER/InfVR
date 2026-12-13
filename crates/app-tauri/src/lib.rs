//! Anwendungshülle von InfVR (DIST-001, DIST-003).
//!
//! Ein Fenster mit der Web-Ansicht des Systems (Tauri v2, WebKitGTK), das dieselbe
//! Oberfläche zeigt wie der Entwicklungsmodus (DEV-002). Die Hülle besitzt keinen
//! Engine-Prozess: Sie ist ein dünner Client des Hintergrunddienstes und startet ihn bei
//! Bedarf (PROC-012). Sie öffnet keinen Netzwerkport (DIST-005/AK3).

#[cfg(unix)]
pub mod bridge;
#[cfg(unix)]
pub mod daemon_bin;
pub mod links;
#[cfg(unix)]
pub mod menu_entry;
#[cfg(unix)]
mod shell;
#[cfg(unix)]
pub mod single_instance;

#[cfg(unix)]
pub use shell::run;
