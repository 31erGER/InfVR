//! Ein-/Ausgabe-Umsetzungen für InfVR: Engine-Adapter, Register, Schema-Zwischenspeicher,
//! Preset-Ablage, Prozesstreiber mit Pseudo-Terminal, Bereitschaftsprüfung und Schutz vor
//! verwaisten Prozessen.

pub mod assets;
pub mod catalog;
pub mod container;
pub mod engines;
pub mod files;
#[cfg(unix)]
pub mod guard;
pub mod guardrail_store;
pub mod health;
pub mod models;
pub mod overlay_file;
#[cfg(target_os = "linux")]
pub mod ports;
pub mod prereq_check;
pub mod preset_store;
pub mod proc_inspect;
#[cfg(unix)]
pub mod process;
pub mod registry;
pub mod run;
pub mod runner;
pub mod schema_cache;
pub mod secrets;
pub mod smoke;
pub mod syscheck;
pub mod telemetry;
pub mod terminal;
