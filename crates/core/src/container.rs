//! Engines im Container (ENG-025 bis ENG-027, Spec v1.10 §2): Daten der Installation und des
//! Rezepts und die Befehle an die Container-Laufzeit.
//!
//! Keine Ein-/Ausgabe: Was vom Rechner abhängt (Render-Gerät, Gruppennummern, vorhandene
//! Pfade), kommt als Tatsache herein (DEV-007/AK1). Die Laufzeit selbst kennt der Kern nur als
//! Kommandozeilenprogramm, dessen Aufrufe er als Daten bildet (ENG-025/AK7); kein Wert eines
//! Platzhalters kann eine weitere Option einschleusen (ENG-026/AK6).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::cmdline::{BuildError, CommandSpec, Segment, SegmentKind};
use crate::engine::{AdapterProfile, EngineInstallation, LaunchPlan, plan_launch};
use crate::schema::ParamSchema;
use crate::settings::LaunchSettings;

/// Vorgabe für das Kommandozeilenprogramm der Laufzeit (ENG-025/AK1)
pub const DEFAULT_PROGRAM: &str = "docker";
/// Name des Engine-Containers; es gibt höchstens einen Server (PROC-003/AK5)
pub const NAME: &str = "infvr-engine";
/// Schlüssel der Marke, die die Container eines Dienstes kennzeichnet
pub const LABEL: &str = "infvr.dienst";

/// Wo eine Installation läuft (ENG-025/AK1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Runtime {
    /// Programm auf dem Rechner, wie bisher
    #[default]
    Local,
    /// eigener Container, gesteuert über das Kommandozeilenprogramm der Laufzeit (E-009)
    Container,
}

impl Runtime {
    pub fn is_local(&self) -> bool {
        *self == Runtime::Local
    }
}

fn default_program() -> String {
    DEFAULT_PROGRAM.into()
}

/// Angaben einer Installation mit Laufzeit „Container“ (Spec v1.10 §2.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ContainerInstall {
    /// Kommandozeilenprogramm der Laufzeit, Vorgabe `docker`, wählbar (etwa `podman`)
    #[serde(default = "default_program")]
    pub program: String,
    /// Image mit Marke, etwa `stilldeadcode/radiance:latest`
    pub image: String,
    /// Kennung des Image-Inhalts, festgehalten beim Bezug und nach jeder Aktualisierung
    /// (ENG-028/AK4)
    #[serde(default)]
    pub digest: String,
    /// Variante des Rezepts, aus der die Startoptionen stammen (ENG-026)
    #[serde(default)]
    pub options: String,
    /// Eingaben der Variante beim Bezug (ENG-016/AK1), etwa der Zwischenspeicher für Gewichte;
    /// die Startoptionen setzen sie bei jedem Start ein
    #[serde(default)]
    pub inputs: BTreeMap<String, String>,
    /// das Image vor der letzten Aktualisierung, bis der Benutzer es entfernt (ENG-028/AK3,
    /// ENG-021)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub previous: Option<PreviousImage>,
}

/// Vorgehaltenes Image einer Container-Installation (ENG-028/AK3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PreviousImage {
    pub image: String,
    pub digest: String,
    pub version: String,
    /// Größe laut Laufzeit in Bytes
    #[serde(default)]
    pub size_bytes: u64,
}

/// Platzbedarf, den die Prüfung vor dem Start nennt (ENG-029/AK6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SpaceNeed {
    pub path: String,
    pub bytes: u64,
    #[serde(default)]
    pub why: String,
}

