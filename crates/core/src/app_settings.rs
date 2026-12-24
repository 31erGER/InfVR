//! Einstellungen für Grenzen von Verlauf und Protokollen (RES-006), Modell-Endpunkt
//! (GW-012, GW-016, GW-017), Erscheinungsbild und Oberfläche (UI-001, UI-011) und die Wächter der Steuerungsebene
//! (GW-022, PROC-014).
//!
//! Grenzen werden in greifbaren Größen geführt (Zeilen, Sitzungen, Sekunden); den daraus
//! zu erwartenden Bedarf rechnet [`AppSettings::estimate`] aus (RES-006/AK2, RES-001/AK5).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// Höchstlänge einer Zeile im Ringspeicher; muss zum Dienst passen.
pub const MAX_LINE_BYTES: u64 = 1_024;
/// Annahme für eine typische Zeile der Engine-Ausgabe.
pub const TYPICAL_LINE_BYTES: u64 = 120;
/// Vorgabe für die Fern-Aktualisierung der Empfehlungsliste (DL-011/AK1).
pub const DEFAULT_RECOMMENDATIONS_URL: &str =
    "https://raw.githubusercontent.com/31erGER/InfVR/main/crates/adapters/assets/empfehlungen.toml";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[derive(ts_rs::TS)]
#[ts(export)]
pub struct AppSettings {
    /// Zeilen des Terminalverlaufs im Speicher (RES-001/AK1)
    pub ring_lines: u64,
    /// vollständige Ausgabe je Sitzung in Dateien schreiben (TERM-005)
    pub session_logs: bool,
    /// so viele Sitzungsprotokolle bleiben erhalten (TERM-005/AK2)
    pub log_sessions_kept: u64,
    /// Frist bis zum Zwangsbeenden; ohne Angabe die des Adapters (PROC-002)
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_grace_ms: Option<u64>,
    /// Stand der Ersteinrichtung (START-003/AK3)
    pub setup_guide: SetupGuide,
    /// Darf beim Öffnen der Oberfläche nach Engine-Updates gesucht werden (ENG-019)?
    pub update_search: UpdateSearch,
    /// Modell-Endpunkt eingeschaltet (GW-001/AK1: Vorgabe aus)
    pub gateway_enabled: bool,
    /// Port des Modell-Endpunkts an 127.0.0.1 (GW-001/AK2)
    pub gateway_port: u16,
    /// Veraltet (E-061): wird gespeichert und gelesen, aber in der Oberfläche nicht mehr
    /// angeboten und vom Vermittler nicht beachtet; der Wechsel wartet unbegrenzt auf
    /// laufende Anfragen (GW-006/AK3).
    pub gateway_drain_s: u64,
    /// Ladefrist des angefragten Modells (GW-008/AK2)
    pub gateway_load_s: u64,
    /// Mindesthaltezeit eines geladenen Modells (GW-009/AK1)
    pub gateway_min_hold_s: u64,
    /// Leerlaufzeit bis zum Beenden; ohne Angabe aus (GW-009/AK2)
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gateway_idle_s: Option<u64>,
    /// während eines Wechsels sofort 503 mit `Retry-After` statt zu warten (GW-008/AK4)
    pub gateway_retry_after: bool,
    /// Dienst mit der Anmeldung starten (GW-010/AK3)
    pub gateway_autostart: bool,
    /// Höchstgröße eines Anfragekörpers (GW-007/AK7)
    pub gateway_max_body_mib: u64,
    /// Herkünfte von Seiten im Browser, die den Endpunkt nutzen dürfen (GW-015/AK2, AK6)
    pub gateway_allowed_origins: Vec<String>,
    /// Erscheinungsbild der Oberfläche (UI-001/AK1, AK4)
    pub appearance: Appearance,
    /// neue oder bisherige Oberfläche (UI-011/AK1, AK3)
    pub interface: Interface,
    /// fester Modellname für das Ziel-Preset; leer schaltet ihn ab (GW-016/AK1)
    pub gateway_fixed_name: String,
    /// Ziel-Preset des festen Modellnamens; ohne Angabe kein Ziel (GW-016)
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gateway_fixed_target: Option<Uuid>,
    /// Name für den gerade laufenden Server; leer schaltet ihn ab (GW-017/AK1)
    pub gateway_active_name: String,
    /// Frist ohne Daten von der Engine bis zum Stillstand (GW-022/AK1)
    pub stall_after_s: u64,
    /// höchste Auslastung der GPU in Prozent, die als unbeschäftigt gilt (GW-022/AK1)
    pub stall_gpu_idle_percent: u64,
    /// bei Stillstand das Preset neu starten (GW-022/AK4: Vorgabe aus)
    pub stall_restart: bool,
    /// höchstens ein selbsttätiger Neustart in diesem Zeitraum (GW-022/AK5)
    pub stall_restart_window_s: u64,
    /// zulässiger Rest über der Belegung vor dem letzten Start (PROC-014/AK2)
    pub gpu_release_tolerance_mib: u64,
    /// Wartefrist auf die Freigabe des GPU-Speichers (PROC-014/AK3)
    pub gpu_release_wait_s: u64,
    /// Verhalten bei Ablauf der Wartefrist (PROC-014/AK3)
    pub gpu_release_on_timeout: ReleaseTimeout,
    /// Modellordner für alle Engines, absolut: wird durchsucht und nimmt Downloads auf; leer
    /// heißt `<Datenverzeichnis>/modelle` (MDL-018, DL-007/AK1)
    pub download_dir: String,
    /// Reserve über dem Platzbedarf eines Downloads in GB (DL-004/AK1)
    pub download_reserve_gb: u64,
    /// Ordner der Presets, absolut; leer heißt `<Konfiguration>/presets` (CMD-005/AK5)
    pub template_dir: String,
    /// Engine-Art → abweichender Modellordner (MDL-018/AK3)
    pub engine_model_dirs: BTreeMap<String, String>,
    /// Adresse einer gepflegten `empfehlungen.toml` zum Aktualisieren; leer schaltet ab (DL-011/AK1)
    pub recommendations_url: String,
    /// Aufbewahrungsdauer lokaler Statistikdaten in Tagen; 0 schaltet die Aufzeichnung ab (STAT-002/AK2)
    pub analytics_retention_days: u64,
    /// bei gestreamten Vervollständigungen `stream_options.include_usage = true` ergänzen,
    /// wenn der Client es nicht angibt (STAT-001/AK4)
    pub analytics_include_usage: bool,
}

