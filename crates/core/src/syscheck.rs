//! Systemprüfung (START-005): beantwortet „Warum geht es nicht?".
//!
//! Die Kernlogik bewertet erhobene Fakten und formuliert je Punkt ein Ergebnis und bei
//! einem Mangel einen Satz zur Abhilfe (AK1). Die Fakten erhebt der Dienst; weil sie hier
//! als Daten hereinkommen, ist die Prüfung gegen eine simulierte Umgebung testbar (AK5).
//! Oberfläche und Befehl zeigen denselben Bericht (AK4); sein Text enthält keine
//! Geheimnisse, weil die Fakten keine enthalten (AK3).

use serde::{Deserialize, Serialize};

use crate::prereq::{PendingGroup, PrereqResult, PrereqStatus};
use crate::recipe::Purpose;
use crate::telemetry::{GpuSample, GpuVendor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CheckStatus {
    Ok,
    /// Hinweis ohne Mangel
    Info,
    /// eingeschränkt nutzbar
    Warning,
    /// verhindert den Betrieb
    Error,
}

/// Ein geprüfter Punkt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct CheckItem {
    /// Bereich: GPU, Engines, Voraussetzungen, Verzeichnisse, Ports, Schlüsselbund, Betriebsart
    pub area: String,
    pub title: String,
    pub status: CheckStatus,
    pub detail: String,
    /// ein Satz zur Abhilfe, bei jedem Mangel (AK1)
    pub remedy: Option<String>,
    /// Knopf „Installieren“ (START-008/AK2) oder eine andere Abhilfe im Terminal (AK9)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fix: Option<FixAction>,
    /// Knopf, der zu einer Ansicht der Oberfläche führt (START-008/AK9)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub view: Option<ViewLink>,
}

/// Verweis auf eine Ansicht der Oberfläche, etwa `engines` (START-008/AK9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ViewLink {
    /// Kennung der Ansicht
    pub view: String,
    /// Beschriftung des Knopfs
    pub label: String,
}

/// `FixAction::engine` der Abhilfen, die die Rechnerprüfung selbst anbietet (START-008/AK9).
pub const HOST_FIX: &str = "rechner";
/// Wechselt nur, wenn die Docker Engine der Distribution erreichbar ist.
const DOCKER_ENGINE: &str = "docker --context default version && docker context use default";
const DOCKER_ENGINE_GROUP: &str = "sudo usermod -aG docker \"$USER\" && docker context use default && echo 'Gruppe docker gesetzt und Kontext umgestellt. Bitte neu anmelden, danach erneut prüfen.'";
const DOCKER_GROUP: &str = "sudo usermod -aG docker \"$USER\" && echo 'Gruppe docker gesetzt. Erneut prüfen; InfVR nennt dann den nächsten Schritt.'";
const DOCKER_START: &str = "sudo systemctl start docker";

/// Bereich für Voraussetzungen nicht installierter Engines und ungenutzter Varianten (E-044).
pub const OTHER_PREREQ_AREA: &str = "Weitere Engines & Varianten";

/// Installationsbefehl einer Voraussetzung, den ein Knopf in einem Terminal ausführt
/// (START-008). Die Anfrage dafür nennt nur Engine und Voraussetzung (AK4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct FixAction {
    /// Art der Engine (Adapter), für Abhilfen der Rechnerprüfung [`HOST_FIX`]
    pub engine: String,
    /// Kennung der Voraussetzung im Rezept bzw. der Abhilfe
    pub prereq: String,
    /// Beschriftung des Knopfs
    pub label: String,
    /// angezeigter Befehl
    pub command: String,
    /// Grund, warum der Knopf gesperrt ist (AK5); `None`: verfügbar
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unavailable: Option<String>,
}

/// Bericht der Systemprüfung; `text` ist die kopierbare Fassung (AK3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SystemReport {
    pub items: Vec<CheckItem>,
    pub text: String,
}

impl SystemReport {
    /// Gibt es einen Punkt, der den Betrieb verhindert?
    pub fn has_errors(&self) -> bool {
        self.items.iter().any(|i| i.status == CheckStatus::Error)
    }
}

/// Eine Gerätedatei der GPU im Container (AK2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceFact {
    pub path: String,
    /// für den Benutzer des Dienstes les- und schreibbar
    pub accessible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineFact {
    pub name: String,
    /// Bezeichnung des Adapters
    pub kind: String,
    pub version: String,
    pub program: String,
    pub program_found: bool,
    /// läuft die Installation in einem Container?
    pub is_container: bool,
    /// Zahl der Parameter des zwischengespeicherten Schemas; `None`: noch nicht ermittelt
    pub schema_params: Option<usize>,
}

/// Voraussetzungen einer Engine-Art laut ihrem Rezept (ENG-015), auch ohne Installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrereqFact {
    /// Bezeichnung des Adapters
    pub engine: String,
    /// Art des Adapters, für den Knopf „Installieren“ (START-008/AK4)
    pub kind: String,
    /// ist mindestens eine Installation dieser Engine eingerichtet? (E-044)
    pub installed: bool,
    /// Kennungen der eingerichteten Rezept-Varianten (leer bei externen Installationen)
    pub installed_variants: Vec<String>,
    pub results: Vec<PrereqCheck>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrereqCheck {
    pub result: PrereqResult,
    /// wofür die Voraussetzung gilt; leer heißt für Registrieren und Bezug
    pub needed_for: Vec<Purpose>,
    /// Kennungen der Varianten im Rezept; leer heißt für alle
    pub variant_ids: Vec<String>,
    /// Bezeichnungen der Varianten, für deren Bezug sie gilt; leer heißt für alle
    /// (START-008/AK1)
    pub variants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirFact {
    pub title: String,
    /// Variable, mit der das Verzeichnis verlegt wird
    pub variable: String,
    pub path: String,
    pub writable: bool,
    /// Meldung des Betriebssystems, falls nicht beschreibbar
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortFact {
    /// wofür der Port gebraucht wird
    pub title: String,
    pub port: u16,
    /// wer dort lauscht; `None`: frei
    pub occupied_by: Option<String>,
    /// belegt vom eigenen laufenden Server
    pub own: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretStoreFact {
    pub description: String,
    pub available: bool,
    /// Werte überdauern einen Neustart
    pub persistent: bool,
    pub error: Option<String>,
}

/// Zustand des nativen Docker-Kontexts `default`, wenn Docker Desktop aktiv ist (E-044).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultContext {
    /// `docker --context default version` antwortet erfolgreich
    Available,
    /// Socket vorhanden, aber ohne Zugriff (Gruppe `docker`)
    PermissionDenied,
    /// Dienst läuft nicht oder nicht eingerichtet
    Unavailable(String),
}

/// Eine Container-Laufzeit, wie die Prüfung sie vorfand (START-007/AK2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeFact {
    pub program: String,
    /// Version des Servers der Laufzeit, wenn erreichbar
    pub version: Option<String>,
    /// Grund, wenn nicht gefunden oder nicht erreichbar
    pub error: Option<String>,
    /// Betriebssystem der Laufzeit, um Docker Desktop zu erkennen
    pub operating_system: Option<String>,
    /// Gruppe docker, die eingetragen ist, aber noch nicht gilt (START-008/AK10)
    pub pending_group: Option<PendingGroup>,
    /// Zustand des nativen Kontexts `default`, nur bei Docker Desktop erhoben (E-044)
    pub default_context: Option<DefaultContext>,
}

/// Ein Anschluss einer GPU (START-007/AK3): `/sys/class/drm/card<N>-<Anschluss>/status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayFact {
    /// etwa `card1`
    pub card: String,
    /// etwa `DP-1`
    pub connector: String,
    pub connected: bool,
}

