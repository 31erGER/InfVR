//! Protokoll zwischen Oberfläche und Hintergrunddienst: JSON, eine Nachricht je Zeile.
//!
//! Anfrage:  `{"id": 1, "method": "start", "params": {...}}`
//! Antwort:  `{"type": "response", "id": 1, "result": {"Ok": ...}}` bzw. `{"Err": {...}}`
//! Ereignis: `{"type": "event", "event": {"kind": "state", ...}}`

use deck_core::cmdline::{CommandSpec, Segment};
use deck_core::settings::LaunchSettings;
use deck_core::state::ServerState;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Version des Protokolls; muss bei Oberfläche und Dienst übereinstimmen (PROC-012/AK6).
pub const PROTOCOL: u32 = 1;
/// Version des Produkts.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum ErrorKind {
    /// Oberfläche und Dienst haben verschiedene Versionen (PROC-012/AK6).
    VersionMismatch,
    /// Anfrage vor der Begrüßung
    NotGreeted,
    /// Anfrage nicht verstanden
    BadRequest,
    /// Übergang im Zustand nicht erlaubt, z. B. zweiter Start (PROC-003/AK5)
    NotAllowed,
    /// Engine konnte nicht gestartet werden (PROC-001/AK4)
    Spawn,
    Io,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub struct RemoteError {
    pub kind: ErrorKind,
    pub message: String,
}

impl RemoteError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        RemoteError {
            kind,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Response {
        id: u64,
        result: Result<Value, RemoteError>,
    },
    Event {
        event: Event,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum Event {
    State {
        state: ServerState,
    },
    /// Neue Ausgabe des Pseudo-Terminals (UTF-8, Farbcodes unverändert)
    Output {
        text: String,
    },
    /// Der Client war zu langsam; hier ist der vollständige aktuelle Stand (RES-002/AK2).
    Resync {
        snapshot: Box<Snapshot>,
    },
    /// Eskalation beim Beenden u. Ä.
    Notice {
        message: String,
    },
    /// Stand eines Bezugs oder einer Aktualisierung (ENG-014, ENG-008); `None` nach dem
    /// Verwerfen eines beendeten Auftrags
    Job {
        job: Option<JobView>,
    },
    /// Ausgabe des laufenden Schritts (ENG-014/AK3)
    JobOutput {
        text: String,
    },
}

/// Art eines Auftrags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum JobKind {
    Install,
    Update,
}

/// Zustand eines Auftrags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export)]
pub enum JobState {
    Running {
        step: u32,
        step_count: u32,
        step_title: String,
    },
    Succeeded {
        installation_id: String,
    },
    /// gescheitert; `message` nennt den Schritt (ENG-014/AK7)
    Failed {
        message: String,
    },
    Cancelled,
}

/// Ein Bezug oder eine Aktualisierung, wie die Oberfläche sie zeigt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct JobView {
    pub id: String,
    pub kind: JobKind,
    pub engine: String,
    pub variant: String,
    pub title: String,
    pub state: JobState,
}

impl JobView {
    pub fn running(&self) -> bool {
        matches!(self.state, JobState::Running { .. })
    }
}

/// Begrüßung durch die Oberfläche.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Welcome {
    pub protocol: u32,
    pub version: String,
    pub daemon_pid: u32,
}

