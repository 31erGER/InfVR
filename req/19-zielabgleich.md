# 19 — Abgleich: Referenzkatalog gegen Zielprodukt

Diese Datei enthält keine Anforderungen. Sie ordnet den Referenzumfang von LM Studio (Dateien 01–17) dem Zielprodukt zu, wie es `18-zielprodukt-engine-launcher.md` auf Grundlage der Spec [`spec/infvr-v1.0.md`](../spec/infvr-v1.0.md) beschreibt.

## Ergebnis in Kürze

Das Zielprodukt ist bewusst viel schmaler als LM Studio. LM Studio bettet Engines ein und baut darum Chat, Modellkatalog, eigene APIs, CLI, SDKs und Online-Dienste. Das Zielprodukt startet und überwacht den Prozess einer fremden Engine und macht deren Parameter bedienbar. Daraus folgt:

- **Verbindlich für das Ziel ist Datei 18.** Die Dateien 01–17 sind Nachschlagewerk und Ideenvorrat, kein Auftrag.
- Der größte Teil der Referenz **entfällt** oder ist **Sache der Engine**: vLLM bringt den OpenAI-kompatiblen Server, parallele Anfragen, strukturierte Ausgabe und Tool-Aufrufe selbst mit; das Produkt implementiert davon nichts.
- Was die Referenz über *Lade- und Serverparameter* sagt, wird nicht einzeln nachgebaut, sondern pauschal durch „jedes Flag der Engine ist einstellbar" (FLAG-001) abgedeckt.
- Aus der Referenz übernommen sind vor allem Ideen der Bedienung: Voreinstellungen je Modell, Speicherabschätzung vor dem Laden, Liste lokaler Modelle, Leistungswerte je Antwort, gestufte Anzeige für Einsteiger und Experten, Bezug und Aktualisierung der Engines aus der Anwendung heraus, Weiterlaufen des Servers nach dem Schließen des Fensters und das Laden eines Modells bei Bedarf mit Verdrängung des bisherigen.

## Zuordnungsklassen

| Klasse | Bedeutung |
|---|---|
| **Ersetzt** | Das Anliegen gilt; im Ziel erfüllt es die genannte Anforderung aus Datei 18. |
| **Engine** | Liefert die Engine selbst. Das Produkt implementiert nichts und macht höchstens die zugehörigen Flags zugänglich. |
| **Sinngemäß** | Gilt als Qualitätsmaßstab oder Gestaltungsvorlage, ohne eigene Ziel-Anforderung. |
| **Entfällt** | Nicht vorgesehen oder in der Spec ausdrücklich Nicht-Ziel. Bleibt als Referenz für eine spätere Ausbaustufe. |

## Zuordnung je Bereich

### 01 — Anwendung und Oberfläche

| Referenz | Klasse | Im Ziel |
|---|---|---|
| APP-001, APP-004, APP-005 (Navigation, Einstellungen, schmale Fenster) | Sinngemäß | Aufbau der Oberfläche, deutlich weniger Bereiche |
| APP-003 (Benutzer-/Entwicklermodus) | Ersetzt | FLAG-013 — gestufte Anzeige mit Experten-Umschalter statt zweier Modi |
| APP-010, APP-011, APP-012 (Sprachen, Themes, Kürzel) | Entfällt | optional später |
| APP-013 (Deeplinks) | Entfällt | |
| APP-020 (Ersteinrichtung) | Ersetzt | START-003 — geführte Schritte Engine, Modelle, erstes Preset; dazu ENG-006 |
| APP-021, APP-022 (Aktualisierung des Produkts, Kanäle) | Entfällt | durch DIST-005 ausgeschlossen (keine selbsttätige Prüfung auf Aktualisierungen des Produkts); aktualisiert wird über den Installationsweg (DIST-009, DIST-010, DIST-011) |
| APP-023 (Hintergrundbetrieb) | Ersetzt | PROC-011 bis PROC-013 — der Server läuft nach dem Schließen der Oberfläche unter einem Hintergrunddienst weiter; ohne Tray-Symbol |
| APP-024 (Datenablage als Dateien) | Ersetzt | CMD-005, TERM-005 |
| APP-025 (ohne Konto nutzbar) | Ersetzt | DIST-005 |

### 02 — Chat

| Referenz | Klasse | Im Ziel |
|---|---|---|
| CHAT-002, CHAT-060 (Antwort streamen, Leistungswerte) | Ersetzt | SMK-001 — nur ein einzelner Test-Prompt mit Rohausgabe |
| CHAT-001, CHAT-003 bis CHAT-053, CHAT-061 bis CHAT-073 | Entfällt | Chat ist ausdrückliches Nicht-Ziel (Spec §1.3); die API der Engine ist mit jedem OpenAI-kompatiblen Client nutzbar (PROC-009) |

