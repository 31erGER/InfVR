//! Kernlogik von InfVR.
//!
//! Reine Domänenlogik ohne Abhängigkeit auf Betriebssystem oder Ein-/Ausgabe
//! (DEV-003/AK5): Schema, Einstellungen, Befehlsbau in beiden Übergabeformen,
//! Gruppierung, Zustandsmaschine, Ausgabepuffer. Engine-spezifisches Wissen kommt als Daten
//! von den Adaptern herein (ENG-004/AK3).

#![forbid(unsafe_code)]

pub mod analytics;
pub mod app_settings;
pub mod catalog;
pub mod cmdline;
pub mod config_file;
pub mod container;
pub mod context;
pub mod engine;
pub mod error;
pub mod export;
pub mod gateway;
pub mod gpu_release;
pub mod guardrail;
pub mod help_parser;
pub mod json_edit;
pub mod kv_cache;
pub mod migration;
pub mod output;
pub mod overlay;
pub mod prereq;
pub mod preset;
pub mod process_info;
pub mod recipe;
pub mod recommend;
pub mod schema;
pub mod schema_diff;
pub mod secrets;
pub mod settings;
pub mod setup;
pub mod shell;
pub mod smoke;
pub mod stall;
pub mod standard;
pub mod state;
pub mod stream_watch;
pub mod syscheck;
pub mod telemetry;
pub mod template;
pub mod throughput;
pub mod vram;