/// Freier Platz eines Zielverzeichnisses (START-007/AK4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceFact {
    pub title: String,
    pub path: String,
    pub free_bytes: Option<u64>,
}

/// Tatsachen des Rechners für Engines im Container (START-007, Spec v1.10 §5.2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostFacts {
    /// `uname -r`
    pub kernel: Option<String>,
    pub runtimes: Vec<RuntimeFact>,
    /// alle Anschlüsse aller GPUs; leer, wenn keine Einträge gefunden wurden
    pub displays: Vec<DisplayFact>,
    pub space: Vec<SpaceFact>,
}

/// Bildschirme je GPU aus den Einträgen des sysfs: Name `card<N>-<Anschluss>`, Inhalt der
/// Datei `status` (`connected`, `disconnected`). Woran Bildschirme am Zielrechner sicher zu
/// erkennen sind, ist dort zu belegen (DEV-007).
pub fn displays_from(entries: &[(String, String)]) -> Vec<DisplayFact> {
    let mut out: Vec<DisplayFact> = entries
        .iter()
        .filter_map(|(name, status)| {
            let rest = name.strip_prefix("card")?;
            let (num, connector) = rest.split_once('-')?;
            if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            Some(DisplayFact {
                card: format!("card{num}"),
                connector: connector.to_string(),
                connected: status.trim() == "connected",
            })
        })
        .collect();
    out.sort_by(|a, b| (&a.card, &a.connector).cmp(&(&b.card, &b.connector)));
    out
}

/// Läuft die Laufzeit in einer virtuellen Maschine ohne die Gerätedateien des Rechners?
fn docker_desktop(os: &str) -> bool {
    os.contains("Docker Desktop")
}

/// Punkt zu einer Container-Laufzeit (START-007/AK2, START-008/AK9, E-044).
pub(crate) fn runtime_item(
    rt: &RuntimeFact,
    has_container_engine: bool,
    unavailable: Option<&str>,
) -> CheckItem {
    let area = "Rechner";
    let title = format!("Container-Laufzeit {}", rt.program);
    match (&rt.version, &rt.error) {
        (Some(v), _) => {
            let os = rt.operating_system.clone().unwrap_or_default();
            if docker_desktop(&os) {
                let status = if has_container_engine {
                    CheckStatus::Warning
                } else {
                    CheckStatus::Info
                };
                let base_detail = format!(
                    "Version {v}, ohne Administratorrechte erreichbar · {os}: virtuelle Maschine ohne die Gerätedateien des Rechners"
                );
                let mut entry = match &rt.default_context {
                    None | Some(DefaultContext::Available) => {
                        let mut e = item(
                            area,
                            title,
                            status,
                            base_detail,
                            Some("Docker Engine der Distribution verwenden (etwa `docker context use default`); Docker Desktop reicht die GPU nicht durch.".into()),
                        );
                        // START-008/AK9
                        e.fix = Some(host_fix(
                            unavailable,
                            "docker-engine",
                            "Zur Docker Engine wechseln",
                            DOCKER_ENGINE,
                        ));
                        e
                    }
                    Some(DefaultContext::PermissionDenied) => {
                        if let Some(group) = &rt.pending_group {
                            item(
                                area,
                                title,
                                status,
                                format!("{base_detail} · Kontext default: {}", group.detail()),
                                Some(format!(
                                    "{} Danach `docker context use default` ausführen.",
                                    group.remedy()
                                )),
                            )
                        } else {
                            let mut e = item(
                                area,
                                title,
                                status,
                                format!("{base_detail} · native Docker Engine auf Kontext default ohne Benutzerzugriff"),
                                Some("Zur Gruppe docker hinzufügen und auf die Docker Engine der Distribution wechseln (`docker context use default`); Docker Desktop reicht die GPU nicht durch.".into()),
                            );
                            e.fix = Some(host_fix(
                                unavailable,
                                "docker-engine-gruppe",
                                "Gruppe docker & wechseln",
                                DOCKER_ENGINE_GROUP,
                            ));
                            e
                        }
                    }
                    Some(DefaultContext::Unavailable(reason)) => {
                        let lower = reason.to_lowercase();
                        if lower.contains("is the docker daemon running")
                            && !lower.contains("desktop")
                        {
                            let mut e = item(
                                area,
                                title,
                                status,
                                format!(
                                    "{base_detail} · native Docker Engine im Kontext default läuft nicht"
                                ),
                                Some(format!(
                                    "Docker Desktop reicht die GPU nicht durch. Den Dienst Docker der Distribution starten (`{DOCKER_START}`) und danach `docker context use default` ausführen; ist sie nicht installiert, siehe https://docs.docker.com/engine/install/."
                                )),
                            );
                            e.fix = Some(host_fix(
                                unavailable,
                                "docker-starten",
                                "Docker starten",
                                DOCKER_START,
                            ));
                            e
                        } else {
                            item(
                                area,
                                title,
                                status,
                                format!("{base_detail} · im Kontext default ist keine native Docker Engine erreichbar"),
                                Some("Docker Desktop reicht die GPU nicht durch. Die Docker Engine der Distribution einrichten (https://docs.docker.com/engine/install/) und danach `docker context use default` ausführen.".into()),
                            )
                        }
                    }
                };
                entry.status = status;
                entry
            } else {
                item(
                    area,
                    title,
                    CheckStatus::Ok,
                    format!(
                        "Version {v}, ohne Administratorrechte erreichbar{}",
                        if os.is_empty() {
                            String::new()
                        } else {
                            format!(" · {os}")
                        }
                    ),
                    None,
                )
            }
        }
        (None, error) => {
            let error = error.clone().unwrap_or_default();
            let not_found = error.contains("nicht gefunden");
            let mut entry = item(
                area,
                title,
                if not_found {
                    CheckStatus::Info
                } else {
                    CheckStatus::Warning
                },
                if not_found {
                    "nicht gefunden – nur für Engines im Container nötig".to_string()
                } else {
                    format!("nicht erreichbar: {error}")
                },
                Some(if not_found {
                    "Docker oder Podman nach der Anleitung der Distribution einrichten; InfVR installiert die Laufzeit nicht.".to_string()
                } else {
                    format!(
                        "Benutzer des Dienstes Zugriff auf {} geben (etwa Gruppe docker: `sudo usermod -aG docker $USER`), danach erneut prüfen; InfVR nennt dann den nächsten Schritt.",
                        rt.program
                    )
                }),
            );
            // START-008/AK9: Docker erreichbar machen
            let lower = error.to_lowercase();
            if is_docker(&rt.program) && !not_found {
                if lower.contains("permission denied")
                    && let Some(group) = &rt.pending_group
                {
                    entry.detail = group.detail();
                    entry.remedy = Some(group.remedy());
                } else if lower.contains("permission denied") {
                    entry.fix = Some(host_fix(
                        unavailable,
                        "docker-gruppe",
                        "Zur Gruppe docker hinzufügen",
                        DOCKER_GROUP,
                    ));
                } else if lower.contains("is the docker daemon running")
                    && !lower.contains("desktop")
                {
                    entry.remedy = Some(format!(
                        "Den Dienst Docker der Distribution starten (`{DOCKER_START}`)."
                    ));
                    entry.fix = Some(host_fix(
                        unavailable,
                        "docker-starten",
                        "Docker starten",
                        DOCKER_START,
                    ));
                }
            }
            entry
        }
    }
}

