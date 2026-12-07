# Spezifikation `vllm-deck` — v1.2: Modellkatalog (Entwurf)

- **Status:** Entwurf vom 07.12.2026, vom Auftraggeber noch nicht abgenommen
- **Bezug:** ergänzt [`vllm-deck-v1.0.md`](vllm-deck-v1.0.md) und [`vllm-deck-v1.1-aenderungen.md`](vllm-deck-v1.1-aenderungen.md)
- **Anlass:** „Ich will einen Modellkatalog anlegen können. Ich will auf die Modelle auf dem Datenträger zeigen können." (Auftraggeber, 07.12.2026)
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md), Abschnitt „Modellkatalog", MDL-003 bis MDL-017. Dieses Dokument legt Begriffe, Datenmodell, Schnittstellen und Abläufe fest; die Requirements das prüfbare Verhalten.

## 1 — Ziel und Abgrenzung

Der Katalog ist ein Verzeichnis von **Verweisen** auf Modelle, die bereits auf dem Rechner liegen. Der Benutzer zeigt auf einen Ordner oder eine Datei, der Katalog merkt sich den Ort, liest ab, was sich aus den Dateien ablesen lässt, und bietet das Modell überall dort an, wo ein Modell gewählt wird.

Heute kennt die Anwendung nur den Hugging-Face-Cache (MDL-001) und sonst ein freies Textfeld. Wer Modelle in eigenen Ordnern hält, muss Pfade tippen, sieht weder Größe noch Kontextlänge und findet seine Presets nur über die Zeichenkette des Pfads wieder.

**Der Katalog tut:** Verweise führen, Modelle in hinterlegten Ordnern finden, Angaben aus lokalen Dateien anzeigen, Verwendbarkeit je Engine zeigen, Presets an Modelle binden, verschobene Modelle neu zuweisen.

**Der Katalog tut nicht** (unverändert Nicht-Ziele):

- keine Suche und kein Download von Modellen aus dem Netz, keine Abfrage von Modellkarten
- kein Kopieren, Verschieben, Umbenennen oder Löschen von Modelldateien
- keine Umwandlung zwischen Formaten
- keine selbsttätige Suche über das ganze Dateisystem
- keine dauerhafte Überwachung von Ordnern

## 2 — Begriffe

| Begriff | Bedeutung |
|---|---|
| **Ort** | Wo ein Modell liegt: ein Pfad auf dem Datenträger (Ordner oder Datei) oder ein Bezeichner im Hugging-Face-Cache (`org/name`). |
| **Eintrag** | Ein Modell im Katalog: Ort, stabile Kennung, eigene Angaben des Benutzers. |
| **Quelle** | Woher Einträge kommen: einzeln aufgenommen, ein hinterlegter Modellordner, der Hugging-Face-Cache oder ein vom Adapter beigesteuerter Ort. |
| **Format** | Wie das Modell vorliegt, z. B. „Hugging-Face-Ordner". Bestimmt, welche Engine es laden kann. |
| **Angaben** | Aus den Dateien abgelesen (Größe, Architektur, Kontextlänge …). Abgeleitet, jederzeit neu ermittelbar. |
| **Eigene Angaben** | Vom Benutzer eingegeben (Anzeigename, Schlagworte, Notiz). Nicht ableitbar, deshalb Teil der Katalogdatei. |
| **Zustand** | vorhanden · nicht gefunden · nicht lesbar. |

## 3 — Abläufe

**Ein Modell aufnehmen (MDL-003).** Bereich „Modelle" → „Modell hinzufügen" → Ordner oder Datei wählen bzw. Pfad einfügen → Vorschau des Erkannten (Format, Name, Größe, Kontextlänge, verwendbare Engines) → „Aufnehmen". Wird kein Format erkannt, steht das in der Vorschau, und das Aufnehmen bleibt möglich.

**Einen Modellordner hinterlegen (MDL-004).** „Quelle hinzufügen" → Ordner wählen → der Katalog durchsucht ihn bis zur Suchtiefe und führt jedes erkannte Modell auf. Später hinzugekommene Modelle erscheinen nach dem nächsten Einlesen von selbst.

