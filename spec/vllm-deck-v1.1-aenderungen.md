# Änderungen zur Spezifikation `vllm-deck` — v1.1

- **Status:** vom Auftraggeber am 04.12.2026 abgenommen, mit zwei Ergänzungen (Rezepte über die Oberfläche verwalten, Grenzen im Einstellungsbereich), die hier eingearbeitet sind
- **Bezug:** ändert und ergänzt [`vllm-deck-v1.0.md`](vllm-deck-v1.0.md); wo beide sich widersprechen, gilt dieses Dokument
- **Anlass:** Präzisierungen des Auftraggebers vom 04.12.2026 und Befunde aus der Dokumentation von Radiance
- **Verhalten im Einzelnen:** [`req/18-zielprodukt-engine-launcher.md`](../req/18-zielprodukt-engine-launcher.md) — dieses Dokument hält die Entscheidungen zu Umfang, Architektur und Datenmodell fest, die Requirements das prüfbare Verhalten

## Ä1 — Ziel und Nicht-Ziele

Unverändert: schlanke, lokal arbeitende Steuerzentrale für fremde Inferenz-Engines; kein Chat außer der Smoke-Test-Konsole; kein Vulkan; keine Cluster.

Geändert:

| v1.0 | v1.1 |
|---|---|
| „Kein Python-Environment-Installer" | Die App bietet Engines zum Bezug an und installiert sie auf ausdrückliche Aktion in ein eigenes Verzeichnis. Systempakete, Treiber und GPU-Laufzeiten installiert sie nie; dafür prüft sie Voraussetzungen und gibt Installationshinweise. |
| keine ausgehenden Verbindungen | Ausnahme: vom Benutzer ausgelöster Bezug oder Aktualisierung einer Engine. Weiterhin keine Telemetrie, keine selbsttätigen Prüfungen. |
| Linux zuerst, andere Systeme in Phase 4 | unverändert, aber macOS und Windows nur noch SOLL |
| ein Server, implizit | ausdrücklich höchstens ein Server; mehrere sind zurückgestellt |

## Ä2 — Engines

| | vLLM | Radiance |
|---|---|---|
| Art | Python-Paket | eigenständiges, kompiliertes Programm (C++/HIP); kein vLLM-Derivat |
| unterstützte Version | laufend, über Schema-Ermittlung | ab 2.0 |
| Parameterübergabe | Kommandozeilen-Flags | YAML-Konfigurationsdatei (`--config`), gegliedert, mehrere Modelle je Server |
| Schema-Ermittlung | Auslesen des `argparse`-Objekts, ersatzweise Hilfeausgabe | Hilfeausgabe (`radiance --help`) |
| Bezug über die App | isolierte Python-Umgebung je Installation | Quellcode-Build für die GPU-Familie des Rechners |
| eigene Konfigurationsprüfung | — | `--check` |

## Ä3 — Architektur: Hintergrunddienst und Oberfläche

Der Server soll das Schließen der Oberfläche überleben, und die wieder geöffnete Oberfläche soll dieselbe Instanz zeigen. Dafür wird die Anwendungslogik aus dem Prozess der Oberfläche herausgelöst.

```text
┌────────────────┐  lokaler Kanal   ┌──────────────────────────────┐   Pseudo-Terminal   ┌────────────┐
│ Oberfläche     │◄────────────────►│ Hintergrunddienst            │◄───────────────────►│ Engine     │
│ (Tauri-Fenster │  nur für den     │ Zustandsmaschine, Ringspeicher│   eigene           │ (vLLM /    │
│  oder Browser) │  Benutzer        │ Sitzungsprotokoll, Adapter    │   Prozessgruppe    │  Radiance) │
└────────────────┘                  └──────────────────────────────┘                     └────────────┘
   kommt und geht                      lebt, solange ein Server läuft                     hängt am Dienst
```