fn host_items(facts: &SystemFacts, out: &mut Vec<CheckItem>) {
    let host = &facts.host;
    let area = "Rechner";
    // START-007/AK1
    out.push(match &host.kernel {
        Some(k) => item(area, "Kernel", CheckStatus::Ok, k.clone(), None),
        None => item(area, "Kernel", CheckStatus::Info, "nicht ermittelbar", None),
    });
    // START-007/AK7
    if facts.container {
        out.push(item(
            area,
            "Engines im Container",
            CheckStatus::Info,
            "Der Dienst läuft selbst in einem Container; Engine-Container startet er dort nicht",
            Some(
                "Für Engines im Container den Server-Modus ohne Container verwenden (eigenständiges Programm)."
                    .into(),
            ),
        ));
    }
    // START-007/AK2, E-044
    let has_container_engine = facts.engines.iter().any(|e| e.is_container);
    for rt in &host.runtimes {
        out.push(runtime_item(
            rt,
            has_container_engine,
            facts.fix_unavailable.as_deref(),
        ));
    }
    // START-007/AK3
    if host.displays.is_empty() {
        out.push(item(
            area,
            "Bildschirme",
            CheckStatus::Info,
            "keine Anschlüsse im sysfs gefunden",
            None,
        ));
    }
    let mut cards: Vec<&str> = host.displays.iter().map(|d| d.card.as_str()).collect();
    cards.dedup();
    for card in cards {
        let connected: Vec<&str> = host
            .displays
            .iter()
            .filter(|d| d.card == card && d.connected)
            .map(|d| d.connector.as_str())
            .collect();
        out.push(item(
            area,
            format!("Bildschirm an {card}"),
            CheckStatus::Ok,
            if connected.is_empty() {
                "kein Bildschirm angeschlossen".to_string()
            } else {
                format!("angeschlossen an {}", connected.join(", "))
            },
            None,
        ));
    }
    // START-007/AK4
    for s in &host.space {
        out.push(item(
            area,
            format!("Freier Platz · {}", s.title),
            if s.free_bytes.is_some() {
                CheckStatus::Ok
            } else {
                CheckStatus::Info
            },
            format!(
                "{}: {}",
                s.path,
                s.free_bytes.map_or_else(
                    || "nicht ermittelbar".into(),
                    |b| format!("{} frei", gib(b))
                )
            ),
            None,
        ));
    }
}

/// Alles, was die Systemprüfung über den Rechner wissen muss.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemFacts {
    /// z. B. „Desktop-Paket"
    pub mode: String,
    pub version: String,
    pub container: bool,
    pub gpus: Vec<GpuSample>,
    /// Hinweise der Telemetrie, z. B. warum eine Quelle fehlt
    pub gpu_notes: Vec<String>,
    /// Gerätedateien der GPU, nur im Container erhoben
    pub devices: Vec<DeviceFact>,
    pub engines: Vec<EngineFact>,
    pub prerequisites: Vec<PrereqFact>,
    pub dirs: Vec<DirFact>,
    pub ports: Vec<PortFact>,
    pub secrets: SecretStoreFact,
    /// Kernel, Container-Laufzeit, Bildschirme, freier Platz (START-007)
    pub host: HostFacts,
    /// Grund, warum kein Terminal für Installationsbefehle geöffnet werden kann
    /// (START-008/AK5); `None`: möglich
    pub fix_unavailable: Option<String>,
}

fn item(
    area: &str,
    title: impl Into<String>,
    status: CheckStatus,
    detail: impl Into<String>,
    remedy: Option<String>,
) -> CheckItem {
    CheckItem {
        area: area.into(),
        title: title.into(),
        status,
        detail: detail.into(),
        remedy,
        fix: None,
        view: None,
    }
}

/// Abhilfe der Rechnerprüfung im Terminal (START-008/AK9).
fn host_fix(unavailable: Option<&str>, id: &str, label: &str, command: &str) -> FixAction {
    FixAction {
        engine: HOST_FIX.into(),
        prereq: id.into(),
        label: label.into(),
        command: command.into(),
        unavailable: unavailable.map(str::to_string),
    }
}

/// Knopf mit dem Befehl der Distribution zu einer fehlenden Voraussetzung (START-008/AK2).
fn prereq_fix(kind: &str, p: &PrereqResult, unavailable: Option<&str>) -> Option<FixAction> {
    p.command.as_ref().map(|command| FixAction {
        engine: kind.to_string(),
        prereq: p.id.clone(),
        label: "Installieren".into(),
        command: command.clone(),
        unavailable: unavailable.map(str::to_string),
    })
}