**Ein Modell verwenden (MDL-011).** Im Katalog „Preset anlegen" oder im Parameter-Editor die Modellauswahl öffnen. Die Auswahl sucht im Katalog, zeigt Größe und Kontextlänge und stellt für die gewählte Engine verwendbare Einträge nach vorn.

**Ein Modell ist umgezogen (MDL-013).** Der Eintrag zeigt „nicht gefunden". „Pfad neu zuweisen" → neuen Ort wählen → Prüfung auf gleiches Format → übernehmen. Alle Presets des Eintrags starten danach mit dem neuen Pfad.

## 4 — Datenmodell

Skizze in der Art des vorhandenen Codes; Namen sind Vorschläge.

```rust
// --- Katalogdatei: $config/models.toml (vom Benutzer bestimmt) -----------------
pub struct CatalogFile {
    pub format: u64,                    // Dateiformat, beginnt bei 1
    pub sources: Vec<CatalogSource>,
    pub entries: Vec<CatalogEntry>,     // einzeln aufgenommene und solche mit eigenen Angaben
    pub hidden: Vec<LocationKey>,       // ausgeblendete Funde aus Quellen
}

pub struct CatalogSource {
    pub id: Uuid,
    pub kind: SourceKind,
    pub enabled: bool,
}
pub enum SourceKind {
    Folder { path: PathBuf, max_depth: u8 },   // Vorgabe 4
    HfCache,                                   // eingebaut, nicht entfernbar
    Adapter { engine: String, key: String },   // vom Adapter beigesteuert
}

pub struct CatalogEntry {
    pub id: Uuid,
    pub location: ModelLocation,
    pub origin: Origin,                 // Manual | Source(Uuid)
    pub display_name: Option<String>,
    pub tags: Vec<String>,
    pub note: Option<String>,
    pub added_at: String,               // RFC 3339
}
pub enum ModelLocation {
    Path(PathBuf),                      // wie eingegeben, absolut
    HubId(String),                      // "org/name" im Hugging-Face-Cache
}

// --- Zwischenspeicher: $cache/models/ (abgeleitet, löschbar) ---------------------
pub struct ModelFacts {
    pub formats: Vec<String>,           // Formatkennungen, leer = unbekannt
    pub size_bytes: Option<u64>,
    pub architecture: Option<String>,
    pub max_context: Option<u64>,
    pub dtype: Option<String>,
    pub quantization: Option<String>,
    pub weight_files: Option<u32>,
    pub modified: Option<String>,
    pub fingerprint: String,            // erkennt Änderungen, siehe §6
    pub problems: Vec<String>,          // z. B. "config.json nicht lesbar"
}

// --- Was die Oberfläche erhält -----------------------------------------------------
pub struct CatalogItem {
    pub entry: CatalogEntry,
    pub state: EntryState,              // Present | Missing | Unreadable
    pub facts: Option<ModelFacts>,
    pub engines: Vec<EngineFit>,        // je registrierter Engine: verwendbar ja/nein
    pub preset_count: u32,
    pub last_used: Option<String>,
    pub running: bool,
}
```

**Kennung eines Eintrags.** Presets verweisen auf Einträge, auch auf solche, die nur über eine Quelle gefunden wurden und nicht in der Katalogdatei stehen. Die Kennung wird deshalb aus dem Ortsschlüssel berechnet (UUID Version 5) und ist damit stabil, ohne gespeichert zu sein. Beim Neuzuweisen des Pfads behält der Eintrag seine Kennung und wandert, falls nötig, in die Katalogdatei.

**Ortsschlüssel.** Für einen Pfad der aufgelöste absolute Pfad (Verknüpfungen aufgelöst), für einen Cache-Eintrag der Bezeichner. Zwei Wege zum selben Ort ergeben denselben Schlüssel und damit einen Eintrag (MDL-003 AK4, MDL-004 AK3). Ein Pfad, der in den Hugging-Face-Cache zeigt, wird dem zugehörigen Cache-Eintrag zugeordnet.

