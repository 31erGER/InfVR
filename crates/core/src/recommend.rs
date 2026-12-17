//! Empfehlungsliste und Downloads (DL-001 bis DL-009; Spec v1.10 §7, §8).
//!
//! Die Liste ist eine Datendatei: Einträge, und je Art des Bezugs eine Befehlsvorlage für
//! das Werkzeug. Hier wird nur geprüft, bewertet und gerechnet; das Ausführen übernimmt der
//! Dienst.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

/// Art des Bezugs (DL-001/AK2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActionKind {
    DockerPull,
    HfDownload,
    GitClone,
    /// nur ein Verweis auf die Quelle, kein Bezug (DL-001/AK4)
    ManualOnly,
}

impl ActionKind {
    pub const ALL: [ActionKind; 4] = [
        ActionKind::DockerPull,
        ActionKind::HfDownload,
        ActionKind::GitClone,
        ActionKind::ManualOnly,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ActionKind::DockerPull => "docker_pull",
            ActionKind::HfDownload => "hf_download",
            ActionKind::GitClone => "git_clone",
            ActionKind::ManualOnly => "manual_only",
        }
    }
}

/// Befehlsvorlage einer Art (DL-003/AK1): Werkzeug und Argumente, jedes einzeln.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ActionTemplate {
    /// Programm; `container` steht für das Programm der Container-Laufzeit
    pub tool: String,
    pub run: Vec<String>,
    /// Umgebungsvariable → Name im Schlüsselbund (DL-008/AK2); wahlweise
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(as = "Option<BTreeMap<String, String>>", optional)]
    pub secret_env: BTreeMap<String, String>,
    /// Installationshinweis, wenn das Werkzeug fehlt (DL-003/AK2)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub hint: String,
}

/// Ein Eintrag der Empfehlungsliste (DL-001/AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Entry {
    // Pflichtfelder mit Vorgabe, damit die Prüfung den Eintrag nennen kann (DL-001/AK3)
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub title: String,
    pub action: ActionKind,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub engine: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub tier: String,
    #[serde(default)]
    pub why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file: Option<String>,
    /// weitere Namen der Datei, etwa ältere; daran erkennt die Oberfläche eine selbst
    /// abgelegte Datei (START-003/AK1)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub other_names: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// Größe auf dem Datenträger in Bytes; Pflicht außer bei `manual_only`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub disk_bytes: Option<u64>,
    /// geschätzter GPU-Speicher in MiB (Modelle)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub vram_mib: Option<u64>,
    /// Felder, die an der Quelle belegt sind (DL-001/AK5)
    #[serde(default)]
    pub checked: Vec<String>,
}

impl Entry {
    /// Heißt die Datei unter `path` wie die dieses Eintrags oder wie eine ältere Fassung
    /// (CMD-010/AK1)?
    pub fn names_file(&self, path: &str) -> bool {
        let last = |p: &str| {
            p.trim_end_matches('/')
                .rsplit('/')
                .next()
                .map(str::to_string)
        };
        let name = last(path);
        self.file
            .iter()
            .chain(&self.other_names)
            .any(|f| !f.is_empty() && last(f) == name)
    }
}

/// Felder eines Eintrags, die `checked` nennen darf.
const ENTRY_FIELDS: [&str; 14] = [
    "id",
    "group",
    "title",
    "action",
    "source_url",
    "engine",
    "tier",
    "why",
    "image",
    "repo",
    "file",
    "url",
    "disk_bytes",
    "vram_mib",
];