/// Eine fehlende Voraussetzung an ihrer Variante im Assistenten oder Dialog (START-003/AK7, ENG-014/AK2).
pub fn missing_item(kind: &str, p: &PrereqResult, unavailable: Option<&str>) -> CheckItem {
    let mut detail = match p.status {
        PrereqStatus::Outdated => "passt nicht",
        _ => "fehlt",
    }
    .to_string();
    if let Some(found) = &p.found {
        detail.push_str(&format!(", gefunden {found}"));
    }
    if let Some(required) = &p.required {
        detail.push_str(&format!(", verlangt {required}"));
    }
    let mut entry = item(
        "Voraussetzungen",
        p.title.clone(),
        if p.blocking {
            CheckStatus::Error
        } else {
            CheckStatus::Warning
        },
        detail,
        p.hint.clone(),
    );
    entry.fix = prereq_fix(kind, p, unavailable);
    entry
}

fn view(view: &str, label: &str) -> Option<ViewLink> {
    Some(ViewLink {
        view: view.into(),
        label: label.into(),
    })
}

/// Programm `docker`, auch mit Pfad.
fn is_docker(program: &str) -> bool {
    program.rsplit('/').next() == Some("docker")
}

pub(crate) fn gib(bytes: u64) -> String {
    let tenths = bytes.saturating_mul(10) / (1024 * 1024 * 1024);
    format!("{},{} GiB", tenths / 10, tenths % 10)
}

pub(crate) fn vendor_name(v: GpuVendor) -> &'static str {
    match v {
        GpuVendor::Amd => "AMD",
        GpuVendor::Nvidia => "NVIDIA",
        GpuVendor::Simulated => "simuliert",
    }
}

fn gpu_items(facts: &SystemFacts, out: &mut Vec<CheckItem>) {
    const AREA: &str = "GPU";
    for gpu in &facts.gpus {
        let memory = gpu
            .vram_total_bytes
            .map_or_else(|| "Speicher nicht verfügbar".to_string(), gib);
        out.push(item(
            AREA,
            format!("GPU {}", gpu.index),
            CheckStatus::Ok,
            format!("{} · {} · {memory}", gpu.name, vendor_name(gpu.vendor)),
            None,
        ));
    }
    if facts.gpus.is_empty() {
        let mut detail = "keine GPU erkannt".to_string();
        for note in &facts.gpu_notes {
            detail.push_str(&format!(" ({note})"));
        }
        let remedy = if facts.container {
            "Den Container mit dem Profil der GPU starten (--profile amd oder --profile nvidia); mit dem Profil cpu gibt es keine GPU."
        } else {
            "Treiber der GPU prüfen; ohne GPU laufen nur Engines und Modelle, die auf der CPU rechnen."
        };
        out.push(item(
            AREA,
            "Erkennung",
            CheckStatus::Warning,
            detail,
            Some(remedy.into()),
        ));
    }
    if !facts.container {
        return;
    }
    // AK2: Im Container müssen die Geräte durchgereicht und zugänglich sein.
    if facts.devices.is_empty() {
        out.push(item(
            AREA,
            "Geräte im Container",
            CheckStatus::Warning,
            "keine GPU-Geräte durchgereicht",
            Some("Mit --profile amd oder --profile nvidia starten; das Profil cpu reicht keine Geräte durch.".into()),
        ));
    }
    for device in &facts.devices {
        if device.accessible {
            out.push(item(
                AREA,
                device.path.clone(),
                CheckStatus::Ok,
                "durchgereicht und für den Benutzer des Dienstes zugänglich",
                None,
            ));
        } else {
            out.push(item(
                AREA,
                device.path.clone(),
                CheckStatus::Error,
                "durchgereicht, aber für den Benutzer des Dienstes nicht zugänglich",
                Some("Den Container neu starten; der Startschritt übernimmt die Gruppen der Geräte. Bleibt es dabei, siehe docs/fehlersuche.md, Abschnitt GPU.".into()),
            ));
        }
    }
}

fn engine_items(facts: &SystemFacts, out: &mut Vec<CheckItem>) {
    if facts.engines.is_empty() {
        let mut entry = item(
            "Engines",
            "Installationen",
            CheckStatus::Info,
            "noch keine Engine eingerichtet",
            Some("Unter „Engines“ eine Engine installieren oder eine vorhandene eintragen.".into()),
        );
        // START-008/AK9
        entry.view = view("engines", "Engine einrichten");
        out.push(entry);
    }
    for engine in &facts.engines {
        let title = format!("{} ({})", engine.name, engine.kind);
        if !engine.program_found {
            let mut entry = item(
                "Engines",
                title.clone(),
                CheckStatus::Error,
                format!("Programm {} nicht gefunden", engine.program),
                Some("Die Installation unter „Engines“ entfernen und neu eintragen oder die Engine neu installieren.".into()),
            );
            entry.view = view("engines", "Zu den Engines");
            out.push(entry);
        } else {
            let schema = engine.schema_params.map_or_else(
                || "Schema noch nicht ermittelt".to_string(),
                |n| format!("Schema lesbar ({n} Parameter)"),
            );
            out.push(item(
                "Engines",
                title.clone(),
                CheckStatus::Ok,
                format!("Version {} · {schema}", engine.version),
                None,
            ));
        }
    }
}