/// Startauftrag. In Phase 1 bereitet der Client den Befehl vor; ab Phase 2 entsteht er im
/// Dienst aus Preset und Adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LaunchRequest {
    pub command: CommandSpec,
    /// Bereitschafts-Endpunkt, z. B. `http://127.0.0.1:8000/health`
    pub health_url: String,
    /// Adresse der API für die Anzeige (PROC-009)
    pub endpoint_url: String,
    /// Frist bis SIGKILL (PROC-002/AK2, AK5)
    pub stop_grace_ms: u64,
    /// Bezeichnung für die Anzeige, z. B. Name des Presets
    #[serde(default)]
    pub label: String,
    /// Konfigurationsdatei, die der Dienst vor dem Start schreibt (ENG-012/AK3)
    #[serde(default)]
    pub config_file: Option<ConfigFileSpec>,
    /// Einstellungen des Presets, für die Anzeige beim Wiederverbinden (PROC-011/AK2)
    #[serde(default)]
    pub settings: Option<LaunchSettings>,
    #[serde(default)]
    pub preset_id: Option<String>,
    /// vollständige Ausgabe in eine Datei schreiben (TERM-005)
    #[serde(default)]
    pub session_log: Option<SessionLogSpec>,
    /// Prüfungen im Zustand „prüft" vor dem Start (PROC-007)
    #[serde(default)]
    pub precheck: Option<Precheck>,
    /// Befehl für Anzeige und Wiederverbinden, mit Platzhaltern statt geheimer Werte
    /// (FLAG-011/AK1); ohne Angabe der Befehl selbst.
    #[serde(default)]
    pub display: Option<CommandSpec>,
    /// Geheime Werte, die in Ausgabe und Protokollen maskiert werden (FLAG-011/AK3).
    #[serde(default)]
    pub mask: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Precheck {
    /// muss frei sein (PROC-007/AK2)
    pub port: Option<u16>,
    /// eigene Prüfung der Engine; Exit-Code ungleich 0 verhindert den Start (AK4)
    pub command: Option<CommandSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigFileSpec {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionLogSpec {
    pub dir: String,
    /// so viele Protokolle bleiben erhalten (TERM-005/AK2)
    pub keep: u64,
}

/// Angaben zum laufenden bzw. zuletzt gelaufenen Server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct RunInfo {
    pub label: String,
    pub command_line: String,
    pub segments: Vec<Segment>,
    pub endpoint_url: String,
    pub stop_grace_ms: u64,
    pub config_file: Option<String>,
    pub settings: Option<LaunchSettings>,
    pub preset_id: Option<String>,
    pub session_log: Option<String>,
}

/// Stand für einen (wieder) verbindenden Client (PROC-011).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Snapshot {
    pub state: ServerState,
    pub run: Option<RunInfo>,
    pub lines: Vec<String>,
    pub partial: String,
    pub dropped: u64,
    pub ring_capacity: usize,
    /// laufender oder zuletzt beendeter Auftrag mit seiner Ausgabe (ENG-014/AK3)
    pub job: Option<JobView>,
    pub job_lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct StopResult {
    pub escalated: bool,
}

// --- Antworten der Anwendungslogik (DEV-002/AK3: Teil der Schnittstelle) ----------------

/// Antwort auf `engines.schema`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SchemaResponse {
    pub schema: deck_core::schema::ParamSchema,
    pub from_cache: bool,
    pub version: String,
    pub changes: Option<deck_adapters::schema_cache::SchemaChange>,
    pub grouping: deck_core::overlay::Grouping,
}

/// Antwort auf `command.preview` (FLAG-006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Preview {
    pub line: String,
    pub segments: Vec<Segment>,
    pub config_file: Option<String>,
    pub endpoint_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PresetGroup {
    pub model: String,
    pub presets: Vec<deck_core::preset::ServerPreset>,
}

/// Antwort auf `presets.list` (CMD-002, CMD-005/AK3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PresetList {
    pub groups: Vec<PresetGroup>,
    pub errors: Vec<String>,
}

/// Antwort auf `settings.get`, `settings.set`, `settings.reset` (RES-006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SettingsResponse {
    pub settings: deck_core::app_settings::AppSettings,
    pub estimate: deck_core::app_settings::Estimate,
    pub describe_ring: String,
}

/// Antwort auf `server.start` und `server.restart`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct StartResponse {
    pub state: ServerState,
    /// z. B. nicht existierende Pfade (PROC-007/AK3)
    pub warnings: Vec<String>,
}

/// Antwort auf `engines.register` (ENG-006, ENG-015/AK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct RegisterResponse {
    pub installation: deck_core::engine::EngineInstallation,
    pub prerequisites: Vec<deck_core::prereq::PrereqResult>,
}

/// Ein geheimer Wert: nur Name und ob er hinterlegt ist (MDL-002).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretInfo {
    pub name: String,
    pub stored: bool,
}

/// Antwort auf `vram.estimate` (RES-004): Schätzung oder Begründung, warum keine
/// möglich ist (AK5).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VramResponse {
    pub estimate: Option<deck_core::vram::VramEstimate>,
    pub reason: Option<String>,
}

/// Ein Rezept, wie die Oberfläche es verwaltet (ENG-017).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeDoc {
    pub kind: String,
    pub title: String,
    /// Inhalt der lokalen Datei, sonst der Vorlage
    pub text: String,
    /// vom Benutzer angepasst (ENG-017/AK5)
    pub customized: bool,
    pub has_template: bool,
    pub recipe: Option<deck_core::prereq::Recipe>,
    /// Fehler einer außerhalb der Oberfläche ungültig gemachten Datei
    pub error: Option<String>,
}

/// Vorschau eines Bezugs: Schritte wie ausgeführt und Prüfung der Voraussetzungen
/// (ENG-017/AK5, ENG-014/AK2).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstallPreview {
    pub plan: deck_core::recipe::InstallPlan,
    pub customized: bool,
    pub prerequisites: Vec<deck_core::prereq::PrereqResult>,
}

/// Antwort auf `secrets.list`.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretList {
    /// Art der Ablage, z. B. „Schlüsselbund des Betriebssystems"
    pub store: String,
    pub secrets: Vec<SecretInfo>,
}