/// Platzhalter der Befehlsvorlagen.
const PLACEHOLDERS: [&str; 5] = ["{image}", "{repo}", "{file}", "{url}", "{target}"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RecommendationList {
    /// eigene Fassung der Liste; eine höhere mitgelieferte führt zu einem Hinweis (DL-009/AK3)
    pub version: u64,
    #[serde(default)]
    pub actions: BTreeMap<String, ActionTemplate>,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

/// Fehler einer Liste mit Datei, Eintrag und Grund (DL-001/AK3).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{file}: {}{reason}", entry.as_ref().map(|e| format!("Eintrag „{e}“: ")).unwrap_or_default())]
pub struct ListError {
    pub file: String,
    pub entry: Option<String>,
    pub reason: String,
}

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
        && !id.starts_with('.')
}

/// Ein Wert, der als einzelnes Argument an ein Werkzeug geht: keine Option, kein Leerraum,
/// keine Steuerzeichen.
fn safe_arg(v: &str) -> bool {
    !v.is_empty() && !v.starts_with('-') && !v.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Relativer Pfad ohne `..` und ohne führenden Schrägstrich.
fn safe_rel(v: &str) -> bool {
    safe_arg(v)
        && !v.starts_with('/')
        && v.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

impl RecommendationList {
    /// Liest und prüft eine Liste; `file` erscheint in der Meldung (DL-001/AK3).
    pub fn from_toml(text: &str, file: &str) -> Result<RecommendationList, ListError> {
        let fail = |entry: Option<&str>, reason: String| ListError {
            file: file.to_string(),
            entry: entry.map(str::to_string),
            reason,
        };
        let list: RecommendationList =
            toml::from_str(text).map_err(|e| fail(None, e.to_string()))?;
        for (key, a) in &list.actions {
            let kind = ActionKind::ALL
                .into_iter()
                .find(|k| k.key() == key)
                .ok_or_else(|| fail(None, format!("unbekannte Art des Ladens „{key}“")))?;
            if kind == ActionKind::ManualOnly {
                return Err(fail(None, "manual_only hat keinen Befehl".into()));
            }
            if a.tool.trim().is_empty() || a.run.is_empty() {
                return Err(fail(None, format!("Befehl der Art {key} ist leer")));
            }
            for word in &a.run {
                let mut rest = word.as_str();
                while let Some(i) = rest.find('{') {
                    let tail = rest.get(i..).unwrap_or_default();
                    let end = tail.find('}').map_or(tail.len(), |e| e + 1);
                    let ph = tail.get(..end).unwrap_or_default();
                    if !PLACEHOLDERS.contains(&ph) {
                        return Err(fail(
                            None,
                            format!("Befehl der Art {key}: unbekannter Platzhalter {ph}"),
                        ));
                    }
                    rest = tail.get(end..).unwrap_or_default();
                }
            }
        }
        let mut ids = BTreeSet::new();
        for (n, e) in list.entries.iter().enumerate() {
            let number = format!("Nr. {}", n + 1);
            let at = Some(if e.id.is_empty() {
                number.as_str()
            } else {
                e.id.as_str()
            });
            if e.id.is_empty() {
                return Err(fail(at, "Pflichtfeld id fehlt".into()));
            }
            if !safe_id(&e.id) {
                return Err(fail(at, "Kennung nur aus a–z, 0–9, -, _ und .".into()));
            }
            if !ids.insert(e.id.clone()) {
                return Err(fail(at, "Kennung doppelt".into()));
            }
            for (name, value) in [
                ("group", &e.group),
                ("title", &e.title),
                ("source_url", &e.source_url),
                ("engine", &e.engine),
                ("why", &e.why),
            ] {
                if value.trim().is_empty() {
                    return Err(fail(at, format!("Pflichtfeld {name} fehlt")));
                }
            }
            if !e.source_url.starts_with("https://") {
                return Err(fail(at, "source_url muss mit https:// beginnen".into()));
            }
            let need = |name: &str, v: &Option<String>, check: fn(&str) -> bool| match v {
                None => Err(fail(at, format!("Pflichtfeld {name} fehlt"))),
                Some(v) if !check(v) => Err(fail(at, format!("{name} „{v}“ ist unzulässig"))),
                Some(_) => Ok(()),
            };
            match e.action {
                ActionKind::DockerPull => need("image", &e.image, safe_arg)?,
                ActionKind::HfDownload => {
                    need("repo", &e.repo, |r| {
                        safe_rel(r) && r.split('/').count() == 2
                    })?;
                    need("file", &e.file, safe_rel)?;
                }
                ActionKind::GitClone => need("url", &e.url, |u| {
                    safe_arg(u) && u.starts_with("https://") && repo_name(u).is_some()
                })?,
                ActionKind::ManualOnly => {}
            }
            if e.action != ActionKind::ManualOnly {
                if e.disk_bytes.is_none() {
                    return Err(fail(at, "Pflichtfeld disk_bytes fehlt".into()));
                }
                if !list.actions.contains_key(e.action.key()) {
                    return Err(fail(
                        at,
                        format!("kein Befehl für die Art {} in [actions]", e.action.key()),
                    ));
                }
            }
            if let Some(f) = e
                .checked
                .iter()
                .find(|f| !ENTRY_FIELDS.contains(&f.as_str()))
            {
                return Err(fail(at, format!("checked nennt unbekanntes Feld „{f}“")));
            }
        }
        Ok(list)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

/// Name des Verzeichnisses eines Repositories: letzter Teil der Adresse ohne `.git`.
fn repo_name(url: &str) -> Option<String> {
    let last = url.trim_end_matches('/').rsplit('/').next()?;
    let name = last.strip_suffix(".git").unwrap_or(last);
    (safe_rel(name) && !name.contains('/')).then(|| name.to_string())
}

/// Ziel des Werkzeugs (DL-007/AK1): `<dir>/<Herausgeber>/<Repository>` für Modelle,
/// `<dir>/_quellen/<Name>` für Repositories; Images liegen bei der Laufzeit.
pub fn target(entry: &Entry, download_dir: &str) -> Option<String> {
    let dir = download_dir.trim_end_matches('/');
    match entry.action {
        ActionKind::HfDownload => Some(format!("{dir}/{}", entry.repo.as_deref()?)),
        ActionKind::GitClone => Some(format!(
            "{dir}/_quellen/{}",
            repo_name(entry.url.as_deref()?)?
        )),
        ActionKind::DockerPull | ActionKind::ManualOnly => None,
    }
}

/// Lokaler Pfad eines geladenen Eintrags (DL-002/AK3): die Datei bzw. das Verzeichnis.
pub fn local_path(entry: &Entry, download_dir: &str) -> Option<String> {
    let t = target(entry, download_dir)?;
    match entry.action {
        ActionKind::HfDownload => Some(format!("{t}/{}", entry.file.as_deref()?)),
        _ => Some(t),
    }
}

/// Ein auszuführender Befehl: Programm, Argumente und Namen der Geheimnisse je Variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCommand {
    pub program: String,
    pub args: Vec<String>,
    pub secret_env: BTreeMap<String, String>,
    pub hint: String,
}

/// Bildet den Befehl eines Eintrags aus der Vorlage seiner Art (DL-003/AK1).
pub fn command(
    list: &RecommendationList,
    entry: &Entry,
    download_dir: &str,
    container_program: &str,
) -> Result<ToolCommand, String> {
    let a = list.actions.get(entry.action.key()).ok_or_else(|| {
        format!(
            "„{}“ lässt sich nicht laden, es gibt nur die Quelle {}",
            entry.title, entry.source_url
        )
    })?;
    let target = target(entry, download_dir).unwrap_or_default();
    let values: [(&str, String); 5] = [
        ("{image}", entry.image.clone().unwrap_or_default()),
        ("{repo}", entry.repo.clone().unwrap_or_default()),
        ("{file}", entry.file.clone().unwrap_or_default()),
        ("{url}", entry.url.clone().unwrap_or_default()),
        ("{target}", target),
    ];
    let args = a
        .run
        .iter()
        .map(|w| {
            values
                .iter()
                .fold(w.clone(), |acc, (k, v)| acc.replace(k, v))
        })
        .collect();
    let program = if a.tool == "container" {
        container_program.to_string()
    } else {
        a.tool.clone()
    };
    Ok(ToolCommand {
        program,
        args,
        secret_env: a.secret_env.clone(),
        hint: a.hint.clone(),
    })
}

/// Zustand eines Eintrags (DL-002/AK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum RecommendationState {
    NotInstalled,
    Downloading,
    Partial,
    Installed,
    Error {
        reason: String,
    },
    /// `manual_only`: nur die Quelle
    Manual,
}

/// Vermerk des Dienstes je Eintrag; überlebt einen Neustart (DL-002/AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Recorded {
    /// abgebrochen oder unterbrochen; Teile können vorliegen
    #[serde(default)]
    pub partial: bool,
    /// letzter Auftrag gescheitert, mit Grund
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// läuft gerade; nach einem Neustart heißt das „unvollständig“
    #[serde(default)]
    pub running: bool,
    /// vom Dienst geladen (DL-007/AK3)
    #[serde(default)]
    pub owned: bool,
    /// Digest eines geladenen Images
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// Modellordner, in den geladen wurde; der eingestellte kann sich ändern (MDL-018/AK4)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

impl Recorded {
    /// Das System hat diesen Eintrag geladen oder damit begonnen; was am vermerkten Ort
    /// liegt, stammt von ihm.
    pub fn begun(&self) -> bool {
        self.owned || self.partial || self.running || self.error.is_some()
    }
}

/// Bewertet den Zustand ohne Netz (DL-002/AK2, AK4). `present`: Datei liegt am Ablageort,
/// Image bei der Laufzeit, Verzeichnis des Repositories existiert.
pub fn entry_state(
    entry: &Entry,
    queued_or_running: bool,
    recorded: Option<&Recorded>,
    present: bool,
) -> RecommendationState {
    if entry.action == ActionKind::ManualOnly {
        return RecommendationState::Manual;
    }
    if queued_or_running {
        return RecommendationState::Downloading;
    }
    if let Some(r) = recorded {
        if let Some(reason) = &r.error {
            return RecommendationState::Error {
                reason: reason.clone(),
            };
        }
        if r.partial || r.running {
            return RecommendationState::Partial;
        }
    }
    if present {
        RecommendationState::Installed
    } else {
        RecommendationState::NotInstalled
    }
}

/// Ergebnis der Platzprüfung (DL-004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceVerdict {
    Ok,
    /// Ablage nicht ermittelbar: Hinweis statt Sperre (DL-004/AK3)
    Hint(String),
    Block(String),
}

pub fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// Freier Platz ≥ Größe − vorhandene Teile + Reserve (DL-004/AK1, AK2).
pub fn space_check(
    free: Option<u64>,
    disk_bytes: u64,
    existing: u64,
    reserve_gb: u64,
    target: &str,
) -> SpaceVerdict {
    let need = disk_bytes
        .saturating_sub(existing)
        .saturating_add(reserve_gb.saturating_mul(1_000_000_000));
    match free {
        None => SpaceVerdict::Hint(format!(
            "freier Platz von {target} nicht ermittelbar; benötigt werden {} einschließlich Reserve",
            gb(need)
        )),
        Some(f) if f < need => SpaceVerdict::Block(format!(
            "zu wenig Platz in {target}: benötigt {} (davon {reserve_gb} GB Reserve), frei {}",
            gb(need),
            gb(f)
        )),
        Some(_) => SpaceVerdict::Ok,
    }
}

/// Fortschritt eines Images aus den Zeilen der Laufzeit (DL-005/AK2): Schichten
/// `<Kennung>: <Zustand>`. Ohne lesbare Zeile bleibt er unbestimmt.
#[derive(Debug, Clone, Default)]
pub struct LayerProgress {
    seen: BTreeSet<String>,
    done: BTreeSet<String>,
    pub digest: Option<String>,
}

impl LayerProgress {
    pub fn feed(&mut self, line: &str) {
        let line = line.trim();
        if let Some(d) = line.strip_prefix("Digest: ") {
            self.digest = Some(d.trim().to_string());
            return;
        }
        let Some((id, status)) = line.split_once(": ") else {
            return;
        };
        if id.len() < 12 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
            return;
        }
        self.seen.insert(id.to_string());
        let status = status.trim();
        if status.starts_with("Pull complete") || status.starts_with("Already exists") {
            self.done.insert(id.to_string());
        }
    }

    /// (abgeschlossen, alle), wenn bestimmbar
    pub fn layers(&self) -> Option<(u64, u64)> {
        if self.seen.is_empty() {
            return None;
        }
        Some((self.done.len() as u64, self.seen.len() as u64))
    }
}

/// Gleitendes Mittel der Geschwindigkeit über 10 s (DL-005/AK4).
#[derive(Debug, Clone, Default)]
pub struct RateWindow {
    samples: VecDeque<(u64, u64)>,
}

pub const RATE_WINDOW_MS: u64 = 10_000;

impl RateWindow {
    pub fn push(&mut self, at_ms: u64, bytes: u64) {
        self.samples.push_back((at_ms, bytes));
        while self
            .samples
            .front()
            .is_some_and(|(t, _)| at_ms.saturating_sub(*t) > RATE_WINDOW_MS)
        {
            self.samples.pop_front();
        }
    }

    /// Bytes je Sekunde; `None`, solange nicht bestimmbar
    pub fn speed(&self) -> Option<u64> {
        let (t0, b0) = *self.samples.front()?;
        let (t1, b1) = *self.samples.back()?;
        let dt = t1.checked_sub(t0).filter(|d| *d > 0)?;
        Some(b1.saturating_sub(b0).saturating_mul(1000) / dt)
    }

    /// Restzeit in Sekunden; „unbekannt“ ohne Gesamtgröße oder Geschwindigkeit
    pub fn eta(&self, done: u64, total: Option<u64>) -> Option<u64> {
        let speed = self.speed().filter(|s| *s > 0)?;
        Some(total?.saturating_sub(done).div_ceil(speed))
    }
}

/// Zustand eines Auftrags (Spec v1.10 §8.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DownloadState {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

/// Ein Auftrag, wie Oberfläche und `infvr-ctl` ihn sehen (DL-005).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct DownloadJob {
    pub id: String,
    /// Eintrag der Empfehlungsliste oder `engine:<Art>/<Variante>` beim Bezug eines Images
    pub entry: String,
    pub title: String,
    pub state: DownloadState,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_done: Option<u64>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_total: Option<u64>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers_done: Option<u64>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers_total: Option<u64>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_bps: Option<u64>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eta_s: Option<u64>,
    /// letzter Fehler, Hinweis oder letzte Zeile des Werkzeugs
    pub message: String,
    /// angezeigter Befehl, ohne Geheimnisse (DL-008/AK2)
    pub command: String,
    /// Ziel: Verzeichnis bzw. Ablage der Laufzeit
    pub target: String,
    /// nach dem Bezug angebotene Vorlagen (DL-007/AK5)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub templates: Vec<String>,
    /// letzte Zeilen der Ausgabe, nur in der Abfrage `downloads` (DL-003/AK7)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub lines: Vec<String>,
}

/// Ein Eintrag mit Zustand, wie die Abfrage ihn liefert (DL-002/AK3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EntryView {
    pub entry: Entry,
    pub state: RecommendationState,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_bytes: Option<u64>,
    /// von InfVR selbst geladen und daher von ihm löschbar (DL-007/AK3); sonst fehlt das Feld
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owned: Option<bool>,
}

/// Antwort der Abfrage `recommendations`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Recommendations {
    pub entries: Vec<EntryView>,
    /// `own` oder `shipped`
    pub origin: String,
    pub version: u64,
    /// Hinweise, etwa eine neuere mitgelieferte Fassung (DL-009/AK3) oder eine fehlerhafte
    /// eigene Fassung (DL-001/AK3)
    #[serde(default)]
    pub notes: Vec<String>,
}
