//! Protokoll zwischen Oberfläche und Hintergrunddienst: JSON, eine Nachricht je Zeile.
//!
//! Anfrage:  `{"id": 1, "method": "start", "params": {...}}`
//! Antwort:  `{"type": "response", "id": 1, "result": {"Ok": ...}}` bzw. `{"Err": {...}}`
//! Ereignis: `{"type": "event", "event": {"kind": "state", ...}}`

use infvr_core::cmdline::{CommandSpec, Segment};
use infvr_core::settings::LaunchSettings;
use infvr_core::state::ServerState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// Version des Protokolls; muss bei Oberfläche und Dienst übereinstimmen (PROC-012/AK6).
pub const PROTOCOL: u32 = 1;
/// Version des Produkts.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Bau-Revision (z. B. Kurz-Commit), leer ohne Git-Kontext (DIST-022/AK2).
pub const BUILD: Option<&str> = match option_env!("INFVR_BUILD_COMMIT") {
    Some(s) if !s.is_empty() => Some(s),
    _ => None,
};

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
    /// Stand des Modell-Endpunkts (GW-012)
    Gateway {
        status: Box<GatewayStatus>,
    },
    /// Eskalation beim Beenden u. Ä.
    Notice {
        message: String,
        /// gehört zum gewöhnlichen Ablauf, etwa ein Wechsel des Modells; die Oberfläche
        /// zeigt ihn nicht als Warnung (UI-009/AK7)
        #[serde(default)]
        routine: bool,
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
    /// Die Liste des Modellkatalogs hat sich geändert (Spec v1.2 §7)
    CatalogChanged,
    /// Fortschritt des Einlesens (MDL-014/AK2)
    CatalogProgress {
        scan: ScanStatus,
    },
    /// Es läuft der Dienst einer anderen Version; die Oberfläche bietet an, ihn zu
    /// ersetzen (DIST-017). Kommt von der Anwendungshülle, nicht vom Dienst.
    ForeignDaemon {
        daemon: DaemonInfo,
    },
    /// Ereignis der Steuerungsebene: Leitplanken, Schleifen- und Stillstandswächter
    /// (GW-018/AK5, GW-021/AK6, GW-022/AK1)
    Control {
        event: Box<ControlEvent>,
    },
    /// Stand eines Downloads, höchstens einmal je Sekunde; Abschluss und Fehler mit Grund
    /// (DL-005/AK3, AK5)
    Download {
        job: Box<infvr_core::recommend::DownloadJob>,
    },
}

/// Ereignis der Steuerungsebene; ohne Inhalte von Nachrichten (GW-014).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ControlEvent {
    /// Wirkung einer Regel oder des Schleifenwächters (Spec v1.9 §3.4, §4)
    Guard {
        at: String,
        preset: String,
        rule_set: String,
        effect: infvr_core::guardrail::Effect,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        counts: Option<infvr_core::guardrail::StreamCounts>,
    },
    /// Stillstand (Spec v1.9 §5)
    Stall {
        at: String,
        preset: String,
        /// offene Anfragen
        open: u32,
        /// Dauer des Schweigens
        silent_ms: u64,
        /// höchste Auslastung seit Beginn der Abfrage; `None`: nicht verfügbar (GW-022/AK6)
        gpu_busy_pct: Option<f32>,
        note: Option<String>,
        /// selbsttätiger Neustart ausgelöst (GW-022/AK4)
        restart: bool,
    },
}

/// Herkunft eines Regelsatzes (Spec v1.9 §3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GuardOrigin {
    /// mitgelieferte Vorlage
    Bundled,
    /// eigene Datei
    Own,
    /// eigene Datei anstelle einer Vorlage
    OwnOverride,
}

/// Regelsatz in der Liste (`guards.list`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct GuardInfo {
    pub id: String,
    pub title: String,
    pub origin: GuardOrigin,
    /// Angaben belegt
    pub checked: bool,
    pub source: String,
    /// Datei oder „mitgeliefert“
    pub location: String,
    /// Prüfergebnis; `None`, wenn gültig
    pub error: Option<String>,
    pub rules: u32,
    /// mit Schleifenwächter (GW-021)
    pub stream: bool,
}

/// Regelsatz mit Text (`guards.get`, `guards.save`, `guards.reset`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct GuardDoc {
    pub info: GuardInfo,
    pub text: String,
}

/// Stand des Einlesens des Katalogs (MDL-014/AK2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ScanStatus {
    pub running: bool,
    /// besuchte Ordner
    pub visited: u64,
    /// gefundene Modelle
    pub found: u64,
    pub current: Option<String>,
    /// übersprungene Orte mit Grund (MDL-004/AK6)
    pub skipped: Vec<String>,
    /// Ende des letzten Einlesens nach RFC 3339
    pub finished_at: Option<String>,
    /// zuletzt abgebrochen
    pub cancelled: bool,
}