### 03 — Modellsuche und Download

| Referenz | Klasse | Im Ziel |
|---|---|---|
| DISC-001 bis DISC-005, DISC-007 bis DISC-013 | Entfällt, seit 13.12.2026 mit einer Ausnahme | Das Produkt sucht keine Modelle. Es lädt nur Einträge einer gepflegten Empfehlungsliste auf ausdrückliche Aktion, mit Fortschritt und Abbruch (DL-001 bis DL-009); sinngemäß entspricht das dem Download-Manager der Referenz ohne dessen Suche |
| DISC-006 (Download) | Engine | Die Engine lädt ein per Bezeichner angegebenes Modell selbst; das Produkt zeigt nur den Fortschritt (PROC-010, TERM-002) |

### 04 — Modellverwaltung

| Referenz | Klasse | Im Ziel |
|---|---|---|
| MOD-001 (Liste lokaler Modelle) | Ersetzt | MDL-001, MDL-007, MDL-010 — Katalog mit Angaben aus den Dateien |
| MOD-004 (Kontextaktionen je Modell) | Ersetzt | MDL-010 AK6 |
| MOD-010, MOD-011 (Modellverzeichnis und dessen Struktur) | Ersetzt | MDL-003, MDL-004 — statt eines festen Modellverzeichnisses beliebig viele Orte und Quellen; der Katalog verweist nur und gibt keine Struktur vor |
| MOD-002, MOD-003, MOD-005 (Typen, Fähigkeitskennzeichen, Löschen) | Entfällt | Löschen von Modelldateien ist ausdrücklich ausgeschlossen (MDL-015) |
| MOD-020, MOD-021 (Voreinstellungen je Modell) | Ersetzt | CMD-001, CMD-002 |
| MOD-022 bis MOD-024 | Entfällt | |

### 05 — Modelle laden und Ressourcen

| Referenz | Klasse | Im Ziel |
|---|---|---|
| LOAD-001, LOAD-004 (Laden, Entladen) | Ersetzt | PROC-001, PROC-002 — „laden" heißt im Ziel „Server starten" |
| LOAD-002 (Ladeparameter festlegen) | Ersetzt | FLAG-001 bis FLAG-005, FLAG-012, FLAG-013 |
| LOAD-003 (mehrere Modelle) | Entfällt | vorerst höchstens ein Server (PROC-003); PROC-004 ist zurückgestellt |
| LOAD-005 (Parameter ändern, neu laden) | Ersetzt | PROC-006 |
| LOAD-006 bis LOAD-008, LOAD-010 bis LOAD-019, LOAD-023 bis LOAD-025, LOAD-030 bis LOAD-034, LOAD-040 bis LOAD-042 (einzelne Parameter) | Engine | Soweit die Engine ein entsprechendes Flag hat, ist es über FLAG-001 einstellbar; llama.cpp-spezifische Konzepte werden nicht nachgebildet |
| LOAD-020 (Speicherabschätzung) | Ersetzt | RES-004 |
| LOAD-021, LOAD-022 (Speicherschutz, Übersteuern) | Sinngemäß | RES-004 warnt nur und verhindert den Start nicht; ein Übersteuern ist daher unnötig |

### 06 — Inferenzparameter und Presets

| Referenz | Klasse | Im Ziel |
|---|---|---|
| INF-001 bis INF-007, INF-010, INF-020, INF-021, INF-030, INF-031 | Engine | Parameter je Anfrage an die API der Engine; das Produkt sendet außer dem Smoke-Test keine Anfragen |
| INF-040, INF-041 (Prompt-Template) | Engine | als Flag der Engine über FLAG-001 |
| INF-050 | Entfällt | |
| PRE-001, PRE-002, PRE-004 | Ersetzt | CMD-001 bis CMD-005, mit anderem Inhalt: Startparameter statt Inferenzparameter |
| PRE-003, PRE-005 | Entfällt | |

### 07 — Dokumente (RAG) und 08 — Tools, MCP, Plugins

| Referenz | Klasse | Im Ziel |
|---|---|---|
| RAG-001 bis RAG-011 | Entfällt | ausdrückliches Nicht-Ziel |
| MCP-001 bis MCP-012, PLG-001 bis PLG-007 | Entfällt | ausdrückliches Nicht-Ziel; Tool-Aufrufe über die API sind Sache der Engine |

### 09 — Server und Betrieb