fn prereq_items(facts: &SystemFacts, out: &mut Vec<CheckItem>) {
    let mut other = Vec::new();
    for group in &facts.prerequisites {
        for check in &group.results {
            let p = &check.result;
            let variant_matches = check.variant_ids.is_empty()
                || group.installed_variants.is_empty()
                || check
                    .variant_ids
                    .iter()
                    .any(|id| group.installed_variants.iter().any(|iv| iv == id));
            let relevant = group.installed && variant_matches;
            let hint_only = p.severity == crate::prereq::Severity::Hint || !p.checked;
            // START-008/AK1 (E-044): Mangel (rot) nur bei installierter Engine auf jedem Weg,
            // Warnung (gelb) bei relevanter blockierender Voraussetzung; Hinweise, Ungeprüftes
            // sowie nicht installierte Engines / ungenutzte Varianten bleiben Hinweis (Info).
            let every_way = check.variants.is_empty()
                && check.variant_ids.is_empty()
                && (check.needed_for.is_empty() || check.needed_for.contains(&Purpose::Start));
            let lack = if !relevant || hint_only {
                CheckStatus::Info
            } else if p.blocking && every_way {
                CheckStatus::Error
            } else {
                CheckStatus::Warning
            };
            let (status, word) = match p.status {
                PrereqStatus::Present => (CheckStatus::Ok, "vorhanden"),
                PrereqStatus::Missing => (lack, "fehlt"),
                PrereqStatus::Outdated => (lack, "passt nicht"),
                PrereqStatus::Unverifiable => (CheckStatus::Info, "nicht prüfbar"),
            };
            let mut detail = word.to_string();
            if let Some(found) = &p.found {
                detail.push_str(&format!(", gefunden {found}"));
            }
            if let Some(required) = &p.required {
                detail.push_str(&format!(", verlangt {required}"));
            }
            detail.push_str(match check.needed_for.as_slice() {
                [Purpose::Install] => " · nötig für die Installation über InfVR",
                [Purpose::Register] => " · nötig für eine selbst installierte Engine",
                [Purpose::Start] => " · nötig für den Start",
                _ => "",
            });
            if !check.variants.is_empty() {
                let names: Vec<String> = check.variants.iter().map(|v| format!("„{v}“")).collect();
                detail.push_str(&format!(
                    ", nur {} {}",
                    if names.len() == 1 {
                        "Variante"
                    } else {
                        "Varianten"
                    },
                    names.join(", ")
                ));
            }
            // START-007/AK5: Schwere, Prüfstand, Quelle
            if p.severity == crate::prereq::Severity::Hint {
                detail.push_str(" · Hinweis");
            }
            if !p.checked {
                detail.push_str(" · Angabe ungeprüft");
            }
            if !p.source.is_empty() {
                detail.push_str(&format!(" · Quelle: {}", p.source));
            }
            let remedy = p.status.blocks().then(|| {
                p.hint.clone().unwrap_or_else(|| {
                    format!(
                        "{} installieren bzw. aktualisieren; siehe Rezept der Engine.",
                        p.title
                    )
                })
            });
            let area = if relevant {
                "Voraussetzungen"
            } else {
                OTHER_PREREQ_AREA
            };
            let mut entry = item(
                area,
                format!("{} · {}", group.engine, p.title),
                status,
                detail,
                remedy,
            );
            // START-008/AK2, AK5: Knopf mit dem Befehl der Distribution
            entry.fix = prereq_fix(&group.kind, p, facts.fix_unavailable.as_deref());
            if relevant {
                out.push(entry);
            } else {
                other.push(entry);
            }
        }
    }
    out.extend(other);
}

fn dir_items(facts: &SystemFacts, out: &mut Vec<CheckItem>) {
    for dir in &facts.dirs {
        if dir.writable {
            out.push(item(
                "Verzeichnisse",
                dir.title.clone(),
                CheckStatus::Ok,
                format!("{} · beschreibbar", dir.path),
                None,
            ));
        } else {
            let cause = dir.error.as_deref().unwrap_or("nicht beschreibbar");
            out.push(item(
                "Verzeichnisse",
                dir.title.clone(),
                CheckStatus::Error,
                format!("{} · {cause}", dir.path),
                Some(format!(
                    "Schreibrechte für {} geben oder {} auf einen beschreibbaren Ordner setzen.",
                    dir.path, dir.variable
                )),
            ));
        }
    }
}

fn port_items(facts: &SystemFacts, out: &mut Vec<CheckItem>) {
    for port in &facts.ports {
        let title = format!("{} ({})", port.port, port.title);
        match &port.occupied_by {
            None => out.push(item("Ports", title, CheckStatus::Ok, "frei", None)),
            Some(_) if port.own => out.push(item(
                "Ports",
                title,
                CheckStatus::Ok,
                "belegt vom laufenden Server dieser Anwendung",
                None,
            )),
            Some(owner) => out.push(item(
                "Ports",
                title,
                CheckStatus::Warning,
                format!("belegt von {owner}"),
                Some(format!(
                    "Das andere Programm beenden oder in InfVR einen anderen Port als {} wählen.",
                    port.port
                )),
            )),
        }
    }
}

fn secret_items(facts: &SystemFacts, out: &mut Vec<CheckItem>) {
    let s = &facts.secrets;
    if !s.available {
        let cause = s.error.as_deref().unwrap_or("nicht verfügbar");
        out.push(item(
            "Schlüsselbund",
            s.description.clone(),
            CheckStatus::Warning,
            format!("{cause}; geheime Werte wie ein Zugangstoken lassen sich nicht hinterlegen"),
            Some("Einen Schlüsselbund-Dienst einrichten (z. B. gnome-keyring oder KWallet) und neu anmelden; nichts wird ersatzweise im Klartext gespeichert.".into()),
        ));
    } else if !s.persistent {
        out.push(item(
            "Schlüsselbund",
            s.description.clone(),
            CheckStatus::Info,
            "kein Schlüsselbund; in der Oberfläche eingegebene geheime Werte gelten nur bis zum Neustart",
            Some("Geheime Werte von außen mitgeben, z. B. HF_TOKEN als Umgebungsvariable oder als Geheimnis-Datei unter /run/secrets (README, Installation, Weg Container).".into()),
        ));
    } else {
        out.push(item(
            "Schlüsselbund",
            s.description.clone(),
            CheckStatus::Ok,
            "verfügbar",
            None,
        ));
    }
}

fn symbol(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Ok => "[ok]     ",
        CheckStatus::Info => "[Hinweis]",
        CheckStatus::Warning => "[Warnung]",
        CheckStatus::Error => "[FEHLER] ",
    }
}

fn render(facts: &SystemFacts, items: &[CheckItem]) -> String {
    let mut text = format!("InfVR {} – Systemprüfung\n", facts.version);
    let mut area = "";
    for i in items {
        if i.area != area {
            area = &i.area;
            text.push_str(&format!("\n{area}\n"));
        }
        text.push_str(&format!(
            "  {} {}: {}\n",
            symbol(i.status),
            i.title,
            i.detail
        ));
        if let Some(remedy) = &i.remedy {
            text.push_str(&format!("            Abhilfe: {remedy}\n"));
        }
    }
    let count = |s| items.iter().filter(|i| i.status == s).count();
    text.push_str(&format!(
        "\nErgebnis: {} Fehler, {} Warnungen\n",
        count(CheckStatus::Error),
        count(CheckStatus::Warning)
    ));
    text
}