**Was in der Katalogdatei steht.** Quellen, einzeln aufgenommene Einträge, Einträge mit eigenen Angaben, ausgeblendete Funde. Reine Funde aus Quellen stehen nicht darin; sie ergeben sich bei jedem Einlesen neu. Die Datei bleibt dadurch klein und unter Versionskontrolle lesbar.

**Verknüpfung mit Presets.** `LaunchSettings` erhält ein optionales Feld `model_entry: Option<Uuid>` neben dem bestehenden `model_ref`. Beim Start gilt: Ist `model_entry` im Katalog auflösbar, wird dessen Ort übergeben; sonst `model_ref`. Beim Speichern schreibt das System beide, damit die Preset-Datei für sich allein verwendbar bleibt (MDL-012 AK3). Bestehende Presets ohne `model_entry` laden unverändert; ein Preset wird einem Eintrag zugeordnet, sobald seine Modellangabe einem Ortsschlüssel entspricht.

## 5 — Erkennung von Formaten

Die Kernlogik kennt genau ein Format; alle weiteren steuern die Adapter bei (MDL-006).

| Format | Erkannt an | Wer kennt es |
|---|---|---|
| `hf-ordner` | Ordner mit `config.json` (gültiges JSON-Objekt) und mindestens einer Gewichtsdatei (`*.safetensors`, `*.bin`) | Kernlogik |
| weitere, z. B. Containerdatei einer Engine | Dateiendung oder Kennzeichendatei laut Adapter | jeweiliger Adapter |

Erweiterung der Adapter-Schnittstelle (neben dem bestehenden `uses_hf_cache`):

```rust
fn model_formats(&self) -> Vec<ModelFormat>;          // Kennung, Bezeichnung, Erkennungsmerkmal
fn model_sources(&self, env: &Env) -> Vec<SourceKind>; // z. B. eigener Cache der Engine
fn model_argument(&self, loc: &ModelLocation) -> String; // was an die Engine übergeben wird
```

Regeln:

- Die Erkennung lädt nie Gewichte. Sie liest Verzeichniseinträge und Beschreibungsdateien, je Modell höchstens **8 MiB** (MDL-006 AK3).
- Ein Ort kann mehrere Formate erfüllen; alle werden geführt.
- Kein Format erkannt: beim Einlesen einer Quelle kein Eintrag, beim einzelnen Aufnehmen ein Eintrag mit unbekanntem Format.
- Verwendbar ist ein Eintrag für eine Engine, wenn deren Adapter eines seiner Formate meldet. Das ist ein Hinweis, keine Sperre (MDL-008).

**Angaben aus einem `hf-ordner`.** Quelle ist `config.json`, für die Größe der Safetensors-Index bzw. die Summe der Gewichtsdateien; beides liest der vorhandene Code für die VRAM-Schätzung bereits (`read_model_config`, `checkpoint_bytes`, `ModelArch::from_config`). Der Katalog verwendet dieselben Funktionen, damit Katalog und Schätzung nie voneinander abweichen. Welche Schlüssel der `config.json` für Kontextlänge, Datentyp und Quantisierung gelten, wird an den vorhandenen Beispielkonfigurationen der Schätzer-Tests festgelegt und dort geprüft; was sich nicht eindeutig ablesen lässt, bleibt „unbekannt".

**Noch zu belegen:** welche Formate vLLM außer dem Hugging-Face-Ordner lädt, und die Erkennungsmerkmale der Radiance-Formate (laut Anleitung Containerdateien `.rad` und ein eigener Cache unter `~/.cache/radiance/hf`). Ein Adapter meldet ein Format erst, wenn es an Dokumentation oder Installation belegt ist.

## 6 — Einlesen

1. Katalogdatei laden; ist sie beschädigt, Fehler mit Stelle melden, Datei nicht anfassen, mit leerem Katalog weiterlaufen (MDL-016 AK4).
2. Für jede eingeschaltete Quelle die Orte bestimmen: Ordner in der Breite bis `max_depth` durchsuchen; ein als Modell erkannter Ordner wird nicht weiter durchsucht; nicht lesbare Ordner und Kreise werden übersprungen und gemeldet.
3. Funde mit den Einträgen der Katalogdatei über den Ortsschlüssel zusammenführen; ausgeblendete Funde weglassen.
4. Je Eintrag den Zustand bestimmen und den Fingerabdruck bilden. Stimmt er mit dem Zwischenspeicher überein, werden die Angaben von dort genommen; sonst neu ermittelt.
5. Belegten Speicherplatz für Einträge ohne gültigen Wert im Hintergrund nachtragen; die Liste ist vorher schon sichtbar (MDL-007 AK5).

