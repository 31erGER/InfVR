//! Einstellungen für Grenzen von Verlauf und Protokollen (RES-006), Modell-Endpunkt
//! (GW-012) und Erscheinungsbild (UI-001).
//!
//! Grenzen werden in greifbaren Größen geführt (Zeilen, Sitzungen, Sekunden); den daraus
//! zu erwartenden Bedarf rechnet [`AppSettings::estimate`] aus (RES-006/AK2, RES-001/AK5).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Höchstlänge einer Zeile im Ringspeicher; muss zum Dienst passen.
pub const MAX_LINE_BYTES: u64 = 1_024;
/// Annahme für eine typische Zeile der Engine-Ausgabe.
pub const TYPICAL_LINE_BYTES: u64 = 120;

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
    /// Abarbeitungsfrist laufender Anfragen vor einem Wechsel (GW-006/AK3)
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
}

impl Setting {
    pub const ALL: [Setting; 17] = [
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
            Setting::SessionLogs
            | Setting::SetupGuide
            | Setting::UpdateSearch
            | Setting::GatewayEnabled
            | Setting::GatewayRetryAfter
            | Setting::GatewayAutostart
            | Setting::GatewayAllowedOrigins
            | Setting::Appearance => None,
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
