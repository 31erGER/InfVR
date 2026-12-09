//! Hintergrunddienst von InfVR (PROC-012).
//!
//! Der Dienst besitzt Engine-Prozess, Pseudo-Terminal, Zustandsmaschine und Ausgabepuffer.
//! Die Oberfläche ist ein Client über einen lokalen Kanal und kann kommen und gehen, ohne
//! dass der Server endet.

#[cfg(unix)]
pub mod app;
#[cfg(unix)]
pub mod catalog;
#[cfg(unix)]
pub mod cli;
#[cfg(unix)]
pub mod client;
#[cfg(unix)]
pub mod installer;
#[cfg(unix)]
pub mod paths;
pub mod protocol;
#[cfg(unix)]
pub mod server;
#[cfg(unix)]
pub mod supervisor;
#[cfg(unix)]
pub mod updates;