/// Verwendbarkeit eines Eintrags mit einer registrierten Engine (MDL-008).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EngineFit {
    pub engine_id: Uuid,
    pub name: String,
    pub kind: String,
    pub usable: bool,
}

/// Ein Eintrag, wie die Oberfläche ihn erhält (Spec v1.2 §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct CatalogItem {
    pub entry: infvr_core::catalog::CatalogEntry,
    /// Anzeigename (MDL-009/AK1)
    pub name: String,
    pub state: infvr_core::catalog::EntryState,
    pub facts: Option<infvr_core::catalog::ModelFacts>,
    /// Bezeichnung der Quelle, z. B. „einzeln aufgenommen“ oder der Ordner
    pub source: String,
    pub engines: Vec<EngineFit>,
    pub preset_count: u32,
    /// letzte Verwendung nach RFC 3339
    pub last_used: Option<String>,
    /// Modell des laufenden Servers (MDL-010/AK5)
    pub running: bool,
    /// Eintrag der Empfehlungsliste, aus dem das Modell geladen wurde (DL-007/AK2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recommendation: Option<String>,
}

/// Eine Quelle, wie die Oberfläche sie zeigt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct CatalogSourceView {
    pub source: infvr_core::catalog::CatalogSource,
    pub title: String,
    /// Zahl der aufgeführten Modelle aus dieser Quelle
    pub found: u32,
}

/// Ausgeblendeter Fund (MDL-004/AK4): Kennung für `catalog.unhide` und Ort ohne Präfix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct HiddenEntry {
    pub id: Uuid,
    pub location: String,
}

/// Antwort auf `catalog.list` (MDL-010, MDL-014/AK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct CatalogList {
    pub items: Vec<CatalogItem>,
    pub sources: Vec<CatalogSourceView>,
    pub scan: ScanStatus,
    /// beschädigte Katalogdatei: Stelle des Fehlers (MDL-016/AK4)
    pub file_error: Option<String>,
    /// insgesamt belegter Speicherplatz der Einträge mit bekannter Größe (MDL-010/AK4)
    pub total_bytes: u64,
    /// ausgeblendete Funde, die sich wieder einblenden lassen (MDL-004/AK4)
    pub hidden: Vec<HiddenEntry>,
    /// bekannte Formate mit Bezeichnung, wie die Adapter sie melden
    pub formats: Vec<infvr_core::catalog::ModelFormat>,
}

/// Vorschau vor dem Aufnehmen (MDL-003/AK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct CatalogProbe {
    pub location: infvr_core::catalog::ModelLocation,
    pub name: String,
    pub state: infvr_core::catalog::EntryState,
    pub facts: infvr_core::catalog::ModelFacts,
    pub engines: Vec<EngineFit>,
    /// schon im Katalog (MDL-003/AK4)
    pub existing: Option<Uuid>,
}

/// Ergebnis der Prüfung eines Modellordners (MDL-018/AK1, AK2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FolderState {
    Ok,
    Missing,
    /// eine Datei, kein Ordner
    File,
    /// selbst ein Modell, kein Ordner mit Modellen
    Model,
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct FormatCount {
    pub title: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EngineCount {
    pub engine_id: Uuid,
    pub name: String,
    pub kind: String,
    /// Modelle, die diese Engine lesen kann
    pub usable: u32,
    /// Bezeichnungen der Formate, die ihr Adapter meldet
    pub reads: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct FolderCheck {
    /// absoluter Pfad, so wie er übernommen wird
    pub path: String,
    pub state: FolderState,
    /// Downloads sind dort möglich
    pub writable: bool,
    pub found: u32,
    pub formats: Vec<FormatCount>,
    pub engines: Vec<EngineCount>,
    /// nach 10 Sekunden oder an der Grenze der Ordnerzahl beendet
    pub incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EngineFolder {
    pub kind: String,
    pub title: String,
    /// abweichender Modellordner (MDL-018/AK3)
    pub path: Option<String>,
}

/// Ordner der Modelle und Presets, wie sie gerade gelten (MDL-018, CMD-005/AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Folders {
    pub models: String,
    /// vom Benutzer gewählt
    pub models_chosen: bool,
    pub engines: Vec<EngineFolder>,
    pub templates: String,
    pub templates_chosen: bool,
    /// Vorschlag neben dem Modellordner, solange keiner gewählt ist (START-003/AK9)
    pub templates_suggested: Option<String>,
    pub template_count: u32,
}

/// Prüfung vor dem Neuzuweisen eines Pfads (MDL-013/AK3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ReassignCheck {
    pub probe: CatalogProbe,
    /// Abweichungen zum bisherigen Eintrag; leer heißt gleiches Format
    pub differences: Vec<String>,
    /// übernommen (nur mit `confirm`)
    pub applied: bool,
}

/// Antwort auf `catalog.remove` (MDL-012/AK5, MDL-015/AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct RemoveCheck {
    /// Namen der zugeordneten Presets; sie bleiben mit ihrer Modellangabe erhalten
    pub presets: Vec<String>,
    pub removed: bool,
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

/// Auskunft über einen laufenden Dienst, auch für die Oberfläche einer anderen Version
/// (DIST-017): Methoden `info` und `retire` gelten ohne Begrüßung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct DaemonInfo {
    pub protocol: u32,
    pub version: String,
    pub daemon_pid: u32,
    /// läuft ein Server der Engine (er endet, wenn der Dienst ersetzt wird)
    pub server_running: bool,
    pub server_label: Option<String>,
}