/// Verhalten, wenn der GPU-Speicher innerhalb der Wartefrist nicht frei wird (PROC-014/AK3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReleaseTimeout {
    /// Der Start schlägt fehl.
    #[default]
    Fail,
    /// trotzdem starten, mit Warnung
    Start,
}

/// Erscheinungsbild der Oberfläche (UI-001/AK1). Es liegt beim Dienst, damit Desktop-App
/// und Oberfläche im Browser dasselbe zeigen (UI-001/AK4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Appearance {
    /// folgt dem Farbschema, das das System meldet (UI-001/AK2)
    #[default]
    System,
    Light,
    Dark,
}

/// Welche der beiden Oberflächen gezeigt wird (UI-011/AK1). Die Wahl liegt beim Dienst, damit
/// Desktop-App und Browser dasselbe zeigen (UI-011/AK3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Interface {
    #[default]
    New,
    Classic,
}

/// Entscheidung zur selbsttätigen Suche nach Engine-Updates (ENG-019/AK2, AK6). Ohne
/// Antwort gilt Nein.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UpdateSearch {
    /// noch nicht gefragt; die Oberfläche fragt genau einmal
    #[default]
    Unasked,
    Allowed,
    Denied,
}

/// Stand der Ersteinrichtung (START-003/AK3): Sie führt, bis der Benutzer sie überspringt
/// oder ausblendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SetupGuide {
    /// führt durch die Schritte, solange keine Engine registriert ist; danach bleiben die
    /// offenen Schritte als Liste auf dem Dashboard
    #[default]
    Guide,
    /// übersprungen: Die Schritte bleiben als Liste auf dem Dashboard.
    List,
    /// ausgeblendet
    Hidden,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            ring_lines: 5_000,
            session_logs: false,
            log_sessions_kept: 20,
            stop_grace_ms: None,
            setup_guide: SetupGuide::default(),
            update_search: UpdateSearch::default(),
            gateway_enabled: false,
            gateway_port: 8788,
            gateway_drain_s: 60,
            gateway_load_s: 600,
            gateway_min_hold_s: 0,
            gateway_idle_s: None,
            gateway_retry_after: false,
            gateway_autostart: false,
            gateway_max_body_mib: 256,
            gateway_allowed_origins: Vec::new(),
            appearance: Appearance::default(),
            interface: Interface::default(),
            gateway_fixed_name: "local-default".into(),
            gateway_fixed_target: None,
            gateway_active_name: "active".into(),
            stall_after_s: 60,
            stall_gpu_idle_percent: 5,
            stall_restart: false,
            stall_restart_window_s: 600,
            gpu_release_tolerance_mib: 512,
            gpu_release_wait_s: 30,
            gpu_release_on_timeout: ReleaseTimeout::Fail,
            download_dir: String::new(),
            download_reserve_gb: 10,
            template_dir: String::new(),
            engine_model_dirs: BTreeMap::new(),
            recommendations_url: DEFAULT_RECOMMENDATIONS_URL.into(),
            analytics_retention_days: crate::analytics::DEFAULT_RETENTION_DAYS,
            analytics_include_usage: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Setting {
    RingLines,
    SessionLogs,
    LogSessionsKept,
    StopGraceMs,
    SetupGuide,
    UpdateSearch,
    GatewayEnabled,
    GatewayPort,
    GatewayDrainS,
    GatewayLoadS,
    GatewayMinHoldS,
    GatewayIdleS,
    GatewayRetryAfter,
    GatewayAutostart,
    GatewayMaxBodyMib,
    GatewayAllowedOrigins,
    Appearance,
    Interface,
    GatewayFixedName,
    GatewayFixedTarget,
    GatewayActiveName,
    StallAfterS,
    StallGpuIdlePercent,
    StallRestart,
    StallRestartWindowS,
    GpuReleaseToleranceMib,
    GpuReleaseWaitS,
    GpuReleaseOnTimeout,
    DownloadDir,
    DownloadReserveGb,
    TemplateDir,
    EngineModelDirs,
    RecommendationsUrl,
    AnalyticsRetentionDays,
    AnalyticsIncludeUsage,
}