- **Hintergrunddienst** (neues Paket, z. B. `crates/daemon`): besitzt Pseudo-Terminal, Zustandsmaschine, Ringspeicher, Sitzungsprotokoll und Adapter. Startet bei Bedarf, höchstens einmal je Benutzer, und beendet sich, wenn kein Server läuft und keine Oberfläche verbunden ist.
- **Oberfläche** (`app-tauri`): dünner Client. Schließen mit Warnung; auf Wunsch läuft der Server weiter und der Prozess der Oberfläche endet vollständig.
- **Kanal:** in der ausgelieferten App ein Unix-Domain-Socket mit Zugriff nur für den Benutzer, kein TCP-Port. Im Entwicklungsmodus HTTP und WebSocket auf der Loopback-Adresse.
- **Entwicklungsserver** (`dev-server`): derselbe Dienst mit dem zweiten Kanal. Das Schließen des Browser-Tabs entspricht dem Schließen der Oberfläche; Wiederverbinden ist damit schon im Browser testbar.
- **Schutz vor unverwalteten Prozessen:** Die Engine hängt am Dienst. Fällt der Dienst aus, wird die Prozessgruppe der Engine beendet. Fällt nur die Oberfläche aus, läuft der Server weiter. Das ersetzt die Regel aus FR-06, nach der ein Absturz der Oberfläche die Engine beendet.
- **Versionen:** Dienst und Oberfläche prüfen beim Verbinden ihre Version gegeneinander.
- **Zweites Öffnen:** holt das bestehende Fenster nach vorn; es entsteht keine zweite Verwaltung desselben Servers.
- **Speicher und Grenzen:** Die Begrenzung gilt dem Ausgabeverlauf, nicht dem Umfang der Anwendung: Die Ausgabe der Engine vergrößert den Speicherbedarf von Dienst und Oberfläche nur bis zu einer festen Schranke (req/18, RES-001; Klarstellung vom 05.12.2026, ersetzt die frühere Angabe von 150 MB für Dienst und Oberfläche zusammen). Die Grenzen für Terminalverlauf und Sitzungsprotokolle sind im Einstellungsbereich bearbeitbar und werden in greifbaren Größen angegeben (Zeilenzahl statt Bytes); die Oberfläche zeigt den daraus zu erwartenden Bedarf. Der Speicherbedarf des Dienstes allein folgt aus der eingestellten Zeilenzahl.

## Ä4 — Datenmodell

Skizze; Namen sind Vorschläge.

```rust
pub struct EngineInstallation {
    pub id: Uuid,
    pub name: String,
    pub kind: EngineKind,                 // Vllm | Radiance
    pub launcher: Vec<String>,            // Programm und feste Argumente; Python nur bei Python-Engines
    pub origin: InstallOrigin,            // Managed { dir } | External
    pub detected_version: String,
    pub content_fingerprint: String,      // erkennt Änderungen bei gleicher Version
    pub default_env: BTreeMap<String, String>,
}

pub enum ParamDelivery {
    CliArgs,                              // vLLM
    ConfigFile { format: ConfigFormat, flag: String },   // Radiance: YAML, "--config"
}

pub struct ParamSchema {
    pub sections: Vec<SectionDef>,        // vLLM: ein Abschnitt; Radiance: server, memory, scheduler, models
    pub source: SchemaSource,             // Introspection | HelpOutput | HelpOutputFallback
}
pub struct SectionDef {
    pub key: String,
    pub repeatable: bool,                 // z. B. je Modell
    pub params: Vec<ParamDefinition>,     // entspricht FlagDefinition aus v1.0
}

pub struct ServerPreset {
    pub id: Uuid,
    pub name: String,
    pub engine_id: Uuid,
    pub models: Vec<ModelEntry>,          // genau einer bei Engines mit einem Modell je Server
    pub values: BTreeMap<ParamPath, serde_json::Value>,
    pub env_vars: BTreeMap<String, String>,
    pub raw_extra: Vec<String>,           // Argumente bzw. nicht zuordenbare Konfigurationsteile
    pub schema_version_snapshot: String,
    pub updated_at: DateTime<Utc>,
}
```

Die Round-Trip-Invariante aus §6.1 gilt je Übergabeform: für die Shell-Zeile bei `CliArgs`, für den Text der Konfigurationsdatei bei `ConfigFile`.

## Ä5 — Bezug von Engines und Voraussetzungsprüfung