/// Eintrag des AppImage im Anwendungsmenü (DIST-010/AK4); Auskunft der Anwendungshülle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct MenuStatus {
    /// nur das AppImage trägt sich ein; das `.deb` bringt seinen Eintrag mit
    pub available: bool,
    pub installed: bool,
    /// der Eintrag zeigt auf die laufende Datei (sonst wurde sie verschoben)
    pub current: bool,
    /// Ort des Eintrags
    pub file: String,
}

/// Wie das Produkt läuft; bestimmt Hinweise der Oberfläche und der Systemprüfung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RunMode {
    /// Desktop-Paket: Fenster und Hintergrunddienst
    Desktop,
    /// Server-Modus: ein Programm, Oberfläche im Browser (DIST-012)
    Server,
    /// Entwicklungsmodus (DEV-001)
    Dev,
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
    /// erste Zeile im Terminal des neuen Servers, z. B. ein Modellwechsel (GW-012/AK4)
    #[serde(default)]
    pub banner: Option<String>,
    /// Engine im Container: Stopp und Aufräumen über die Laufzeit (ENG-025/AK3, AK6)
    #[serde(default)]
    pub container: Option<ContainerControl>,
}

/// Name des Engine-Containers und Kommandozeilenprogramm seiner Laufzeit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerControl {
    pub program: String,
    pub name: String,
    /// gewählter Endpunkt der Laufzeit (Docker-Kontext); `None`: der aktive (ENG-033/AK5)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Precheck {
    /// muss frei sein (PROC-007/AK2)
    pub port: Option<u16>,
    /// eigene Prüfung der Engine; Exit-Code ungleich 0 verhindert den Start (AK4)
    pub command: Option<CommandSpec>,
    /// vom Dienst vorab festgestellte Mängel, die den Start verhindern, etwa ein fehlendes
    /// Image oder eine fehlende Gerätedatei (ENG-025/AK8, ENG-026/AK7)
    #[serde(default)]
    pub blockers: Vec<String>,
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
    pub schema: infvr_core::schema::ParamSchema,
    pub from_cache: bool,
    pub version: String,
    pub changes: Option<infvr_adapters::schema_cache::SchemaChange>,
    pub grouping: infvr_core::overlay::Grouping,
    /// Die Engine wechselt selbst zwischen mehreren Modellen; dann bietet der Editor
    /// „Nur ein Modell gleichzeitig“ an (GW-013/AK2).
    #[serde(default)]
    pub own_model_switching: bool,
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
    /// Anzeigename des Katalogeintrags, sonst die Modellangabe (MDL-012/AK1)
    pub model: String,
    /// zugeordneter Katalogeintrag
    pub entry: Option<Uuid>,
    pub presets: Vec<infvr_core::preset::ServerPreset>,
}

/// Antwort auf `presets.list` (CMD-002, CMD-005/AK3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PresetList {
    /// eigene Presets
    pub groups: Vec<PresetGroup>,
    /// unveränderliche je Modell und Installation (CMD-010)
    #[serde(default)]
    pub standards: Vec<infvr_core::standard::StandardPreset>,
    pub errors: Vec<String>,
}