/// Abschnitt `container` einer Rezept-Variante (ENG-026/AK1, Spec v1.10 §2.4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ContainerSpec {
    /// Image mit Marke; `{version}` ist erlaubt
    pub image: String,
    /// Programm im Image, falls es nicht dessen Startprogramm ist (`--entrypoint`)
    #[serde(default)]
    #[ts(optional)]
    pub entrypoint: Option<String>,
    /// Gerätedateien, etwa `/dev/kfd`, `{render}`
    #[serde(default)]
    pub devices: Vec<String>,
    /// zusätzliche Gruppen, etwa `{gid:/dev/kfd}`
    #[serde(default)]
    pub group_add: Vec<String>,
    /// `--ipc`
    #[serde(default)]
    #[ts(optional)]
    pub ipc: Option<String>,
    /// weitere Optionen, je Wort ein Eintrag
    #[serde(default)]
    pub options: Vec<String>,
    /// Port der Engine im Container; ohne Angabe derselbe wie auf dem Rechner
    #[serde(default)]
    #[ts(optional)]
    pub container_port: Option<u16>,
    /// beschreibbare Einhängepunkte `Quelle:Ziel` (ENG-026/AK3)
    #[serde(default)]
    pub volumes: Vec<String>,
    /// Wörter nach dem Image vor den Argumenten der Engine; ohne Angabe die Startargumente
    /// des Adapters (etwa `serve`)
    #[serde(default)]
    #[ts(optional)]
    pub command: Option<Vec<String>>,
    /// Argumente für das Schema, statt denen des Adapters (ENG-027)
    #[serde(default)]
    #[ts(optional)]
    pub schema_command: Option<Vec<String>>,
    /// Platzbedarf, den die Prüfung vor dem Start nennt (ENG-029/AK6)
    #[serde(default)]
    pub needs_space: Vec<SpaceNeed>,
}

/// Tatsachen des Rechners und des Bezugs, die in die Platzhalter eingehen (DEV-007/AK1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContainerFacts {
    /// Kennung des Datenverzeichnisses: Anhang des Namens und Wert der Marke
    pub service: String,
    /// Render-Gerät der gewählten GPU, etwa `/dev/dri/renderD128`
    pub render: Option<String>,
    /// Card-Gerät derselben GPU, etwa `/dev/dri/card1`
    pub card: Option<String>,
    /// Gruppennummer je Gerätedatei
    pub gids: BTreeMap<String, u32>,
    /// Benutzerverzeichnis
    pub home: String,
    /// Eingaben der Variante beim Bezug (ENG-016/AK1)
    pub inputs: BTreeMap<String, String>,
    /// Version der Installation
    pub version: String,
    /// Pfade des Presets, die auf dem Rechner existieren (ENG-026/AK2)
    pub existing: BTreeSet<String>,
    /// vorhandene Teile der geteilten Modelle des Presets (ENG-031/AK5)
    pub parts: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContainerError {
    #[error(transparent)]
    Build(#[from] BuildError),
    #[error("Platzhalter {placeholder} in {word:?}: {reason}")]
    Placeholder {
        word: String,
        placeholder: String,
        reason: String,
    },
    #[error("unzulässiger Wert {value:?} in {word:?}: nur Buchstaben, Ziffern und ._+-,;:=/@")]
    Unsafe { word: String, value: String },
}

/// Ein Image bei der Laufzeit (`image inspect`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ImageInfo {
    /// Kennung des Inhalts (`Id`, `sha256:…`)
    pub id: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Kennungen in den Registries (`RepoDigests`)
    #[serde(default)]
    pub digests: Vec<String>,
    /// Größe in Bytes
    #[serde(default)]
    pub size: u64,
}

/// Liest die Ausgabe von `image inspect` (JSON-Liste); das erste Element zählt. Die Form ist
/// die der Docker-Kommandozeile und an der eingesetzten Version zu belegen (Spec v1.10 §10).
pub fn parse_image_inspect(text: &str) -> Result<ImageInfo, String> {
    let value: serde_json::Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("keine JSON-Ausgabe: {e}"))?;
    let first = value
        .as_array()
        .and_then(|a| a.first())
        .ok_or("leere Liste")?;
    let id = first
        .get("Id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("Feld Id fehlt")?
        .to_string();
    let strings = |key: &str| -> Vec<String> {
        first
            .get(key)
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    Ok(ImageInfo {
        id,
        tags: strings("RepoTags"),
        digests: strings("RepoDigests"),
        size: first.get("Size").and_then(|v| v.as_u64()).unwrap_or(0),
    })
}

/// Meldet die Laufzeit ein fehlendes Image? (Docker: „No such image“, „Unable to find image“;
/// Podman: „image not known“ – an der eingesetzten Version zu belegen)
pub fn missing_image(stderr: &str) -> bool {
    let s = stderr.to_ascii_lowercase();
    s.contains("no such image")
        || s.contains("unable to find image")
        || s.contains("image not known")
}

/// Ein lokaler Endpunkt der Container-Laufzeit (ENG-033): Bei Docker der Name des Kontexts;
/// `default` ist die Engine der Distribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeEndpoint {
    pub name: String,
}