| Referenz | Klasse | Im Ziel |
|---|---|---|
| SRV-001 (Server starten/stoppen) | Ersetzt | PROC-001, PROC-002 — der Server *ist* der Engine-Prozess; eine feste Adresse davor bietet der Modell-Endpunkt (GW-001) |
| SRV-002 bis SRV-004, SRV-010 (Port, Bindung, CORS, Authentifizierung) | Engine | Flags der Engine über FLAG-001; Schlüssel werden gemäß FLAG-011 maskiert |
| SRV-005 | Engine | |
| SRV-006 (Serverübersicht) | Ersetzt | PROC-003, PROC-009 |
| SRV-011, SRV-012 | Entfällt | |
| SRV-020 bis SRV-022 (TTL, Laden bei Bedarf, Verdrängung) | Ersetzt | GW-004, GW-009 — der Modell-Endpunkt startet das angefragte Modell und beendet das laufende; es ist immer höchstens ein Modell geladen. Bei Radiance übernimmt das die Engine (GW-013) |
| SRV-030 (parallele Anfragen) | Engine | |
| SRV-040 (Headless-Daemon) | Sinngemäß | PROC-012 — ein Hintergrunddienst hält den Server, ist aber kein eigenständig installierbares Produkt |
| SRV-041 (Start bei Anmeldung) | Sinngemäß | GW-010 AK3 — nur für den Hintergrunddienst und nur bei eingeschaltetem Modell-Endpunkt |
| SRV-042 (Betrieb als Systemdienst) | Ersetzt | CMD-006 — Export als Benutzerdienst |
| SRV-050 bis SRV-052 (Logs) | Ersetzt | TERM-001 bis TERM-005 |
| SRV-060 (Fehlerformat der API) | Engine | Für eigene Fehler des Produkts gilt RES-005, für Fehler des Modell-Endpunkts GW-008 |

### 10 bis 12 — APIs

| Referenz | Klasse | Im Ziel |
|---|---|---|
| OAI-001 bis OAI-044 | Engine | vLLM und Radiance stellen die OpenAI-kompatible API selbst bereit; das Produkt nutzt davon nur `/v1/chat/completions` im Smoke-Test. Der Modell-Endpunkt leitet Anfragen unverändert durch (GW-007) und beantwortet selbst nur die Modellliste (GW-002) |
| API-001 bis API-040 | Entfällt | LM-Studio-eigene API |
| ANT-001 bis ANT-006, DEC-001, DEC-002 | Engine | nur soweit die Engine solche Endpunkte anbietet |

### 13 — CLI und 14 — SDK

| Referenz | Klasse | Im Ziel |
|---|---|---|
| CLI-001 bis CLI-045 | Entfällt | Die Kommandozeile ist die der Engine; FLAG-006, FLAG-010 und CMD-006 liefern und verarbeiten den fertigen Befehl |
| SDK-001 bis SDK-059 | Entfällt | |

### 15 — Runtimes und Hardware

| Referenz | Klasse | Im Ziel |
|---|---|---|
| RT-001, RT-015 (Engine getrennt versioniert, eigener Prozess) | Ersetzt | ENG-001, ENG-002, ENG-014 — die Engine wird nicht mitgeliefert, aber wie in der Referenz zum Bezug angeboten |
| RT-002 | Engine | |
| RT-003 (Standard-Engine) | Ersetzt | ENG-004 |
| RT-004 (Backend-Varianten) | Ersetzt | ENG-005 |
| RT-010 (Übersicht der Engine-Pakete) | Ersetzt | ENG-006, ENG-014, ENG-020 bis ENG-023 — installierte und verfügbare Version, Vorversion, Wahl der Version, Radiance |
| RT-013 (Kompatibilitätsprüfung) | Ersetzt | ENG-015 — Prüfung der Voraussetzungen mit Installationshinweisen |
| RT-011 (Aktualisierung der Engine) | Ersetzt | ENG-007, ENG-008, ENG-018, ENG-019 — gesucht wird auf Knopfdruck oder nach Zustimmung selbsttätig, installiert nur auf ausdrückliche Aktion |
| RT-012, RT-014 | Entfällt | |
| HW-001, HW-002 | Ersetzt | RES-003 |
| HW-003 (Umgebungsvariablen) | Ersetzt | ENG-009 |

### 16 — Hub, virtuelle Modelle, Geräteverbund

| Referenz | Klasse | Im Ziel |
|---|---|---|
| HUB-001 bis HUB-010, VMOD-001 bis VMOD-004, LINK-001 bis LINK-006 | Entfällt | widerspricht „local first" bzw. geht über das Zielbild hinaus |