/// Antwort auf `settings.get`, `settings.set`, `settings.reset` (RES-006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SettingsResponse {
    pub settings: infvr_core::app_settings::AppSettings,
    pub estimate: infvr_core::app_settings::Estimate,
    pub describe_ring: String,
    /// Aktuelle Größe von `analytics.jsonl` in Bytes (STAT-004/AK3); 0 ohne Datei.
    pub analytics_storage_bytes: u64,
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
    pub installation: infvr_core::engine::EngineInstallation,
    pub prerequisites: Vec<infvr_core::prereq::PrereqResult>,
    /// Hinweis, etwa der Endpunkt, auf dem das Image gefunden wurde (ENG-033/AK2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notice: Option<String>,
}

/// Ein geheimer Wert: nur Name und ob er hinterlegt ist (MDL-002).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretInfo {
    pub name: String,
    pub stored: bool,
    /// von außen mitgegeben (Umgebungsvariable oder Geheimnis-Datei, DIST-014/AK3)
    #[serde(default)]
    pub external: bool,
}

/// Antwort auf `vram.estimate` (RES-004): Schätzung oder Begründung, warum keine
/// möglich ist (AK5).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VramResponse {
    pub estimate: Option<infvr_core::vram::VramEstimate>,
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
    pub recipe: Option<infvr_core::prereq::Recipe>,
    /// Fehler einer außerhalb der Oberfläche ungültig gemachten Datei
    pub error: Option<String>,
}

/// Vorschau eines Bezugs: Schritte wie ausgeführt und Prüfung der Voraussetzungen
/// (ENG-017/AK5, ENG-014/AK2).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstallPreview {
    pub plan: infvr_core::recipe::InstallPlan,
    pub customized: bool,
    pub prerequisites: Vec<infvr_core::prereq::PrereqResult>,
    /// sieht das Rezept die Wahl einer Version vor (ENG-022/AK3)
    pub version_selectable: bool,
    /// Eingaben des Rezepts mit erkanntem Vorschlag (ENG-016/AK1)
    pub inputs: Vec<InputView>,
    /// blockierende Prüfungen mit Abhilfe-Knopf, etwa Docker Desktop oder fehlende Pakete
    /// (ENG-014/AK2, ENG-032/AK3, E-044)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<infvr_core::syscheck::CheckItem>>", optional)]
    pub checks: Vec<infvr_core::syscheck::CheckItem>,
}

/// Eine Eingabe des Rezepts, wie die Oberfläche sie vor dem Bezug zeigt (ENG-016/AK1).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputView {
    pub id: String,
    pub title: String,
    pub help: String,
    /// auf diesem Rechner erkannt; `None`, wenn nichts erkannt wurde
    pub detected: Option<String>,
    /// Wert, der ohne Änderung gilt: Angabe, sonst Erkanntes, sonst die Vorgabe
    pub value: String,
}

/// Versionsstand einer Installation (ENG-018, ENG-020/AK1).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    #[ts(type = "string")]
    pub installation_id: uuid::Uuid,
    pub installed: String,
    /// zuletzt ermittelte neueste Version
    pub available: Option<String>,
    /// die ermittelte Version ist höher als die installierte (ENG-018/AK2)
    pub update_available: bool,
    /// Zeitpunkt der letzten erfolgreichen Suche (RFC 3339)
    pub checked_at: Option<String>,
    /// Fehler der letzten Suche; der Stand davor bleibt (ENG-018/AK3)
    pub error: Option<String>,
    /// woher die Auskunft stammt
    pub source: String,
    /// Verweis auf die Beschreibung der Änderungen
    pub changes: String,
    /// das Rezept nennt eine Abfrage (ENG-018/AK4)
    pub searchable: bool,
    /// über das Produkt bezogen; sonst aktualisiert der Benutzer selbst (ENG-020/AK4)
    pub managed: bool,
    /// das Rezept sieht die Wahl einer Version vor (ENG-022/AK3)
    pub version_selectable: bool,
}

/// Antwort auf `engines.updates.auto` (ENG-019/AK4).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoSearch {
    /// es wurde jetzt gesucht
    pub searched: bool,
    pub updates: Vec<UpdateInfo>,
}

/// Eine Stelle, die bei der Suche nach Updates abgefragt würde (ENG-019/AK2).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSource {
    pub engine: String,
    pub variant: String,
    pub source: String,
    /// eine registrierte Installation nutzt diese Abfrage
    pub installed: bool,
}

/// Antwort auf `secrets.list`.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretList {
    /// Art der Ablage, z. B. „Schlüsselbund des Betriebssystems"
    pub store: String,
    /// eingegebene Werte überdauern einen Neustart; sonst sagt es die Oberfläche bei der
    /// Eingabe (DIST-014/AK5)
    #[serde(default = "yes")]
    pub persistent: bool,
    pub secrets: Vec<SecretInfo>,
}

fn yes() -> bool {
    true
}