impl RuntimeEndpoint {
    /// Engine der Distribution (Kontext `default`)
    pub fn default_() -> Self {
        Self {
            name: "default".into(),
        }
    }
}

/// Liest die Meta-Datei eines Docker-Kontexts (`~/.docker/contexts/meta/*/meta.json`);
/// für die Selbstheilung genügt der Name (ENG-033/AK1).
pub fn parse_context_meta(text: &str) -> Option<RuntimeEndpoint> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let name = value.get("Name")?.as_str()?.trim();
    (!name.is_empty()).then(|| RuntimeEndpoint {
        name: name.to_string(),
    })
}

/// Kandidatenendpunkte der Selbstheilung (ENG-033/AK1): in der übergebenen Reihenfolge,
/// ohne den aktuellen Endpunkt und ohne Duplikate.
pub fn fallback_endpoints(
    current: Option<&str>,
    endpoints: Vec<RuntimeEndpoint>,
) -> Vec<RuntimeEndpoint> {
    let mut out: Vec<RuntimeEndpoint> = Vec::new();
    for endpoint in endpoints {
        if current.is_some_and(|c| c == endpoint.name) {
            continue;
        }
        if out.iter().any(|e| e.name == endpoint.name) {
            continue;
        }
        out.push(endpoint);
    }
    out
}

/// Schnittstelle zur Container-Laufzeit (ENG-025/AK7, Spec v1.10 §2.2). Die Umsetzung ruft
/// das Kommandozeilenprogramm der Laufzeit auf; Tests verwenden ein simuliertes Programm.
pub trait ContainerRuntime {
    /// Version des Servers der Laufzeit; `Err` mit Grund, wenn nicht erreichbar (ENG-025/AK8)
    fn version(&self) -> Result<String, String>;
    /// Betriebssystem der Laufzeit, um Docker Desktop zu erkennen (START-007)
    fn operating_system(&self) -> Option<String>;
    /// Ablage der Laufzeit, für den freien Platz (START-007)
    fn root_dir(&self) -> Option<String>;
    /// Image vorhanden? `Ok(None)`, wenn nicht
    fn image(&self, image: &str) -> Result<Option<ImageInfo>, String>;
    /// Container stoppen; nach der Frist hart beenden (ENG-025/AK3)
    fn stop(&self, name: &str, grace_s: u64) -> Result<(), String>;
    /// Container entfernen, auch laufend; `Ok(false)`, wenn es ihn nicht gab
    fn remove(&self, name: &str) -> Result<bool, String>;
    /// Container mit der Marke `label` (Wert `schlüssel=wert`)
    fn list(&self, label: &str) -> Result<Vec<String>, String>;
    /// Image entfernen (ENG-028/AK3)
    fn remove_image(&self, image: &str) -> Result<(), String>;
    /// Wie [`image`](Self::image), aber auf dem Endpunkt (Kontext) `context` (ENG-033/AK5)
    fn image_in(&self, context: Option<&str>, image: &str) -> Result<Option<ImageInfo>, String> {
        let _ = context;
        self.image(image)
    }
    /// Wie [`stop`](Self::stop), aber auf dem Endpunkt (Kontext) `context` (ENG-033/AK5)
    fn stop_in(&self, context: Option<&str>, name: &str, grace_s: u64) -> Result<(), String> {
        let _ = context;
        self.stop(name, grace_s)
    }
    /// Wie [`remove`](Self::remove), aber auf dem Endpunkt (Kontext) `context` (ENG-033/AK5)
    fn remove_in(&self, context: Option<&str>, name: &str) -> Result<bool, String> {
        let _ = context;
        self.remove(name)
    }
    /// Wie [`list`](Self::list), aber auf dem Endpunkt (Kontext) `context` (ENG-033/AK5)
    fn list_in(&self, context: Option<&str>, label: &str) -> Result<Vec<String>, String> {
        let _ = context;
        self.list(label)
    }
}