### 17 — Nichtfunktionale Anforderungen

| Referenz | Klasse | Im Ziel |
|---|---|---|
| NFR-001 bis NFR-003 (offline, Netz, Datenschutz) | Ersetzt | DIST-005 — strenger als die Referenz: Netz nur für einen vom Benutzer ausgelösten Engine-Bezug |
| NFR-010 (sichere Voreinstellungen) | Engine | Voreinstellungen der Engine gelten, da nur gesetzte Flags übergeben werden (FLAG-005) |
| NFR-011 (Geheimnisse) | Ersetzt | FLAG-011, MDL-002, CMD-006 |
| NFR-020 (Plattformen) | Ersetzt | DIST-001, DIST-002, DIST-007 |
| NFR-021, NFR-022, NFR-040 | Entfällt | |
| NFR-030 (Reaktionsfähigkeit) | Ersetzt | RES-002, DIST-006 |
| NFR-031 (Leistungskennzahlen) | Ersetzt | SMK-001 |
| NFR-032 | Entfällt | setzt mehrere Zugänge voraus |
| NFR-033 (Abwärtskompatibilität der Daten) | Ersetzt | FLAG-009 für Presets |

## Wo vLLM die Konzepte der Referenz bedient

Die Tabelle zeigt, über welche Flags vLLM die wichtigsten Lade- und Serverkonzepte der Referenz abbildet. Sie dient nur der Orientierung: **Die Flag-Namen stammen aus Vorwissen und der Spec und sind nicht gegen die aktuelle Version geprüft.** Das Produkt darf keine davon als vorhanden voraussetzen (ENG-004 AK4); maßgeblich ist das aus der installierten Engine ermittelte Schema.

| Konzept der Referenz | Referenz-ID | Flag bei vLLM (zu prüfen) |
|---|---|---|
| Kontextlänge | LOAD-007 | `--max-model-len` |
| GPU-Speichernutzung begrenzen | LOAD-010, LOAD-013 | `--gpu-memory-utilization` |
| Parallele Vorhersagen | LOAD-040, SRV-030 | `--max-num-seqs` |
| Verteilung auf mehrere GPUs | LOAD-012, LOAD-014 | `--tensor-parallel-size` |
| KV-Cache in reduzierter Genauigkeit | LOAD-018 | `--kv-cache-dtype` |
| Wiederverwendung verarbeiteter Prompts | LOAD-042 | `--enable-prefix-caching` |
| Seed | LOAD-023 | `--seed` |
| API-Bezeichner des Modells | LOAD-006 | `--served-model-name` |
| Port und Bindung | SRV-002, SRV-003 | `--port`, `--host` |
| CORS | SRV-004 | `--allowed-origins` |
| API-Schlüssel | SRV-010 | `--api-key` |
| Prompt-Template | INF-041 | `--chat-template` |
| Reasoning-Erkennung | INF-030 | `--reasoning-parser` |
| Tool-Aufrufe | OAI-020, OAI-021 | `--enable-auto-tool-choice`, `--tool-call-parser` |

Radiance verwendet teils dieselben Namen (`max-model-len`, `max-num-seqs`, `kv-cache-dtype`, `api-key`), teils eigene (`tp` statt `tensor-parallel-size`, `gpu-headroom-mib`, `placement`). Seit Version 2.0 sind das laut Anleitung Schlüssel einer YAML-Konfigurationsdatei und keine Kommandozeilen-Flags mehr (ENG-012). Eine vollständige Liste wurde nicht erhoben.

## Naheliegende Ausbaustufen nach dem MVP

Referenzbereiche mit dem engsten Bezug zum Zielbild, die weder in Datei 18 enthalten noch ausdrückliches Nicht-Ziel sind:

1. **Modelle im Arbeitsspeicher parken** statt sie vollständig zu entladen, damit der Wechsel schneller geht (vLLM-Schlafmodus, Radiance `park: ram`). Start bei Bedarf und Beenden nach Leerlauf selbst sind seit dem 09.12.2026 Teil von Datei 18 (GW-004, GW-009).
2. **Modelldateien löschen** (MOD-005) als Ergänzung zum Modellkatalog; derzeit durch MDL-015 ausgeschlossen.
3. **Sprache und Farbschema** (APP-010, APP-011).

Die Modellsuche (DISC) und ein vollwertiger Chat (CHAT) bleiben nach Spec §1.3 und DIST-005 ausgeschlossen. Der Download ist seit dem 13.12.2026 auf die Einträge der Empfehlungsliste beschränkt zugelassen (DL-003, Entscheidung E-010).