/// Antwort auf `system.fix`: geöffnetes Terminal und der Befehl darin (START-008/AK3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SystemFix {
    pub terminal: String,
    pub command: String,
}

/// Antwort auf `system.info`: wo und wie die Anwendung läuft (START-003/AK5, DIST-014/AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SystemInfo {
    pub mode: RunMode,
    pub version: String,
    /// Bau-Revision (z. B. Git-Kurz-Commit), sofern beim Bau verfügbar (DIST-022/AK2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub build: Option<String>,
    pub container: bool,
    /// Ort, unter dem Modellordner in den Container eingehängt werden
    pub model_root: String,
    /// eingehängte Modellordner; außerhalb eines Containers leer
    pub model_mounts: Vec<infvr_adapters::syscheck::ModelMount>,
    /// Bezeichnung der Ablage geheimer Werte
    pub secret_store: String,
    pub secrets_persistent: bool,
}

// --- Modell-Endpunkt (GW-012) ---------------------------------------------------------------

/// Stand des Modell-Endpunkts für die Oberfläche (GW-012/AK1, AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct GatewayStatus {
    pub enabled: bool,
    /// Basisadresse für Clients, z. B. `http://127.0.0.1:8788/v1`; ohne lauschenden Port leer
    pub address: Option<String>,
    /// Grund, warum er nicht lauscht (GW-001/AK5)
    pub error: Option<String>,
    pub state: GatewayState,
    /// Wechsel gesperrt (GW-011)
    pub locked: bool,
    /// an die Engine weitergegebene, noch laufende Anfragen
    pub running: u32,
    /// wartende Anfragen
    pub waiting: u32,
    /// erreichbare Modellnamen (GW-002)
    pub models: Vec<String>,
    /// die letzten Wechsel, ältester zuerst
    pub history: Vec<SwitchRecord>,
}

/// Verweis auf ein Preset in Antworten des Dienstes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PresetRef {
    pub id: Uuid,
    pub name: String,
}

/// Fester Modellname, sein Ziel und das laufende Preset (GW-016/AK1, Spec v1.9 §2.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct GatewayTarget {
    /// fester Name; leer, wenn abgeschaltet
    pub fixed_name: String,
    /// Name für den laufenden Server; leer, wenn abgeschaltet (GW-017/AK1)
    pub active_name: String,
    /// Ziel-Preset
    pub target: Option<PresetRef>,
    /// Kennung eines Ziels, das es nicht mehr gibt (GW-016/AK6)
    pub target_missing: Option<Uuid>,
    /// gerade bereites Preset
    pub running: Option<PresetRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum GatewayState {
    /// ausgeschaltet oder Port nicht verfügbar
    Off,
    /// bereit, kein Modell geladen
    Idle,
    /// bereit mit diesem Preset
    Ready { preset: String },
    /// wechselt zu diesem Preset
    Switching {
        to: String,
        stage: infvr_core::gateway::Stage,
    },
}

/// Ein Wechsel (GW-012/AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SwitchRecord {
    /// Beginn nach RFC 3339
    pub at: String,
    /// angefragter Modellname
    pub trigger: String,
    pub from: Option<String>,
    pub to: String,
    pub duration_ms: Option<u64>,
    pub result: SwitchResult,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum SwitchResult {
    Running,
    Ok,
    Failed { message: String },
}

/// Eine Vorlage mit Herkunft, wie die Abfrage `templates.list` sie liefert (CMD-009/AK8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplateInfo {
    pub template: infvr_core::template::PresetTemplate,
    /// `own` oder `shipped`
    pub origin: String,
    pub file: String,
}

/// Antwort auf `templates.list`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplateList {
    pub templates: Vec<TemplateInfo>,
    /// fehlerhafte eigene Vorlagen mit Datei und Grund
    pub errors: Vec<String>,
}

/// Antwort auf `templates.preset` (CMD-009/AK2 bis AK5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplatePresetResult {
    pub preset: infvr_core::preset::ServerPreset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub decided_by: Option<String>,
    pub unset: Vec<String>,
    pub deviations: Vec<infvr_core::migration::Deviation>,
    pub notes: Vec<String>,
}

/// Rückfrage vor einem Download (DL-003/AK3): Antwort von `downloads.start` ohne `confirm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct DownloadConfirm {
    pub entry: String,
    pub title: String,
    pub source: String,
    pub size_bytes: u64,
    /// Größe als Text, etwa „42,0 GB“
    pub size: String,
    pub target: String,
    pub command: String,
    /// freier Platz am Ziel; `None`, wenn nicht ermittelbar (UI-007/AK2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub free_bytes: Option<u64>,
}