/// Bewertet die Fakten und formuliert den Bericht.
pub fn report(facts: &SystemFacts) -> SystemReport {
    let mut items = vec![item(
        "Betriebsart",
        facts.mode.clone(),
        CheckStatus::Ok,
        format!(
            "InfVR {}{}",
            facts.version,
            if facts.container {
                " · im Container"
            } else {
                ""
            }
        ),
        None,
    )];
    gpu_items(facts, &mut items);
    host_items(facts, &mut items);
    engine_items(facts, &mut items);
    prereq_items(facts, &mut items);
    dir_items(facts, &mut items);
    port_items(facts, &mut items);
    secret_items(facts, &mut items);
    let text = render(facts, &items);
    SystemReport { items, text }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    fn healthy() -> SystemFacts {
        SystemFacts {
            mode: "Desktop-Paket".into(),
            version: "0.1.0".into(),
            container: false,
            gpus: vec![GpuSample {
                index: 0,
                vendor: GpuVendor::Amd,
                name: "Radeon AI PRO R9700".into(),
                vram_used_bytes: Some(0),
                vram_total_bytes: Some(32 * 1024 * 1024 * 1024),
                utilization_pct: None,
                temperature_c: None,
                power_w: None,
            }],
            gpu_notes: vec![],
            devices: vec![],
            engines: vec![EngineFact {
                name: "vLLM".into(),
                kind: "vLLM".into(),
                version: "0.34.0".into(),
                program: "/opt/vllm/bin/vllm".into(),
                program_found: true,
                is_container: false,
                schema_params: Some(212),
            }],
            prerequisites: vec![PrereqFact {
                engine: "vLLM".into(),
                kind: "vllm".into(),
                installed: true,
                installed_variants: vec![],
                results: vec![PrereqCheck {
                    result: PrereqResult {
                        id: "python".into(),
                        title: "Python".into(),
                        status: PrereqStatus::Present,
                        found: Some("3.12.3".into()),
                        required: Some(">= 3.10".into()),
                        hint: None,
                        command: None,
                        blocking: false,
                        severity: Default::default(),
                        checked: true,
                        source: String::new(),
                    },
                    needed_for: vec![Purpose::Register],
                    variant_ids: vec![],
                    variants: vec![],
                }],
            }],
            dirs: vec![DirFact {
                title: "Konfiguration".into(),
                variable: "INFVR_CONFIG_DIR".into(),
                path: "/home/a/.config/infvr".into(),
                writable: true,
                error: None,
            }],
            ports: vec![PortFact {
                title: "Vorgabe von vLLM".into(),
                port: 8000,
                occupied_by: None,
                own: false,
            }],
            secrets: SecretStoreFact {
                description: "Schlüsselbund des Betriebssystems".into(),
                available: true,
                persistent: true,
                error: None,
            },
            host: HostFacts {
                kernel: Some("6.17.0-14-generic".into()),
                runtimes: vec![RuntimeFact {
                    program: "docker".into(),
                    version: Some("29.1.3".into()),
                    error: None,
                    operating_system: Some("Ubuntu 24.04.3 LTS".into()),
                    pending_group: None,
                    default_context: None,
                }],
                displays: vec![DisplayFact {
                    card: "card1".into(),
                    connector: "DP-1".into(),
                    connected: false,
                }],
                space: vec![SpaceFact {
                    title: "Datenverzeichnis".into(),
                    path: "/home/a/.local/share/infvr".into(),
                    free_bytes: Some(500_000_000_000),
                }],
            },
            fix_unavailable: None,
        }
    }

    fn find<'a>(r: &'a SystemReport, area: &str) -> Vec<&'a CheckItem> {
        r.items.iter().filter(|i| i.area == area).collect()
    }

    /// START-005/AK1: Je geprüftem Punkt steht ein Ergebnis; ohne Mangel gibt es keine
    /// Abhilfe, bei jedem Mangel genau einen Satz dazu.
    #[test]
    fn start_005_ak1_ergebnis_je_punkt_und_abhilfe_bei_mangel() {
        let ok = report(&healthy());
        for area in [
            "Betriebsart",
            "GPU",
            "Rechner",
            "Engines",
            "Voraussetzungen",
            "Verzeichnisse",
            "Ports",
            "Schlüsselbund",
        ] {
            assert!(!find(&ok, area).is_empty(), "Bereich {area} fehlt");
        }
        assert!(ok.items.iter().all(|i| i.status == CheckStatus::Ok));
        assert!(ok.items.iter().all(|i| i.remedy.is_none()));
        assert!(!ok.has_errors());
        assert!(ok.text.contains("Radeon AI PRO R9700 · AMD · 32,0 GiB"));
        assert!(
            ok.text
                .contains("Version 0.34.0 · Schema lesbar (212 Parameter)")
        );
        assert!(ok.text.contains("Ergebnis: 0 Fehler, 0 Warnungen"));

        let mut broken = healthy();
        broken.prerequisites[0].results[0].result.status = PrereqStatus::Outdated;
        broken.prerequisites[0].results[0].result.hint = Some("sudo apt install python3.12".into());
        broken.secrets.available = false;
        broken.secrets.error = Some("kein Secret Service".into());
        broken.engines[0].program_found = false;
        let r = report(&broken);
        for i in &r.items {
            let needs = matches!(i.status, CheckStatus::Warning | CheckStatus::Error);
            assert_eq!(i.remedy.is_some(), needs, "{i:?}");
        }
        assert!(r.has_errors());
        assert!(
            r.text
                .contains("Programm /opt/vllm/bin/vllm nicht gefunden")
        );
        assert!(
            r.text
                .contains("passt nicht, gefunden 3.12.3, verlangt >= 3.10")
        );
        assert!(r.text.contains("nötig für eine selbst installierte Engine"));
        assert!(r.text.contains("Abhilfe: sudo apt install python3.12"));
        assert!(r.text.contains("Ergebnis: 1 Fehler, 2 Warnungen"));
    }

    /// START-008/AK1 (E-044): Mangel (rot), wenn jeder Weg zur installierten Engine die
    /// Voraussetzung braucht; Warnung (gelb) bei relevanter Variante; Hinweise, Ungeprüftes
    /// sowie nicht installierte Engines / ungenutzte Varianten werden Hinweis (`Info`).
    #[test]
    fn start_008_ak1_rot_nur_wenn_erforderlich() {
        let status = |needed_for: Vec<Purpose>, variants: Vec<String>, blocking: bool| {
            let mut facts = healthy();
            let c = &mut facts.prerequisites[0].results[0];
            c.result.status = PrereqStatus::Missing;
            c.result.blocking = blocking;
            c.needed_for = needed_for;
            c.variants = variants;
            report(&facts).items[..]
                .iter()
                .find(|i| i.area == "Voraussetzungen")
                .cloned()
                .unwrap()
        };
        assert_eq!(
            status(vec![Purpose::Start], vec![], true).status,
            CheckStatus::Error
        );
        assert_eq!(
            status(vec![Purpose::Install], vec![], true).status,
            CheckStatus::Warning,
            "nur die Installation über InfVR: eine selbst installierte Engine lässt sich trotzdem eintragen"
        );
        assert_eq!(status(vec![], vec![], true).status, CheckStatus::Error);
        let only = status(
            vec![Purpose::Install],
            vec!["Aus dem Quellcode".into()],
            true,
        );
        assert_eq!(only.status, CheckStatus::Warning);
        assert!(
            only.detail.contains("nur Variante „Aus dem Quellcode“"),
            "{}",
            only.detail
        );
        assert_eq!(
            status(vec![Purpose::Register], vec![], true).status,
            CheckStatus::Warning
        );
        // Hinweis (`Severity::Hint`) und ungeprüft (`checked = false`) bleiben Info (E-044).
        let mut hint_facts = healthy();
        {
            let c = &mut hint_facts.prerequisites[0].results[0];
            c.result.status = PrereqStatus::Missing;
            c.result.blocking = false;
            c.result.severity = crate::prereq::Severity::Hint;
        }
        assert_eq!(
            find(&report(&hint_facts), "Voraussetzungen")[0].status,
            CheckStatus::Info
        );
        {
            let c = &mut hint_facts.prerequisites[0].results[0];
            c.result.severity = crate::prereq::Severity::Block;
            c.result.checked = false;
        }
        assert_eq!(
            find(&report(&hint_facts), "Voraussetzungen")[0].status,
            CheckStatus::Info
        );

        // Nicht installierte Engine und ungenutzte Variante stehen unter „Weitere Engines & Varianten“ als Info.
        let mut other_facts = healthy();
        other_facts.prerequisites[0].installed = false;
        other_facts.prerequisites[0].results[0].result.status = PrereqStatus::Missing;
        other_facts.prerequisites[0].results[0].result.blocking = true;
        let r = report(&other_facts);
        assert!(find(&r, "Voraussetzungen").is_empty());
        let other = find(&r, OTHER_PREREQ_AREA);
        assert_eq!(other.len(), 1);
        assert_eq!(other[0].status, CheckStatus::Info);

        let mut unused_variant = healthy();
        unused_variant.prerequisites[0].installed = true;
        unused_variant.prerequisites[0].installed_variants = vec!["vorgebaut".into()];
        unused_variant.prerequisites[0].results[0].variant_ids = vec!["quellcode".into()];
        unused_variant.prerequisites[0].results[0].variants = vec!["Aus dem Quellcode".into()];
        unused_variant.prerequisites[0].results[0].result.status = PrereqStatus::Missing;
        unused_variant.prerequisites[0].results[0].result.blocking = true;
        let r = report(&unused_variant);
        assert!(find(&r, "Voraussetzungen").is_empty());
        assert_eq!(find(&r, OTHER_PREREQ_AREA)[0].status, CheckStatus::Info);
    }

    /// START-008/AK2, AK5: Knopf mit dem Befehl der Distribution, gesperrt mit Grund.
    #[test]
    fn start_008_ak2_ak5_knopf_installieren() {
        let mut facts = healthy();
        let c = &mut facts.prerequisites[0].results[0];
        c.result.status = PrereqStatus::Missing;
        c.result.hint = Some("sudo apt install python3".into());
        c.result.command = Some("sudo apt install python3".into());
        let fix = |facts: &SystemFacts| {
            report(facts)
                .items
                .into_iter()
                .find(|i| i.area == "Voraussetzungen")
                .and_then(|i| i.fix)
                .unwrap()
        };
        let open = fix(&facts);
        assert_eq!(open.engine, "vllm");
        assert_eq!(open.prereq, "python");
        assert_eq!(open.command, "sudo apt install python3");
        assert_eq!(open.label, "Installieren");
        assert!(open.unavailable.is_none());
        facts.fix_unavailable = Some("kein Bildschirm erreichbar".into());
        assert_eq!(
            fix(&facts).unavailable.as_deref(),
            Some("kein Bildschirm erreichbar")
        );
        // ohne Befehl der Distribution kein Knopf
        facts.prerequisites[0].results[0].result.command = None;
        assert!(report(&facts).items.iter().all(|i| i.fix.is_none()));
    }

    /// START-008/AK9: weitere Aktionen: Docker Desktop → Docker Engine, fehlende Rechte →
    /// Gruppe docker, Dienst aus → Docker starten; ohne Engine und bei fehlendem Programm ein
    /// Verweis auf die Ansicht Engines.
    #[test]
    fn start_008_ak9_weitere_aktionen() {
        let runtime = |facts: &SystemFacts| {
            report(facts)
                .items
                .into_iter()
                .find(|i| i.title == "Container-Laufzeit docker")
                .unwrap()
        };
        let mut facts = healthy();
        assert!(runtime(&facts).fix.is_none());
        facts.host.runtimes[0].operating_system = Some("Docker Desktop".into());
        // Ohne Container-Engine ist Docker Desktop ein Hinweis (E-044), mit Container-Engine Warnung.
        assert_eq!(runtime(&facts).status, CheckStatus::Info);
        facts.engines[0].is_container = true;
        assert_eq!(runtime(&facts).status, CheckStatus::Warning);
        facts.engines[0].is_container = false;
        let fix = runtime(&facts).fix.unwrap();
        assert_eq!(
            (fix.engine.as_str(), fix.prereq.as_str()),
            (HOST_FIX, "docker-engine")
        );
        assert_eq!(fix.label, "Zur Docker Engine wechseln");
        assert_eq!(fix.command, DOCKER_ENGINE);

        // Kontext default mit fehlenden Rechten → Gruppe docker & wechseln
        facts.host.runtimes[0].default_context = Some(DefaultContext::PermissionDenied);
        let fix = runtime(&facts).fix.unwrap();
        assert_eq!(fix.prereq, "docker-engine-gruppe");
        // Kontext default ohne laufenden Dienst → kein defekter Wechsel-Knopf
        facts.host.runtimes[0].default_context =
            Some(DefaultContext::Unavailable("connect: no such file".into()));
        assert!(runtime(&facts).fix.is_none());
        facts.host.runtimes[0].default_context = None;

        let rt = &mut facts.host.runtimes[0];
        rt.version = None;
        rt.operating_system = None;
        rt.error = Some("Container-Laufzeit docker nicht erreichbar: permission denied while trying to connect to the Docker daemon socket at unix:///var/run/docker.sock".into());
        let fix = runtime(&facts).fix.unwrap();
        assert_eq!(fix.prereq, "docker-gruppe");
        assert!(fix.command.starts_with("sudo usermod -aG docker \"$USER\""));
        // START-008/AK10: eingetragen, gilt noch nicht: nächster Schritt statt desselben Knopfs
        facts.host.runtimes[0].pending_group = Some(PendingGroup {
            name: "docker".into(),
            restart: Some("sg docker -c /opt/infvr-server".into()),
        });
        let item = runtime(&facts);
        assert!(item.fix.is_none());
        assert!(item.detail.contains("eingetragen"), "{}", item.detail);
        assert!(
            item.remedy
                .unwrap()
                .contains("`sg docker -c /opt/infvr-server`")
        );
        facts.host.runtimes[0].pending_group = None;

        facts.host.runtimes[0].error = Some("Container-Laufzeit docker nicht erreichbar: Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?".into());
        let item = runtime(&facts);
        assert_eq!(item.fix.unwrap().command, "sudo systemctl start docker");
        assert!(item.remedy.unwrap().contains("sudo systemctl start docker"));
        // Docker Desktop aus: kein systemctl
        facts.host.runtimes[0].error = Some("Container-Laufzeit docker nicht erreichbar: Cannot connect to the Docker daemon at unix:///home/a/.docker/desktop/docker.sock. Is the docker daemon running?".into());
        assert!(runtime(&facts).fix.is_none());
        // nicht gefunden: keine Aktion; Podman bekommt keine Docker-Befehle
        facts.host.runtimes[0].error = Some("nicht gefunden".into());
        assert!(runtime(&facts).fix.is_none());
        facts.host.runtimes[0].program = "podman".into();
        facts.host.runtimes[0].error = Some("permission denied".into());
        assert!(report(&facts).items.iter().all(|i| i.fix.is_none()));

        // ohne Bildschirm gesperrt wie das Installieren (AK5)
        facts.host.runtimes[0].program = "/usr/bin/docker".into();
        facts.fix_unavailable = Some("kein Bildschirm erreichbar".into());
        let item = report(&facts)
            .items
            .into_iter()
            .find(|i| i.fix.is_some())
            .unwrap();
        assert!(item.fix.unwrap().unavailable.is_some());

        let engines = |facts: &SystemFacts| find(&report(facts), "Engines")[0].view.clone();
        let mut facts = healthy();
        assert!(engines(&facts).is_none());
        facts.engines[0].program_found = false;
        assert_eq!(engines(&facts).unwrap().view, "engines");
        facts.engines.clear();
        assert_eq!(engines(&facts).unwrap().label, "Engine einrichten");
    }

    /// START-005/AK5: simulierte Umgebung ohne GPU, mit nicht beschreibbarem Verzeichnis
    /// und belegtem Port.
    #[test]
    fn start_005_ak5_simulierte_umgebung() {
        let mut facts = healthy();
        facts.gpus.clear();
        facts.gpu_notes = vec!["nvidia-smi nicht gefunden".into()];
        facts.dirs[0].writable = false;
        facts.dirs[0].error = Some("Permission denied (os error 13)".into());
        facts.ports[0].occupied_by = Some("python3 (PID 4711)".into());
        let r = report(&facts);

        let gpu = find(&r, "GPU");
        assert_eq!(gpu[0].status, CheckStatus::Warning);
        assert!(gpu[0].detail.contains("keine GPU erkannt"));
        assert!(gpu[0].remedy.as_deref().unwrap().contains("Treiber"));

        let dir = find(&r, "Verzeichnisse");
        assert_eq!(dir[0].status, CheckStatus::Error);
        assert!(dir[0].detail.contains("Permission denied"));
        assert!(
            dir[0]
                .remedy
                .as_deref()
                .unwrap()
                .contains("INFVR_CONFIG_DIR")
        );

        let port = find(&r, "Ports");
        assert_eq!(port[0].status, CheckStatus::Warning);
        assert!(port[0].detail.contains("python3 (PID 4711)"));
        assert!(port[0].remedy.as_deref().unwrap().contains("8000"));

        // Der eigene laufende Server ist kein Mangel.
        facts.ports[0].own = true;
        assert_eq!(find(&report(&facts), "Ports")[0].status, CheckStatus::Ok);
    }

    /// START-005/AK2: Im Container wird zusätzlich geprüft, ob die GPU-Geräte durchgereicht
    /// und für den Benutzer des Dienstes zugänglich sind.
    #[test]
    fn start_005_ak2_geraete_im_container() {
        let mut facts = healthy();
        facts.container = true;
        facts.mode = "Container (Server-Modus)".into();
        // nichts durchgereicht
        let r = report(&facts);
        let missing = r
            .items
            .iter()
            .find(|i| i.title == "Geräte im Container")
            .unwrap();
        assert_eq!(missing.status, CheckStatus::Warning);
        assert!(missing.remedy.as_deref().unwrap().contains("--profile amd"));

        facts.devices = vec![
            DeviceFact {
                path: "/dev/kfd".into(),
                accessible: true,
            },
            DeviceFact {
                path: "/dev/dri/renderD128".into(),
                accessible: false,
            },
        ];
        let r = report(&facts);
        let kfd = r.items.iter().find(|i| i.title == "/dev/kfd").unwrap();
        assert_eq!(kfd.status, CheckStatus::Ok);
        let render = r
            .items
            .iter()
            .find(|i| i.title == "/dev/dri/renderD128")
            .unwrap();
        assert_eq!(render.status, CheckStatus::Error);
        assert!(render.remedy.is_some());
        // Außerhalb des Containers spielen Gerätedateien keine Rolle.
        facts.container = false;
        assert!(!report(&facts).items.iter().any(|i| i.title == "/dev/kfd"));
    }

    /// START-005/AK3: Der Bericht ist reiner Text mit allen Punkten und ihrer Abhilfe.
    #[test]
    fn start_005_ak3_bericht_als_text() {
        let mut facts = healthy();
        facts.engines.clear();
        facts.secrets.persistent = false;
        let r = report(&facts);
        for i in &r.items {
            assert!(r.text.contains(&i.title), "{} fehlt im Text", i.title);
            assert!(r.text.contains(&i.detail));
            if let Some(remedy) = &i.remedy {
                assert!(r.text.contains(remedy));
            }
        }
        assert!(r.text.starts_with("InfVR 0.1.0 – Systemprüfung\n"));
        assert!(r.text.contains("noch keine Engine eingerichtet"));
        assert!(r.text.contains("gelten nur bis zum Neustart"));
    }
}