impl Setting {
    pub const ALL: [Setting; 35] = [
        Setting::RingLines,
        Setting::SessionLogs,
        Setting::LogSessionsKept,
        Setting::StopGraceMs,
        Setting::SetupGuide,
        Setting::UpdateSearch,
        Setting::GatewayEnabled,
        Setting::GatewayPort,
        Setting::GatewayDrainS,
        Setting::GatewayLoadS,
        Setting::GatewayMinHoldS,
        Setting::GatewayIdleS,
        Setting::GatewayRetryAfter,
        Setting::GatewayAutostart,
        Setting::GatewayMaxBodyMib,
        Setting::GatewayAllowedOrigins,
        Setting::Appearance,
        Setting::Interface,
        Setting::GatewayFixedName,
        Setting::GatewayFixedTarget,
        Setting::GatewayActiveName,
        Setting::StallAfterS,
        Setting::StallGpuIdlePercent,
        Setting::StallRestart,
        Setting::StallRestartWindowS,
        Setting::GpuReleaseToleranceMib,
        Setting::GpuReleaseWaitS,
        Setting::GpuReleaseOnTimeout,
        Setting::DownloadDir,
        Setting::DownloadReserveGb,
        Setting::TemplateDir,
        Setting::EngineModelDirs,
        Setting::RecommendationsUrl,
        Setting::AnalyticsRetentionDays,
        Setting::AnalyticsIncludeUsage,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Setting::RingLines => "ring_lines",
            Setting::SessionLogs => "session_logs",
            Setting::LogSessionsKept => "log_sessions_kept",
            Setting::StopGraceMs => "stop_grace_ms",
            Setting::SetupGuide => "setup_guide",
            Setting::UpdateSearch => "update_search",
            Setting::GatewayEnabled => "gateway_enabled",
            Setting::GatewayPort => "gateway_port",
            Setting::GatewayDrainS => "gateway_drain_s",
            Setting::GatewayLoadS => "gateway_load_s",
            Setting::GatewayMinHoldS => "gateway_min_hold_s",
            Setting::GatewayIdleS => "gateway_idle_s",
            Setting::GatewayRetryAfter => "gateway_retry_after",
            Setting::GatewayAutostart => "gateway_autostart",
            Setting::GatewayMaxBodyMib => "gateway_max_body_mib",
            Setting::GatewayAllowedOrigins => "gateway_allowed_origins",
            Setting::Appearance => "appearance",
            Setting::Interface => "interface",
            Setting::GatewayFixedName => "gateway_fixed_name",
            Setting::GatewayFixedTarget => "gateway_fixed_target",
            Setting::GatewayActiveName => "gateway_active_name",
            Setting::StallAfterS => "stall_after_s",
            Setting::StallGpuIdlePercent => "stall_gpu_idle_percent",
            Setting::StallRestart => "stall_restart",
            Setting::StallRestartWindowS => "stall_restart_window_s",
            Setting::GpuReleaseToleranceMib => "gpu_release_tolerance_mib",
            Setting::GpuReleaseWaitS => "gpu_release_wait_s",
            Setting::GpuReleaseOnTimeout => "gpu_release_on_timeout",
            Setting::DownloadDir => "download_dir",
            Setting::DownloadReserveGb => "download_reserve_gb",
            Setting::TemplateDir => "template_dir",
            Setting::EngineModelDirs => "engine_model_dirs",
            Setting::RecommendationsUrl => "recommendations_url",
            Setting::AnalyticsRetentionDays => "analytics_retention_days",
            Setting::AnalyticsIncludeUsage => "analytics_include_usage",
        }
    }

    /// Zulässiger Bereich für Zahlenwerte.
    pub fn range(self) -> Option<(u64, u64)> {
        match self {
            Setting::RingLines => Some((100, 1_000_000)),
            Setting::LogSessionsKept => Some((1, 1_000)),
            Setting::StopGraceMs => Some((1_000, 600_000)),
            Setting::GatewayPort => Some((1_024, 65_535)),
            Setting::GatewayDrainS | Setting::GatewayMinHoldS => Some((0, 3_600)),
            Setting::GatewayLoadS => Some((10, 7_200)),
            Setting::GatewayIdleS => Some((10, 86_400)),
            Setting::GatewayMaxBodyMib => Some((1, 4_096)),
            Setting::StallAfterS => Some((2, 3_600)),
            Setting::StallGpuIdlePercent => Some((0, 100)),
            Setting::StallRestartWindowS => Some((0, 86_400)),
            Setting::GpuReleaseToleranceMib => Some((0, 1_048_576)),
            Setting::GpuReleaseWaitS => Some((1, 3_600)),
            Setting::DownloadReserveGb => Some((0, 10_000)),
            Setting::AnalyticsRetentionDays => Some((0, 3_650)),
            Setting::DownloadDir
            | Setting::TemplateDir
            | Setting::EngineModelDirs
            | Setting::RecommendationsUrl
            | Setting::AnalyticsIncludeUsage
            | Setting::SessionLogs
            | Setting::SetupGuide
            | Setting::UpdateSearch
            | Setting::GatewayEnabled
            | Setting::GatewayRetryAfter
            | Setting::GatewayAutostart
            | Setting::GatewayAllowedOrigins
            | Setting::Appearance
            | Setting::Interface
            | Setting::GatewayFixedName
            | Setting::GatewayFixedTarget
            | Setting::GatewayActiveName
            | Setting::StallRestart
            | Setting::GpuReleaseOnTimeout => None,
        }
    }

    pub fn from_key(key: &str) -> Option<Setting> {
        Setting::ALL.into_iter().find(|s| s.key() == key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingError {
    #[error("{key}: {value} liegt außerhalb des zulässigen Bereichs {min} bis {max}")]
    OutOfRange {
        key: &'static str,
        value: String,
        min: u64,
        max: u64,
    },
    #[error("{key}: {expected} erwartet")]
    WrongType {
        key: &'static str,
        expected: &'static str,
    },
    #[error("Einstellungsdatei ist ungültig: {0}")]
    File(String),
    /// GW-016/AK7: Die festen Namen fallen zusammen.
    #[error(
        "{key}: „{name}“ ist schon der Name in {other}; die festen Namen müssen verschieden sein"
    )]
    NameTaken {
        key: &'static str,
        name: String,
        other: &'static str,
    },
}