/// Entfernt alle Container mit der Marke des Dienstes (ENG-025/AK4, ENG-033/AK6);
/// Rückgabe: ihre Namen. `context`: Endpunkt der Laufzeit, `None`: der aktive.
pub fn remove_leftovers(
    rt: &dyn ContainerRuntime,
    service: &str,
    context: Option<&str>,
) -> Result<Vec<String>, String> {
    let names = rt.list_in(context, &label(service))?;
    for n in &names {
        rt.remove_in(context, n)?;
    }
    Ok(names)
}

/// Name des Engine-Containers dieses Dienstes (Spec v1.10 §2.3)
pub fn container_name(service: &str) -> String {
    format!("{NAME}-{service}")
}

/// Marke `infvr.dienst=<Kennung>`
/// Variablen, über die ein Preset die GPU wählt (`{render}` folgt der ersten genannten).
pub const GPU_SELECT_ENV: [&str; 3] = [
    "HIP_VISIBLE_DEVICES",
    "ROCR_VISIBLE_DEVICES",
    "CUDA_VISIBLE_DEVICES",
];

/// ENG-026/AK9: Reicht das Rezept das Render-Gerät der gewählten GPU hinein, ist im Container
/// nur diese GPU sichtbar; die Variablen der Geräteauswahl zählen dort ab 0.
fn uses_render(spec: &ContainerSpec) -> bool {
    spec.devices.iter().any(|d| d.contains("{render}"))
}

pub fn label(service: &str) -> String {
    format!("{LABEL}={service}")
}