**Fingerabdruck:** Namen, Größen und Änderungszeiten der Beschreibungs- und Gewichtsdateien. Der Inhalt der Gewichte wird nicht gelesen.

**Grenzen:** je Quelle höchstens 20 000 besuchte Ordner, danach Abbruch mit Hinweis. Ein Katalog mit 500 unveränderten Einträgen ist in **2 s** eingelesen (MDL-014 AK5); der Wert ist ein Vorschlag und an einem echten Bestand zu messen.

**Wann:** beim Öffnen der Katalogansicht, beim Öffnen der Modellauswahl, wenn der letzte Stand älter als eine Minute ist, und auf „Neu einlesen". Nie, solange keine Oberfläche verbunden ist. Das Einlesen läuft im Hintergrunddienst, ist abbrechbar und berührt einen laufenden Server nicht.

**Verschwundene Modelle:** Ein Eintrag aus einer Quelle ohne eigene Angaben und ohne Presets verschwindet mit seinen Dateien. Jeder andere Eintrag bleibt und zeigt „nicht gefunden" (MDL-013).

## 7 — Schnittstelle des Hintergrunddienstes

Der Katalog gehört dem Dienst; Oberfläche und Entwicklungsmodus sind Clients. Befehle in der bestehenden Benennung:

| Befehl | Zweck |
|---|---|
| `catalog.list` | Einträge, Quellen, Stand des Einlesens |
| `catalog.probe { path }` | Vorschau des Erkannten, ohne aufzunehmen |
| `catalog.add { path }` | einzeln aufnehmen |
| `catalog.update { id, display_name, tags, note }` | eigene Angaben ändern |
| `catalog.reassign { id, path }` | Pfad neu zuweisen; meldet Abweichungen vor dem Übernehmen |
| `catalog.remove { id }` | Verweis entfernen; meldet betroffene Presets |
| `catalog.hide { id }` / `catalog.unhide { id }` | Fund aus einer Quelle aus- und einblenden |
| `catalog.sources.add { path, max_depth }` / `.remove { id }` / `.enable { id, enabled }` | Quellen verwalten |
| `catalog.scan` / `catalog.scan.cancel` | neu einlesen, abbrechen |

Ereignisse: `catalog.changed` (Liste hat sich geändert), `catalog.scan.progress` (besuchte Orte, gefundene Modelle, aktueller Ordner).

Das bestehende `models.list` bleibt, bis die Modellauswahl des Editors auf `catalog.list` umgestellt ist, und entfällt dann. Die Typen der Schnittstelle werden wie üblich aus den Rust-Typen erzeugt.

## 8 — Ablage

| Was | Wo | Eigenschaft |
|---|---|---|
| Katalogdatei | `$config/models.toml` | menschenlesbar, stabile Reihenfolge, von Hand änderbar, atomar geschrieben |
| Abgeleitete Angaben | `$cache/models/` | löschbar ohne Verlust; je Eintrag Angaben und Fingerabdruck |
| Zuletzt verwendet | beim Preset bzw. im Zustand des Dienstes | kein Teil der Katalogdatei, damit sie sich nicht bei jedem Start ändert |

`$config` und `$cache` sind die bestehenden Verzeichnisse der Anwendung. Pfade in der Katalogdatei stehen so, wie der Benutzer sie eingegeben hat; verglichen wird über den Ortsschlüssel.

## 9 — Oberfläche