- **Rezeptdatei** je Engine: Varianten, Voraussetzungen mit Prüfkommando und Mindestversion, Installationshinweise je Distribution, Schritte für Bezug und Aktualisierung. Mitgelieferte Rezepte sind Vorlagen.
- **Verwaltung über die Oberfläche:** Rezepte werden dort angezeigt, bearbeitet, dupliziert und auf die Vorlage zurückgesetzt; niemand muss Dateien von Hand ändern. Sie bleiben lesbare lokale Dateien. Vor dem Ausführen zeigt die Oberfläche die Schritte, wie sie laufen werden, und kennzeichnet angepasste Rezepte.
- **Ablauf:** Voraussetzungen prüfen → Schritte im Pseudo-Terminal ausführen, Ausgabe wie bei einem Server → Installation prüfen und registrieren.
- **Ort:** je Installation ein eigenes Unterverzeichnis unter `$XDG_DATA_HOME/vllm-deck/engines/`, vollständig entfernbar.
- **Grenze:** Die App ruft nie die Paketverwaltung des Systems auf und verlangt keine Administratorrechte.
- **Rückfall:** Scheitert ein Rezept, bleibt das manuelle Registrieren einer selbst installierten Engine.

## Ä6 — Geänderte Einzelanforderungen

| v1.0 | Änderung |
|---|---|
| FR-02 | Registrierung über das Programm der Engine; Python-Interpreter nur für Python-Engines; Voraussetzungsprüfung als Teil der Registrierung |
| FR-03 | Hauptweg der Schema-Ermittlung je Adapter; Warnhinweis nur, wenn der Hauptweg einer Engine ausfällt |
| FR-04 | Kategorien und Suche gelten auch für Schlüssel einer Konfigurationsdatei |
| FR-05 | bei Datei-konfigurierten Engines Vorschau und Bearbeitung der erzeugten Datei |
| FR-06 | Frist bis zur Eskalation je Engine (Radiance: 30 s Standard zum Abarbeiten); Absturz der Oberfläche beendet den Server nicht |
| FR-07 | Export ohne Geheimnisse, mit Platzhalter |
| FR-08 | VRAM-Schätzung je Engine; ohne passende Grundlage „keine Schätzung möglich"; keine Telemetrie-Abfragen ohne verbundene Oberfläche |
| FR-09 | zusätzliche Modellorte und -formate je Engine |
| neu | Schließen mit Warnung, Weiterlaufen, Wiederverbinden mit derselben Instanz |
| neu | Bezug und Aktualisierung von Engines, Voraussetzungsprüfung |

## Ä7 — Tests

Ergänzend zu §6:

- **Container, Stufe 1:** Linux-spezifische Tests (Pseudo-Terminal, Prozessgruppen, Signale, Hintergrunddienst, Wiederverbinden) laufen in einem Linux-Container und damit auch von einem Windows-Rechner aus. Weder Python noch Engine nötig.
- **Container, Stufe 2:** enthält ein echtes vLLM ohne GPU; nachgewiesen werden Registrieren, Voraussetzungsprüfung und Schema-Ermittlung auf beiden Wegen. Die Version ist festgeschrieben; ein zusätzlicher Lauf gegen die neueste Version zeigt früh, ob ein Update die Ermittlung bricht.
- **Mock-Engine:** zusätzlich die Übergabe per Konfigurationsdatei und ein eigener Prüfaufruf.
- **Zielhardware:** Start bis „bereit", Inferenz und der Leistungsvergleich „über die App gestartet" gegen „aus der Shell gestartet" bleiben den Hardware-Tests vorbehalten.

## Ä8 — Phasenplan

| Phase | zusätzlich zu v1.0 |
|---|---|
| 1 | Hintergrunddienst mit lokalem Kanal; gegliedertes Parametermodell; beide Übergabeformen in der Kernlogik; Container-Umgebung Stufe 1 |
| 2 | Wiederverbinden und Schließen mit Warnung; Voraussetzungsprüfung; Radiance-Adapter mit Konfigurationsdatei; Container-Umgebung Stufe 2 |
| 2 (zusätzlich) | Einstellungsbereich für Grenzen von Verlauf und Protokollen |
| 3 | Bezug und Aktualisierung von Engines; Rezeptverwaltung in der Oberfläche; Quellcode-Build von Radiance für die GPU-Familie |
| 4 | unverändert; mehrere Server als mögliche Erweiterung |

## Offen

1. Format der Ausgabe von `radiance --help` und Verhalten von `/health` während des Ladens — an einer Installation zu erheben.
2. Zeitgrenze von 3 s für die Registrierung (FR-02) — an echtem vLLM messen.
3. Zulässige Abweichung beim Leistungsvergleich für Radiance.

Entschieden am 04.12.2026: Mehrere Modelle je Server sind Sache der Engine. Die Oberfläche stellt wiederholbare Abschnitte des Schemas allgemein dar (hinzufügen, entfernen); einen Sonderfall für Modelle gibt es nicht.