/// Setzt die Platzhalter eines Worts ein: `{render}`, `{card}`, `{home}`, `{version}`, Eingaben und
/// `{gid:<Pfad>}` (Spec v1.10 §2.4). Eingesetzte Werte prüft [`crate::recipe::safe_value`].
pub fn expand(word: &str, facts: &ContainerFacts) -> Result<String, ContainerError> {
    let simple = |name: &str| -> Option<Result<String, String>> {
        let value = match name {
            "render" => facts
                .render
                .clone()
                .ok_or("kein Render-Gerät der gewählten GPU gefunden".to_string()),
            "card" => facts
                .card
                .clone()
                .ok_or("kein Card-Gerät zur gewählten GPU gefunden".to_string()),
            "home" => Ok(facts.home.clone()),
            "version" => Ok(facts.version.clone()),
            other => Ok(facts.inputs.get(other).cloned()?),
        };
        Some(value)
    };
    let mut out = String::new();
    let mut rest = word;
    while let Some((before, tail)) = rest.split_once('{') {
        out.push_str(before);
        // `{gid:{render}}`: inneren Platzhalter zuerst
        let (inner, after) = if let Some(path) = tail.strip_prefix("gid:") {
            let (path_text, after) =
                take_braced(path).ok_or_else(|| ContainerError::Placeholder {
                    word: word.into(),
                    placeholder: "{gid:…}".into(),
                    reason: "nicht geschlossen".into(),
                })?;
            let path = expand(path_text, facts)?;
            let gid = facts
                .gids
                .get(&path)
                .ok_or_else(|| ContainerError::Placeholder {
                    word: word.into(),
                    placeholder: format!("{{gid:{path_text}}}"),
                    reason: format!("Gruppennummer von {path} nicht ermittelbar"),
                })?;
            (gid.to_string(), after)
        } else {
            let (name, after) =
                tail.split_once('}')
                    .ok_or_else(|| ContainerError::Placeholder {
                        word: word.into(),
                        placeholder: "{…".into(),
                        reason: "nicht geschlossen".into(),
                    })?;
            let value = match simple(name) {
                Some(Ok(v)) => v,
                Some(Err(reason)) => {
                    return Err(ContainerError::Placeholder {
                        word: word.into(),
                        placeholder: format!("{{{name}}}"),
                        reason,
                    });
                }
                None => {
                    return Err(ContainerError::Placeholder {
                        word: word.into(),
                        placeholder: format!("{{{name}}}"),
                        reason: "unbekannt".into(),
                    });
                }
            };
            if !crate::recipe::safe_value(&value) {
                return Err(ContainerError::Unsafe {
                    word: word.into(),
                    value,
                });
            }
            (value, after)
        };
        out.push_str(&inner);
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

/// Text bis zur passenden schließenden Klammer (Verschachtelung erlaubt) und der Rest danach
fn take_braced(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => return Some((text.get(..i)?, text.get(i + 1..)?)),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Gerätedateien des Rezepts mit eingesetzten Platzhaltern; die Prüfung vor dem Start prüft
/// sie (ENG-026/AK7), ihre Gruppennummern gehen in die Tatsachen ein.
pub fn devices(
    spec: &ContainerSpec,
    facts: &ContainerFacts,
) -> Result<Vec<String>, ContainerError> {
    spec.devices.iter().map(|d| expand(d, facts)).collect()
}

/// Pfade, deren Gruppennummer `{gid:…}` verlangt
pub fn gid_paths(spec: &ContainerSpec, facts: &ContainerFacts) -> Vec<String> {
    spec.group_add
        .iter()
        .filter_map(|g| g.strip_prefix("{gid:"))
        .filter_map(|rest| take_braced(rest).map(|(inner, _)| inner))
        .filter_map(|inner| expand(inner, facts).ok())
        .collect()
}

/// Beschreibbare Einhängepunkte als `(Quelle, Ziel)` mit eingesetzten Platzhaltern
pub fn writable(
    spec: &ContainerSpec,
    facts: &ContainerFacts,
) -> Result<Vec<(String, String)>, ContainerError> {
    spec.volumes
        .iter()
        .map(|v| {
            let text = expand(v, facts)?;
            match text.split_once(':') {
                Some((src, dst)) if !src.is_empty() && !dst.is_empty() => {
                    Ok((src.to_string(), dst.trim_end_matches(":rw").to_string()))
                }
                _ => Err(ContainerError::Placeholder {
                    word: v.clone(),
                    placeholder: "Quelle:Ziel".into(),
                    reason: "Einhängepunkt ohne Ziel".into(),
                }),
            }
        })
        .collect()
}

/// Pfade, die ein Preset als Modell oder Datei nennt (ENG-026/AK2): Modellangabe und alle
/// absoluten Pfade unter den Werten. Welche davon existieren, stellt der Dienst fest.
pub fn path_candidates(settings: &LaunchSettings) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut take = |text: &str| {
        if text.starts_with('/') && !text.contains("..") {
            out.insert(text.to_string());
        }
    };
    if let Some(m) = &settings.model_ref {
        take(m);
    }
    for value in settings.values.values() {
        match value {
            serde_json::Value::String(s) => take(s),
            serde_json::Value::Array(items) => {
                for item in items {
                    if let Some(s) = item.as_str() {
                        take(s);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Optionen, die den Container weit öffnen; die Prüfung des Rezepts kennzeichnet sie als
/// Warnung (ENG-026/AK8).
pub fn wide_open(spec: &ContainerSpec) -> Vec<String> {
    let mut warnings = Vec::new();
    for word in &spec.options {
        let w = word.as_str();
        if w == "--privileged" || w.starts_with("--privileged=") {
            warnings.push("privilegierter Betrieb (--privileged)".to_string());
        }
        if w == "--pid=host" || w == "--network=host" || w == "--net=host" {
            warnings.push(format!("Namensraum des Rechners ({w})"));
        }
        if w.contains("docker.sock") || w.contains("podman.sock") || w.contains("containerd.sock") {
            warnings.push(format!("Socket der Laufzeit eingehängt ({w})"));
        }
    }
    for v in &spec.volumes {
        if v.contains("docker.sock") || v.contains("podman.sock") || v.contains("containerd.sock") {
            warnings.push(format!("Socket der Laufzeit eingehängt ({v})"));
        }
    }
    warnings
}

/// Aufruf eines kurzlebigen Containers für Schema und Version (ENG-027/AK1): ohne Geräte,
/// ohne Netz, wieder entfernt. Umgebung nur als Name; die Werte erhält der Prozess.
pub fn capture_args(
    image: &str,
    entrypoint: Option<&str>,
    env_names: &[String],
    args: &[String],
) -> Vec<String> {
    let mut out: Vec<String> = ["run", "--rm", "--pull", "never", "--network", "none"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for name in env_names {
        out.extend(["-e".into(), name.clone()]);
    }
    if let Some(e) = entrypoint {
        out.extend(["--entrypoint".into(), e.to_string()]);
    }
    out.push(image.to_string());
    out.extend(args.iter().cloned());
    out
}

/// Startplan für eine Engine im Container (ENG-025, ENG-026; Spec v1.10 §2.4).
///
/// Adresse und Port des Presets bleiben die des Rechners: Dort wird veröffentlicht und die
/// Bereitschaft geprüft (ENG-025/AK5). Im Container lauscht die Engine an allen Adressen
/// ihres Netz-Namensraums und am Port des Rezepts (`container_port`). Umgebung: geheime Werte
/// als `-e NAME` mit dem Wert in der Umgebung des Laufzeitprogramms (FLAG-011), übrige als
/// `-e NAME=Wert`.
#[allow(clippy::too_many_arguments)]
pub fn plan_container_launch(
    settings: &LaunchSettings,
    schema: &ParamSchema,
    install: &EngineInstallation,
    container: &ContainerInstall,
    profile: &AdapterProfile,
    spec: &ContainerSpec,
    facts: &ContainerFacts,
    image: &str,
    secret_names: &BTreeSet<String>,
    config_path: Option<&str>,
    stop_grace_override_ms: Option<u64>,
    // gewählter Endpunkt der Laufzeit (Docker-Kontext); `None`: der aktive (ENG-033/AK5)
    context: Option<&str>,
) -> Result<LaunchPlan, ContainerError> {
    // außen: Adresse und Port des Presets auf dem Rechner
    let outer = plan_launch(
        settings,
        schema,
        install,
        profile,
        config_path,
        stop_grace_override_ms,
    )?;
    let (listen, port) = host_port(&outer.endpoint_url);
    let container_port = spec.container_port.unwrap_or(port);
    let mut facts = facts.clone();
    facts.inputs.insert("listen".into(), listen.clone());
    facts.inputs.insert("port".into(), port.to_string());
    let facts = &facts;
    // innen: alle Adressen, Port des Containers – soweit die Engine die Parameter kennt
    let mut inner_settings = settings.clone();
    let known = |p: &crate::settings::ParamPath| schema.find(&p.section, &p.name).is_some();
    if let Some(p) = profile.host_param.as_ref().filter(|p| known(p)) {
        inner_settings.set(p.clone(), serde_json::json!("0.0.0.0"));
    }
    if let Some(p) = profile.port_param.as_ref().filter(|p| known(p)) {
        inner_settings.set(p.clone(), serde_json::json!(container_port));
    }
    let inner = plan_launch(
        &inner_settings,
        schema,
        install,
        profile,
        config_path,
        stop_grace_override_ms,
    )?;

    let mut seg: Vec<Segment> = Vec::new();
    let flag = |seg: &mut Vec<Segment>, f: &str, v: Option<String>| {
        seg.push(Segment {
            kind: SegmentKind::Flag,
            text: f.to_string(),
        });
        if let Some(v) = v {
            seg.push(Segment {
                kind: SegmentKind::Value,
                text: v,
            });
        }
    };
    seg.push(Segment {
        kind: SegmentKind::Program,
        text: container.program.clone(),
    });
    // ENG-033/AK5: der gewählte Endpunkt ist ein Parameter des Aufrufs, nie eine
    // Konfigurationsänderung der Laufzeit
    if let Some(c) = context {
        flag(&mut seg, "--context", Some(c.to_string()));
    }
    seg.push(Segment {
        kind: SegmentKind::Raw,
        text: "run".into(),
    });
    flag(&mut seg, "--rm", None);
    // ENG-027/AK3, ENG-028/AK4: nie selbst laden, nur das vorhandene Image starten
    flag(&mut seg, "--pull", Some("never".into()));
    flag(&mut seg, "--name", Some(container_name(&facts.service)));
    flag(&mut seg, "--label", Some(label(&facts.service)));
    for d in devices(spec, facts)? {
        flag(&mut seg, "--device", Some(d));
    }
    for g in &spec.group_add {
        flag(&mut seg, "--group-add", Some(expand(g, facts)?));
    }
    if let Some(ipc) = &spec.ipc {
        flag(&mut seg, "--ipc", Some(expand(ipc, facts)?));
    }
    for o in &spec.options {
        seg.push(Segment {
            kind: SegmentKind::Raw,
            text: expand(o, facts)?,
        });
    }
    let shown_listen = if listen.contains(':') && !listen.starts_with('[') {
        format!("[{listen}]")
    } else {
        listen.clone()
    };
    flag(
        &mut seg,
        "-p",
        Some(format!("{shown_listen}:{port}:{container_port}")),
    );
    for (src, dst) in writable(spec, facts)? {
        flag(&mut seg, "-v", Some(format!("{src}:{dst}")));
    }
    // ENG-026/AK2: Pfade des Presets und die Konfigurationsdatei nur lesend, unter demselben Pfad
    let mut readonly: BTreeSet<String> = path_candidates(&inner_settings)
        .intersection(&facts.existing)
        .cloned()
        .collect();
    readonly.extend(facts.parts.iter().cloned());
    if let Some(c) = config_path {
        readonly.insert(c.to_string());
    }
    for p in readonly {
        flag(&mut seg, "-v", Some(format!("{p}:{p}:ro")));
    }
    let mut process_env = BTreeMap::new();
    let render_passed = uses_render(spec);
    for (key, value) in &inner.command.env {
        if render_passed && GPU_SELECT_ENV.contains(&key.as_str()) {
            flag(&mut seg, "-e", Some(format!("{key}=0")));
        } else if secret_names.contains(key) {
            flag(&mut seg, "-e", Some(key.clone()));
            process_env.insert(key.clone(), value.clone());
        } else {
            flag(&mut seg, "-e", Some(format!("{key}={value}")));
        }
    }
    if let Some(e) = &spec.entrypoint {
        flag(&mut seg, "--entrypoint", Some(e.clone()));
    }
    seg.push(Segment {
        kind: SegmentKind::Raw,
        text: image.to_string(),
    });
    // nach dem Image: Befehl des Rezepts, sonst die Startargumente des Adapters; das Programm
    // der Engine ist das Startprogramm des Images
    let command = spec.command.as_ref().unwrap_or(&profile.launcher_args);
    for word in command {
        seg.push(Segment {
            kind: SegmentKind::Raw,
            text: expand(word, facts)?,
        });
    }
    // Argumente der Engine: alles nach Programm und Startargumenten, ohne Umgebung
    let engine = inner
        .command
        .segments
        .iter()
        .filter(|s| s.kind != SegmentKind::Env)
        .skip_while(|s| s.kind == SegmentKind::Program)
        .cloned();
    seg.extend(engine);
    Ok(LaunchPlan {
        command: CommandSpec::from_segments(seg, process_env),
        config_file: inner.config_file,
        health_url: outer.health_url,
        endpoint_url: outer.endpoint_url,
        stop_grace_ms: outer.stop_grace_ms,
    })
}

/// Adresse und Port aus `http://adresse:port`
fn host_port(url: &str) -> (String, u16) {
    let rest = url.strip_prefix("http://").unwrap_or(url);
    match rest.rsplit_once(':') {
        Some((host, port)) => (
            host.trim_start_matches('[')
                .trim_end_matches(']')
                .to_string(),
            port.parse().unwrap_or(0),
        ),
        None => (rest.to_string(), 0),
    }
}