- **Neuer Reiter „Modelle"** zwischen „Parameter" und „Engines": Liste mit Suche, Filtern und Sortierung (MDL-010), rechts die Einzelheiten des gewählten Eintrags mit Angaben, eigenen Angaben, Presets und Speicherschätzung (MDL-017).
- **Quellen** in derselben Ansicht als einklappbarer Abschnitt: Ordner mit Suchtiefe, eingebaute Quellen mit Schalter, „Neu einlesen" mit Fortschritt.
- **Modellauswahl im Editor:** ersetzt das Textfeld mit Vorschlagsliste durch eine durchsuchbare Auswahl aus dem Katalog; die freie Eingabe bleibt als letzte Zeile der Auswahl.
- **Preset-Leiste:** gruppiert nach Katalogeintrag und zeigt dessen Anzeigenamen statt des Pfads.

Entwürfe dafür gibt es noch nicht; sie folgen der Reihe D in `design/`. Ein zusätzlicher Reiter ist eine neue Ansicht im bestehenden Rahmen, kein Umbau der Oberfläche.

## 10 — Tests

Alles läuft ohne GPU und ohne echte Modelle in der Container-Umgebung Stufe 1.

- **Modellbäume als Prüfdaten:** ein Hilfsbaustein erzeugt winzige Modelle (gültige `config.json`, wenige Bytes große Gewichtsdateien, Safetensors-Index mit beliebiger Gesamtgröße), dazu unvollständige Ordner, Verknüpfungen im Kreis und nicht lesbare Ordner.
- **Nur lesend (MDL-015 AK1):** Namen, Größen, Änderungszeiten und Inhalte des Baums vor und nach einem vollen Durchlauf vergleichen.
- **Eindeutigkeit:** derselbe Ort über Pfad, Verknüpfung und Quelle ergibt einen Eintrag.
- **Presets:** alte Preset-Dateien laden unverändert; Neuzuweisen wirkt auf alle zugeordneten; Zuordnung nicht auflösbar → Modellangabe aus der Datei.
- **Robustheit:** beschädigte Katalogdatei, beschädigte `config.json`, während des Einlesens verschwindende Ordner.
- **Grenzwerte:** 500 Einträge einlesen und filtern; Lesemenge je Modell.
- **Simulierte Engine:** meldet ein eigenes Format über Dateiendung, damit Adapter-Formate ohne echte Engine prüfbar sind.

## 11 — Einordnung in den Phasenplan

Der Katalog wird **Phase 4**. Die bisherige Phase 4 der Spec v1.0 (weitere Laufzeitumgebungen, macOS, Windows) wird **Phase 5**. Grund: `tools/check-ak.ps1 -Phase n` prüft alle Requirements bis Phase n, und der Katalog soll vor den nachrangigen Themen kommen. Die Prüfung von Phase 3 bleibt von den neuen Requirements unberührt.

Reihenfolge innerhalb der Phase:

1. Kernlogik: Datenmodell, Ortsschlüssel, Erkennung, Zusammenführen, Katalogdatei (MDL-006, MDL-016, Teile von MDL-003/004).
2. Dienst: Einlesen im Hintergrund, Zwischenspeicher, Befehle und Ereignisse (MDL-005, MDL-007, MDL-013, MDL-014, MDL-015).
3. Presets: Zuordnung, Gruppierung, Start mit aufgelöstem Ort (MDL-011, MDL-012).
4. Oberfläche: Reiter „Modelle", Modellauswahl, Preset-Leiste (MDL-008, MDL-009, MDL-010, MDL-017).

## 12 — Offen

1. **Formate außer dem Hugging-Face-Ordner.** Für vLLM und Radiance zu belegen (§5). Bis dahin erkennt der Katalog nur `hf-ordner`; alles andere lässt sich einzeln mit unbekanntem Format aufnehmen.
2. **Suchtiefe.** Vorgabe 4 Ebenen ist ein Vorschlag; passt sie zum tatsächlichen Aufbau der Modellordner?
3. **Zeitgrenze für das Einlesen.** 2 s für 500 Einträge ist ungemessen.
4. **Andere Laufzeitumgebungen (Phase 5).** Läuft die Engine später in einem Container oder auf einem anderen Rechner, gilt ein Pfad dort nicht ohne Weiteres. Die Abbildung von Pfaden ist nicht Teil dieser Spec.
5. **Löschen von Modelldateien.** Bewusst ausgeschlossen. Falls später gewünscht, wäre es eine eigene Anforderung mit eigener Bestätigung.