/// Erwarteter Bedarf zu den Einstellungen (RES-006/AK2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Estimate {
    pub ring_typical_bytes: u64,
    pub ring_max_bytes: u64,
}

impl Estimate {
    pub fn describe_ring(&self) -> String {
        format!(
            "etwa {:.1} MB, höchstens {:.1} MB",
            self.ring_typical_bytes as f64 / 1e6,
            self.ring_max_bytes as f64 / 1e6
        )
    }
}

fn flag(setting: Setting, value: &Value) -> Result<bool, SettingError> {
    value.as_bool().ok_or(SettingError::WrongType {
        key: setting.key(),
        expected: "Wahrheitswert",
    })
}

/// Herkunft im Sinne des Browsers: Schema `http` oder `https`, Name, wahlweise Port; kein
/// Pfad und kein Platzhalter (GW-015/AK6).
fn valid_origin(origin: &str) -> bool {
    let Some(rest) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
    else {
        return false;
    };
    !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

/// Leer oder eine HTTPS-Adresse (oder lokaler Test-Server über 127.0.0.1/localhost; DL-011/AK1).
fn valid_recommendations_url(url: &str) -> bool {
    if url.is_empty() {
        return true;
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://127.0.0.1"))
        .or_else(|| url.strip_prefix("http://localhost"));
    rest.is_some_and(|r| !r.is_empty())
}

/// Leer oder ein absoluter Pfad ohne `..` (DL-007/AK1, CMD-005/AK5).
fn valid_dir(dir: &str) -> bool {
    dir.is_empty() || (dir.starts_with('/') && !dir.split('/').any(|c| c == ".."))
}

/// Pfad eines Ordners aus dem Wert einer Einstellung, ohne Schrägstrich am Ende.
fn folder(setting: Setting, value: &Value) -> Result<String, SettingError> {
    let dir = value.as_str().ok_or(SettingError::WrongType {
        key: setting.key(),
        expected: "Text",
    })?;
    let dir = dir.trim();
    if !valid_dir(dir) {
        return Err(SettingError::WrongType {
            key: setting.key(),
            expected: "absoluter Pfad oder leer",
        });
    }
    let short = dir.trim_end_matches('/');
    Ok(if short.is_empty() { dir } else { short }.to_string())
}

fn check_range(setting: Setting, n: u64) -> Result<u64, SettingError> {
    match setting.range() {
        Some((min, max)) if n < min || n > max => Err(SettingError::OutOfRange {
            key: setting.key(),
            value: n.to_string(),
            min,
            max,
        }),
        _ => Ok(n),
    }
}

impl AppSettings {
    /// Setzt einen Wert nach Prüfung; ein abgelehnter Wert ändert nichts (RES-006/AK4).
    pub fn set(&mut self, setting: Setting, value: &Value) -> Result<(), SettingError> {
        let number = || {
            value.as_u64().ok_or(SettingError::WrongType {
                key: setting.key(),
                expected: "nicht negative Ganzzahl",
            })
        };
        match setting {
            Setting::RingLines => self.ring_lines = check_range(setting, number()?)?,
            Setting::LogSessionsKept => self.log_sessions_kept = check_range(setting, number()?)?,
            Setting::StopGraceMs => {
                self.stop_grace_ms = match value {
                    Value::Null => None,
                    _ => Some(check_range(setting, number()?)?),
                }
            }
            Setting::SessionLogs => self.session_logs = flag(setting, value)?,
            Setting::GatewayEnabled => self.gateway_enabled = flag(setting, value)?,
            Setting::GatewayRetryAfter => self.gateway_retry_after = flag(setting, value)?,
            Setting::GatewayAutostart => self.gateway_autostart = flag(setting, value)?,
            Setting::GatewayPort => {
                let n = check_range(setting, number()?)?;
                self.gateway_port = u16::try_from(n).unwrap_or(self.gateway_port)
            }
            Setting::GatewayDrainS => self.gateway_drain_s = check_range(setting, number()?)?,
            Setting::GatewayLoadS => self.gateway_load_s = check_range(setting, number()?)?,
            Setting::GatewayMinHoldS => self.gateway_min_hold_s = check_range(setting, number()?)?,
            Setting::GatewayMaxBodyMib => {
                self.gateway_max_body_mib = check_range(setting, number()?)?
            }
            Setting::GatewayIdleS => {
                self.gateway_idle_s = match value {
                    Value::Null => None,
                    _ => Some(check_range(setting, number()?)?),
                }
            }
            Setting::GatewayAllowedOrigins => {
                let wrong = SettingError::WrongType {
                    key: setting.key(),
                    expected: "Liste von Herkünften wie http://localhost:3000",
                };
                let list: Vec<String> =
                    serde_json::from_value(value.clone()).map_err(|_| wrong.clone())?;
                let list: Vec<String> = list
                    .iter()
                    .map(|o| o.trim().trim_end_matches('/').to_ascii_lowercase())
                    .filter(|o| !o.is_empty())
                    .collect();
                if !list.iter().all(|o| valid_origin(o)) {
                    return Err(wrong);
                }
                self.gateway_allowed_origins = list;
            }
            Setting::SetupGuide => {
                self.setup_guide =
                    serde_json::from_value(value.clone()).map_err(|_| SettingError::WrongType {
                        key: setting.key(),
                        expected: "guide, list oder hidden",
                    })?
            }
            Setting::UpdateSearch => {
                self.update_search =
                    serde_json::from_value(value.clone()).map_err(|_| SettingError::WrongType {
                        key: setting.key(),
                        expected: "unasked, allowed oder denied",
                    })?
            }
            Setting::Appearance => {
                self.appearance =
                    serde_json::from_value(value.clone()).map_err(|_| SettingError::WrongType {
                        key: setting.key(),
                        expected: "system, light oder dark",
                    })?
            }
            Setting::Interface => {
                self.interface =
                    serde_json::from_value(value.clone()).map_err(|_| SettingError::WrongType {
                        key: setting.key(),
                        expected: "new oder classic",
                    })?
            }
            Setting::GatewayFixedName | Setting::GatewayActiveName => {
                let name = value.as_str().ok_or(SettingError::WrongType {
                    key: setting.key(),
                    expected: "Text",
                })?;
                let (other_key, other) = if setting == Setting::GatewayFixedName {
                    (Setting::GatewayActiveName.key(), &self.gateway_active_name)
                } else {
                    (Setting::GatewayFixedName.key(), &self.gateway_fixed_name)
                };
                // GW-016/AK7: genauer Vergleich (GW-003/AK5); leer schaltet ab
                if !name.is_empty() && name == other.as_str() {
                    return Err(SettingError::NameTaken {
                        key: setting.key(),
                        name: name.to_string(),
                        other: other_key,
                    });
                }
                if setting == Setting::GatewayFixedName {
                    self.gateway_fixed_name = name.to_string();
                } else {
                    self.gateway_active_name = name.to_string();
                }
            }
            Setting::GatewayFixedTarget => {
                self.gateway_fixed_target = match value {
                    Value::Null => None,
                    _ => Some(serde_json::from_value(value.clone()).map_err(|_| {
                        SettingError::WrongType {
                            key: setting.key(),
                            expected: "Kennung eines Templates oder null",
                        }
                    })?),
                }
            }
            Setting::StallAfterS => self.stall_after_s = check_range(setting, number()?)?,
            Setting::StallGpuIdlePercent => {
                self.stall_gpu_idle_percent = check_range(setting, number()?)?
            }
            Setting::StallRestart => self.stall_restart = flag(setting, value)?,
            Setting::StallRestartWindowS => {
                self.stall_restart_window_s = check_range(setting, number()?)?
            }
            Setting::GpuReleaseToleranceMib => {
                self.gpu_release_tolerance_mib = check_range(setting, number()?)?
            }
            Setting::GpuReleaseWaitS => self.gpu_release_wait_s = check_range(setting, number()?)?,
            Setting::GpuReleaseOnTimeout => {
                self.gpu_release_on_timeout =
                    serde_json::from_value(value.clone()).map_err(|_| SettingError::WrongType {
                        key: setting.key(),
                        expected: "fail oder start",
                    })?
            }
            Setting::DownloadDir => {
                self.download_dir = folder(setting, value)?;
            }
            Setting::TemplateDir => {
                self.template_dir = folder(setting, value)?;
            }
            Setting::EngineModelDirs => {
                let map = value.as_object().ok_or(SettingError::WrongType {
                    key: setting.key(),
                    expected: "Engine-Art mit Pfad",
                })?;
                let mut dirs = BTreeMap::new();
                for (kind, dir) in map {
                    let dir = folder(setting, dir)?;
                    // ein leerer Pfad heißt: es gilt wieder der Modellordner
                    if !dir.is_empty() {
                        dirs.insert(kind.clone(), dir);
                    }
                }
                self.engine_model_dirs = dirs;
            }
            Setting::DownloadReserveGb => {
                self.download_reserve_gb = check_range(setting, number()?)?
            }
            Setting::RecommendationsUrl => {
                let raw = value.as_str().ok_or(SettingError::WrongType {
                    key: setting.key(),
                    expected: "HTTPS-Adresse oder leer",
                })?;
                let trimmed = raw.trim();
                if !valid_recommendations_url(trimmed) {
                    return Err(SettingError::WrongType {
                        key: setting.key(),
                        expected: "HTTPS-Adresse oder leer",
                    });
                }
                self.recommendations_url = trimmed.to_string();
            }
            Setting::AnalyticsRetentionDays => {
                self.analytics_retention_days = check_range(setting, number()?)?
            }
            Setting::AnalyticsIncludeUsage => self.analytics_include_usage = flag(setting, value)?,
        }
        Ok(())
    }

    /// Setzt eine Einstellung auf ihren Standard zurück (RES-006/AK5).
    pub fn reset(&mut self, setting: Setting) {
        let d = AppSettings::default();
        match setting {
            Setting::RingLines => self.ring_lines = d.ring_lines,
            Setting::SessionLogs => self.session_logs = d.session_logs,
            Setting::LogSessionsKept => self.log_sessions_kept = d.log_sessions_kept,
            Setting::StopGraceMs => self.stop_grace_ms = d.stop_grace_ms,
            Setting::SetupGuide => self.setup_guide = d.setup_guide,
            Setting::UpdateSearch => self.update_search = d.update_search,
            Setting::GatewayEnabled => self.gateway_enabled = d.gateway_enabled,
            Setting::GatewayPort => self.gateway_port = d.gateway_port,
            Setting::GatewayDrainS => self.gateway_drain_s = d.gateway_drain_s,
            Setting::GatewayLoadS => self.gateway_load_s = d.gateway_load_s,
            Setting::GatewayMinHoldS => self.gateway_min_hold_s = d.gateway_min_hold_s,
            Setting::GatewayIdleS => self.gateway_idle_s = d.gateway_idle_s,
            Setting::GatewayRetryAfter => self.gateway_retry_after = d.gateway_retry_after,
            Setting::GatewayAutostart => self.gateway_autostart = d.gateway_autostart,
            Setting::GatewayMaxBodyMib => self.gateway_max_body_mib = d.gateway_max_body_mib,
            Setting::GatewayAllowedOrigins => {
                self.gateway_allowed_origins = d.gateway_allowed_origins
            }
            Setting::Appearance => self.appearance = d.appearance,
            Setting::Interface => self.interface = d.interface,
            Setting::GatewayFixedName => self.gateway_fixed_name = d.gateway_fixed_name,
            Setting::GatewayFixedTarget => self.gateway_fixed_target = d.gateway_fixed_target,
            Setting::GatewayActiveName => self.gateway_active_name = d.gateway_active_name,
            Setting::StallAfterS => self.stall_after_s = d.stall_after_s,
            Setting::StallGpuIdlePercent => self.stall_gpu_idle_percent = d.stall_gpu_idle_percent,
            Setting::StallRestart => self.stall_restart = d.stall_restart,
            Setting::StallRestartWindowS => self.stall_restart_window_s = d.stall_restart_window_s,
            Setting::GpuReleaseToleranceMib => {
                self.gpu_release_tolerance_mib = d.gpu_release_tolerance_mib
            }
            Setting::GpuReleaseWaitS => self.gpu_release_wait_s = d.gpu_release_wait_s,
            Setting::GpuReleaseOnTimeout => self.gpu_release_on_timeout = d.gpu_release_on_timeout,
            Setting::DownloadDir => self.download_dir = d.download_dir,
            Setting::DownloadReserveGb => self.download_reserve_gb = d.download_reserve_gb,
            Setting::TemplateDir => self.template_dir = d.template_dir,
            Setting::EngineModelDirs => self.engine_model_dirs = d.engine_model_dirs,
            Setting::RecommendationsUrl => self.recommendations_url = d.recommendations_url,
            Setting::AnalyticsRetentionDays => {
                self.analytics_retention_days = d.analytics_retention_days
            }
            Setting::AnalyticsIncludeUsage => {
                self.analytics_include_usage = d.analytics_include_usage
            }
        }
    }

    pub fn estimate(&self) -> Estimate {
        Estimate {
            ring_typical_bytes: self.ring_lines.saturating_mul(TYPICAL_LINE_BYTES),
            ring_max_bytes: self.ring_lines.saturating_mul(MAX_LINE_BYTES),
        }
    }

    pub fn validate(&self) -> Result<(), SettingError> {
        check_range(Setting::RingLines, self.ring_lines)?;
        check_range(Setting::LogSessionsKept, self.log_sessions_kept)?;
        if let Some(g) = self.stop_grace_ms {
            check_range(Setting::StopGraceMs, g)?;
        }
        check_range(Setting::GatewayPort, u64::from(self.gateway_port))?;
        check_range(Setting::GatewayDrainS, self.gateway_drain_s)?;
        check_range(Setting::GatewayLoadS, self.gateway_load_s)?;
        check_range(Setting::GatewayMinHoldS, self.gateway_min_hold_s)?;
        check_range(Setting::GatewayMaxBodyMib, self.gateway_max_body_mib)?;
        if let Some(i) = self.gateway_idle_s {
            check_range(Setting::GatewayIdleS, i)?;
        }
        check_range(Setting::StallAfterS, self.stall_after_s)?;
        check_range(Setting::StallGpuIdlePercent, self.stall_gpu_idle_percent)?;
        check_range(Setting::StallRestartWindowS, self.stall_restart_window_s)?;
        check_range(
            Setting::GpuReleaseToleranceMib,
            self.gpu_release_tolerance_mib,
        )?;
        check_range(Setting::GpuReleaseWaitS, self.gpu_release_wait_s)?;
        check_range(Setting::DownloadReserveGb, self.download_reserve_gb)?;
        check_range(
            Setting::AnalyticsRetentionDays,
            self.analytics_retention_days,
        )?;
        let dirs = [
            (Setting::DownloadDir, &self.download_dir),
            (Setting::TemplateDir, &self.template_dir),
        ]
        .into_iter()
        .chain(
            self.engine_model_dirs
                .values()
                .map(|d| (Setting::EngineModelDirs, d)),
        );
        for (setting, dir) in dirs {
            if !valid_dir(dir) {
                return Err(SettingError::WrongType {
                    key: setting.key(),
                    expected: "absoluter Pfad oder leer",
                });
            }
        }
        if !valid_recommendations_url(&self.recommendations_url) {
            return Err(SettingError::WrongType {
                key: Setting::RecommendationsUrl.key(),
                expected: "HTTPS-Adresse oder leer",
            });
        }
        if !self.gateway_fixed_name.is_empty()
            && self.gateway_fixed_name == self.gateway_active_name
        {
            return Err(SettingError::NameTaken {
                key: Setting::GatewayFixedName.key(),
                name: self.gateway_fixed_name.clone(),
                other: Setting::GatewayActiveName.key(),
            });
        }
        Ok(())
    }

    pub fn from_toml(text: &str) -> Result<AppSettings, SettingError> {
        let s: AppSettings = toml::from_str(text).map_err(|e| SettingError::File(e.to_string()))?;
        s.validate()?;
        Ok(s)
    }

    pub fn to_toml(&self) -> Result<String, SettingError> {
        toml::to_string(self).map_err(|e| SettingError::File(e.to_string()))
    }
}
