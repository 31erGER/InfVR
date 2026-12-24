# Index aller Requirements

Erzeugt von `_tools/build-index.sh` — nicht von Hand bearbeiten.

## Übersicht

| Datei | Präfixe | MUSS | SOLL | KANN | Summe |
|---|---|---:|---:|---:|---:|
| [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) | APP | 4 | 7 | 4 | 15 |
| [02-chat.md](02-chat.md) | CHAT | 12 | 15 | 8 | 35 |
| [03-modellsuche-und-download.md](03-modellsuche-und-download.md) | DISC | 5 | 4 | 4 | 13 |
| [04-modellverwaltung.md](04-modellverwaltung.md) | MOD | 6 | 4 | 2 | 12 |
| [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) | LOAD | 10 | 8 | 14 | 32 |
| [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) | INF, PRE | 12 | 4 | 4 | 20 |
| [07-dokumente-und-rag.md](07-dokumente-und-rag.md) | RAG | 7 | 1 | 3 | 11 |
| [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) | MCP, PLG | 2 | 5 | 9 | 16 |
| [09-server-und-betrieb.md](09-server-und-betrieb.md) | SRV | 13 | 6 | 1 | 20 |
| [10-openai-kompatible-api.md](10-openai-kompatible-api.md) | OAI | 8 | 10 | 2 | 20 |
| [11-native-rest-api.md](11-native-rest-api.md) | API | 7 | 7 | 1 | 15 |
| [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) | ANT, DEC | 0 | 5 | 3 | 8 |
| [13-cli.md](13-cli.md) | CLI | 18 | 9 | 13 | 40 |
| [14-sdk.md](14-sdk.md) | SDK | 11 | 14 | 9 | 34 |
| [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) | RT, HW | 6 | 4 | 3 | 13 |
| [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) | HUB, VMOD, LINK | 0 | 0 | 17 | 17 |
| [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) | NFR | 8 | 3 | 2 | 13 |
| [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) | ENG, PROC, FLAG, CMD, TERM, RES, MDL, SMK, GW, START, UI, DEV, DIST, DL, CTL, STAT | 152 | 38 | 4 | 194 |
| **Gesamt** | | **281** | **144** | **103** | **528** |

Engine-gebunden (Engine-Bezug ungleich `neutral`): **38** von 528.

## Zielprodukt nach Phase

Nur Requirements mit Phase (Datei 18), ohne verworfene und zurückgestellte.

| Phase | MUSS | SOLL | KANN | Summe | IDs |
|---|---:|---:|---:|---:|---|
| 1 | 13 | 0 | 0 | 13 | PROC-001, PROC-002, PROC-003, PROC-005, PROC-008, PROC-012, FLAG-005, FLAG-008, FLAG-012, RES-005, DEV-003, DEV-005, DIST-004 |
| 10 | 15 | 2 | 0 | 17 | ENG-025, ENG-026, ENG-027, ENG-028, ENG-029, ENG-030, CMD-009, START-007, DL-001, DL-002, DL-003, DL-004, DL-005, DL-006, DL-007, DL-008, DL-009 |
| 11 | 3 | 3 | 0 | 6 | UI-006, UI-007, UI-008, CTL-001, CTL-002, CTL-003 |
| 12 | 2 | 1 | 0 | 3 | START-008, DIST-020, DIST-021 |
| 13 | 10 | 9 | 0 | 19 | ENG-031, ENG-032, ENG-033, PROC-015, CMD-010, CMD-011, MDL-018, UI-009, UI-010, UI-011, UI-012, UI-013, DIST-022, DL-011, DL-012, STAT-001, STAT-002, STAT-003, STAT-004 |
| 2 | 35 | 6 | 0 | 41 | ENG-001, ENG-002, ENG-003, ENG-004, ENG-005, ENG-006, ENG-007, ENG-009, ENG-011, ENG-012, ENG-013, ENG-015, PROC-006, PROC-007, PROC-009, PROC-010, PROC-011, PROC-013, FLAG-001, FLAG-002, FLAG-003, FLAG-004, FLAG-006, FLAG-007, FLAG-009, FLAG-010, FLAG-013, CMD-001, CMD-002, CMD-003, CMD-004, CMD-005, TERM-001, TERM-002, TERM-003, TERM-005, RES-001, RES-002, RES-006, DEV-001, DEV-002 |
| 3 | 15 | 2 | 1 | 18 | ENG-008, ENG-014, ENG-016, ENG-017, FLAG-011, CMD-006, CMD-007, RES-003, RES-004, MDL-001, MDL-002, SMK-001, DEV-004, DIST-001, DIST-002, DIST-003, DIST-005, DIST-006 |
| 4 | 13 | 2 | 0 | 15 | MDL-003, MDL-004, MDL-005, MDL-006, MDL-007, MDL-008, MDL-009, MDL-010, MDL-011, MDL-012, MDL-013, MDL-014, MDL-015, MDL-016, MDL-017 |
| 5 | 13 | 3 | 0 | 16 | START-001, START-002, START-003, START-004, START-005, START-006, DIST-008, DIST-009, DIST-010, DIST-011, DIST-012, DIST-013, DIST-014, DIST-015, DIST-016, DIST-017 |
| 6 | 5 | 2 | 0 | 7 | ENG-018, ENG-019, ENG-020, ENG-021, ENG-022, ENG-023, ENG-024 |
| 7 | 13 | 3 | 0 | 16 | CMD-008, GW-001, GW-002, GW-003, GW-004, GW-005, GW-006, GW-007, GW-008, GW-009, GW-010, GW-011, GW-012, GW-013, GW-014, GW-015 |
| 8 | 5 | 0 | 0 | 5 | UI-001, UI-002, UI-003, UI-004, UI-005 |
| 9 | 10 | 3 | 0 | 13 | PROC-014, GW-016, GW-017, GW-018, GW-019, GW-020, GW-021, GW-022, DEV-006, DEV-007, DEV-008, DIST-018, DIST-019 |

## Alle Requirements

| ID | Titel | Priorität | Phase | Engine-Bezug | Status | AKs | Datei |
|---|---|---|:-:|---|---|---:|---|
| APP-001 | Hauptbereiche | MUSS | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-002 | Position der Navigationsleiste | KANN | – | neutral | Entwurf | 1 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-003 | Benutzer- und Entwicklermodus | MUSS | – | neutral | Entwurf | 3 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-004 | Einstellungen | MUSS | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-005 | Anpassung an schmale Fenster | SOLL | – | neutral | Entwurf | 1 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-010 | Oberflächensprachen | SOLL | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-011 | Farbschemata | SOLL | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-012 | Tastaturkürzel | SOLL | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-013 | Deeplinks | KANN | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-020 | Ersteinrichtung | SOLL | – | neutral | Entwurf | 3 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-021 | Anwendungsaktualisierung | SOLL | – | neutral | Entwurf | 3 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-022 | Release-Kanäle | KANN | – | neutral | Entwurf | 1 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-023 | Hintergrundbetrieb über das System-Tray | SOLL | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-024 | Datenablage im Benutzerverzeichnis | MUSS | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| APP-025 | Optionales Benutzerkonto | KANN | – | neutral | Entwurf | 2 | [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) |
| CHAT-001 | Neuen Chat anlegen | MUSS | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-002 | Nachricht senden und Antwort streamen | MUSS | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-003 | Generierung abbrechen | MUSS | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-004 | Ordner | SOLL | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-005 | Umbenennen und automatische Titel | SOLL | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-006 | Chat duplizieren | SOLL | – | neutral | Entwurf | 1 | [02-chat.md](02-chat.md) |
| CHAT-007 | Mehrfachauswahl und Sammelaktionen | KANN | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-008 | Chat löschen | MUSS | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-009 | Sortierung der Chatliste | KANN | – | neutral | Entwurf | 1 | [02-chat.md](02-chat.md) |
| CHAT-010 | Dateibasierte Persistenz | MUSS | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-011 | Geteilte Ansicht | SOLL | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-012 | Modell je Chat merken | SOLL | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-020 | Nachricht kopieren, bearbeiten, löschen | MUSS | – | neutral | Entwurf | 4 | [02-chat.md](02-chat.md) |
| CHAT-021 | Antwort neu erzeugen | MUSS | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-022 | Unterhaltung verzweigen | SOLL | – | neutral | Entwurf | 1 | [02-chat.md](02-chat.md) |
| CHAT-023 | Antwort fortsetzen | SOLL | – | neutral | Entwurf | 1 | [02-chat.md](02-chat.md) |
| CHAT-024 | Nachrichten ohne Generierung einfügen | KANN | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-025 | Chat leeren | KANN | – | neutral | Entwurf | 1 | [02-chat.md](02-chat.md) |
| CHAT-026 | Systemprompt je Chat | MUSS | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-030 | Bilder anhängen | SOLL | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-031 | Begrenzung der Bildgröße | SOLL | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-032 | Von Tools erzeugte Bilder | KANN | – | neutral | Entwurf | 1 | [02-chat.md](02-chat.md) |
| CHAT-040 | Darstellung von Reasoning-Abschnitten | MUSS | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-041 | Reasoning ein- und ausschalten | SOLL | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-050 | Markdown-Darstellung | MUSS | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-051 | Mathematische Formeln | SOLL | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-052 | Diagramme | KANN | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-053 | Schrift und Breite | KANN | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-060 | Generierungsstatistik | MUSS | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-061 | Tokenzähler und Kontextfüllstand | MUSS | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| CHAT-062 | Hinweis bei Kontextüberlauf | SOLL | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-070 | Suche im Chat | SOLL | – | neutral | Entwurf | 1 | [02-chat.md](02-chat.md) |
| CHAT-071 | Suche über alle Chats | SOLL | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-072 | Notizen zum Chat | KANN | – | neutral | Entwurf | 2 | [02-chat.md](02-chat.md) |
| CHAT-073 | Chat exportieren | SOLL | – | neutral | Entwurf | 3 | [02-chat.md](02-chat.md) |
| DISC-001 | Modellsuche | MUSS | – | neutral | Entwurf | 3 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-002 | Filtern und Sortieren der Treffer | SOLL | – | neutral | Entwurf | 3 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-003 | Kuratierte Empfehlungen | SOLL | – | neutral | Entwurf | 3 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-004 | Modelldetails | SOLL | – | neutral | Entwurf | 2 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-005 | Variantenwahl mit Hardware-Einschätzung | MUSS | – | neutral | Entwurf | 3 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-006 | Download in das Modellverzeichnis | MUSS | – | neutral | Entwurf | 3 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-007 | Download-Übersicht | MUSS | – | neutral | Entwurf | 3 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-008 | Download abbrechen | MUSS | – | neutral | Entwurf | 1 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-009 | Automatische Wiederholung | SOLL | – | neutral | Entwurf | 2 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-010 | Download per Deeplink | KANN | – | neutral | Entwurf | 2 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-011 | Proxy für die Modellquelle | KANN | – | neutral | Entwurf | 1 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-012 | Katalog ohne Netz | KANN | – | neutral | Entwurf | 1 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| DISC-013 | Download pausieren und fortsetzen | KANN | – | neutral | Entwurf | 1 | [03-modellsuche-und-download.md](03-modellsuche-und-download.md) |
| MOD-001 | Liste lokaler Modelle | MUSS | – | neutral | Entwurf | 4 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-002 | Trennung nach Modelltyp | MUSS | – | neutral | Entwurf | 1 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-003 | Fähigkeitskennzeichen | MUSS | – | neutral | Entwurf | 2 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-004 | Kontextaktionen je Modell | SOLL | – | neutral | Entwurf | 3 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-005 | Modell löschen | MUSS | – | neutral | Entwurf | 3 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-010 | Struktur des Modellverzeichnisses | MUSS | – | neutral | Entwurf | 3 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-011 | Modellverzeichnis ändern | SOLL | – | neutral | Entwurf | 2 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-020 | Standard-Ladeeinstellungen je Modell | MUSS | – | neutral | Entwurf | 3 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-021 | Standard-Inferenzeinstellungen je Modell | SOLL | – | neutral | Entwurf | 2 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-022 | Modelltyp überschreiben | KANN | – | neutral | Entwurf | 1 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-023 | Standardvariante | SOLL | – | neutral | Entwurf | 2 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| MOD-024 | Virtuelles Modell aus Einstellungen anlegen | KANN | – | neutral | Entwurf | 3 | [04-modellverwaltung.md](04-modellverwaltung.md) |
| LOAD-001 | Modell über den Modelllader laden | MUSS | – | neutral | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-002 | Ladeparameter beim Laden festlegen | MUSS | – | neutral | Entwurf | 4 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-003 | Mehrere Modelle gleichzeitig | MUSS | – | neutral | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-004 | Modell entladen | MUSS | – | neutral | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-005 | Parameter eines geladenen Modells ändern | SOLL | – | neutral | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-006 | Bezeichner und Verweildauer beim Laden | SOLL | – | neutral | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-007 | Kontextlänge | MUSS | – | neutral | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-008 | Automatische Anpassung an die Hardware | SOLL | – | neutral | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-010 | GPU-Auslagerung | MUSS | – | llama.cpp | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-011 | GPUs einzeln aktivieren und deaktivieren | SOLL | – | neutral | Entwurf | 4 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-012 | Verteilungsstrategie über mehrere GPUs | SOLL | – | llama.cpp | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-013 | Auslagerung auf dedizierten GPU-Speicher begrenzen | SOLL | – | llama.cpp | Entwurf | 1 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-014 | Tensor-Parallelität über mehrere GPUs | KANN | – | llama.cpp | Entwurf | 1 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-015 | Speicherverhalten beim Laden | KANN | – | llama.cpp | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-016 | Rechen- und Batch-Parameter | KANN | – | llama.cpp | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-017 | Flash Attention | KANN | – | llama.cpp | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-018 | Quantisierung des KV-Cache | KANN | – | llama.cpp, MLX | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-019 | Optionen für Mixture-of-Experts-Modelle | KANN | – | llama.cpp | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-020 | Speicherabschätzung vor dem Laden | MUSS | – | neutral | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-021 | Speicherschutz beim Laden | MUSS | – | neutral | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-022 | Speicherschutz übergehen | SOLL | – | neutral | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-023 | Reproduzierbarkeit über Seed | SOLL | – | neutral | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-024 | Rohargumente der Engine | KANN | – | llama.cpp | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-025 | Engine und Engine-Version je Modell | KANN | – | neutral | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-030 | Draft-Modell zuordnen | KANN | – | llama.cpp, MLX | Entwurf | 3 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-031 | Kompatibilitätsprüfung für Draft-Modelle | KANN | – | llama.cpp, MLX | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-032 | Stellgrößen des spekulativen Dekodierens | KANN | – | llama.cpp, MLX | Entwurf | 1 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-033 | Visualisierung akzeptierter Draft-Tokens | KANN | – | llama.cpp, MLX | Entwurf | 1 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-034 | Eingebaute Drafter | KANN | – | llama.cpp | Entwurf | 1 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-040 | Maximale gleichzeitige Vorhersagen je Instanz | MUSS | – | neutral | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-041 | Gemeinsamer KV-Cache für parallele Vorhersagen | KANN | – | llama.cpp | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| LOAD-042 | Wiederverwendung verarbeiteter Prompts | MUSS | – | neutral | Entwurf | 2 | [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) |
| INF-001 | Parameter-Seitenleiste | MUSS | – | neutral | Entwurf | 4 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-002 | Temperatur | MUSS | – | neutral | Entwurf | 2 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-003 | Begrenzung der Antwortlänge | MUSS | – | neutral | Entwurf | 2 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-004 | Sampling-Filter | MUSS | – | neutral | Entwurf | 3 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-005 | Wiederholungsstrafen | SOLL | – | neutral | Entwurf | 2 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-006 | Stopp-Strings | MUSS | – | neutral | Entwurf | 2 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-007 | Weitere Sampler | KANN | – | llama.cpp | Entwurf | 1 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-010 | Strategie bei Kontextüberlauf | MUSS | – | neutral | Entwurf | 3 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-020 | Ausgabe nach JSON-Schema | MUSS | – | neutral | Entwurf | 3 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-021 | Ausgabe nach Grammatik | KANN | – | llama.cpp | Entwurf | 1 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-030 | Erkennung von Reasoning-Abschnitten | MUSS | – | neutral | Entwurf | 3 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-031 | Reasoning schalten und begrenzen | SOLL | – | neutral | Entwurf | 3 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-040 | Prompt-Template aus Modellmetadaten | MUSS | – | neutral | Entwurf | 3 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-041 | Prompt-Template überschreiben | SOLL | – | neutral | Entwurf | 4 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| INF-050 | Modellspezifische Zusatzfelder | KANN | – | neutral | Entwurf | 1 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| PRE-001 | Preset speichern | MUSS | – | neutral | Entwurf | 3 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| PRE-002 | Preset anwenden | MUSS | – | neutral | Entwurf | 3 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| PRE-003 | Umfang eines Presets | MUSS | – | neutral | Entwurf | 2 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| PRE-004 | Presets als Dateien | SOLL | – | neutral | Entwurf | 2 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| PRE-005 | Preset in API-Anfragen | KANN | – | neutral | Entwurf | 1 | [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) |
| RAG-001 | Dokumente anhängen | MUSS | – | neutral | Entwurf | 3 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-002 | Grenzen für Anhänge | MUSS | – | neutral | Entwurf | 2 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-003 | Wahl zwischen Volltext und Abruf | MUSS | – | neutral | Entwurf | 4 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-004 | Einfügen des Volltexts | MUSS | – | neutral | Entwurf | 1 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-005 | Abruf relevanter Abschnitte | MUSS | – | neutral | Entwurf | 4 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-006 | Mitgeliefertes Embedding-Modell | MUSS | – | neutral | Entwurf | 1 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-007 | Quellenangaben | SOLL | – | neutral | Entwurf | 1 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-008 | Einsicht in den aufbereiteten Prompt | KANN | – | neutral | Entwurf | 2 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-009 | Lokale Verarbeitung | MUSS | – | neutral | Entwurf | 2 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-010 | Austauschbarer Dokumentparser | KANN | – | neutral | Entwurf | 1 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| RAG-011 | RAG als austauschbarer Verarbeitungsschritt | KANN | – | neutral | Entwurf | 2 | [07-dokumente-und-rag.md](07-dokumente-und-rag.md) |
| MCP-001 | MCP-Server einbinden | SOLL | – | neutral | Entwurf | 3 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| MCP-002 | Konfigurationsdatei | SOLL | – | neutral | Entwurf | 3 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| MCP-003 | Start bei Bedarf | SOLL | – | neutral | Entwurf | 2 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| MCP-004 | Installation per Deeplink | KANN | – | neutral | Entwurf | 2 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| MCP-005 | OAuth für entfernte Server | KANN | – | neutral | Entwurf | 3 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| MCP-006 | Server verwalten | SOLL | – | neutral | Entwurf | 3 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| MCP-010 | Darstellung von Tool-Aufrufen | SOLL | – | neutral | Entwurf | 4 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| MCP-011 | Bestätigung vor der Ausführung | MUSS | – | neutral | Entwurf | 4 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| MCP-012 | Verwaltung der Freigaben | MUSS | – | neutral | Entwurf | 2 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| PLG-001 | Plugins als Erweiterungspunkt | KANN | – | neutral | Entwurf | 3 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| PLG-002 | Plugin-Typ: Tool-Anbieter | KANN | – | neutral | Entwurf | 4 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| PLG-003 | Plugin-Typ: Prompt-Vorverarbeiter | KANN | – | neutral | Entwurf | 4 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| PLG-004 | Plugin-Typ: Generator | KANN | – | neutral | Entwurf | 3 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| PLG-005 | Plugin-Konfiguration | KANN | – | neutral | Entwurf | 3 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| PLG-006 | Abschottung von Plugins | KANN | – | neutral | Entwurf | 1 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| PLG-007 | Mitgelieferte Plugins | KANN | – | neutral | Entwurf | 1 | [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) |
| SRV-001 | Server starten und stoppen | MUSS | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-002 | Port | MUSS | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-003 | Bindung an Netzwerkschnittstellen | MUSS | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-004 | CORS | SOLL | – | neutral | Entwurf | 2 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-005 | API-Familien auf einem Port | MUSS | – | neutral | Entwurf | 1 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-006 | Serverübersicht in der GUI | SOLL | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-010 | Authentifizierung per API-Token | MUSS | – | neutral | Entwurf | 4 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-011 | Tokenverwaltung | MUSS | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-012 | Absicherung serverseitiger Tools | MUSS | – | neutral | Entwurf | 4 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-020 | Automatisches Entladen nach Leerlauf (TTL) | MUSS | – | neutral | Entwurf | 5 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-021 | Laden bei Bedarf (JIT) | MUSS | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-022 | Verdrängung des vorherigen JIT-Modells | SOLL | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-030 | Parallele Verarbeitung von Anfragen | MUSS | – | neutral | Entwurf | 4 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-040 | Headless-Daemon | MUSS | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-041 | Start bei Anmeldung | SOLL | – | neutral | Entwurf | 1 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-042 | Betrieb als Systemdienst | SOLL | – | neutral | Entwurf | 2 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-050 | Entwicklerlogs | MUSS | – | neutral | Entwurf | 4 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-051 | Umfang der Protokollierung | SOLL | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-052 | Engine-Logs | KANN | – | neutral | Entwurf | 1 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| SRV-060 | Einheitliches Fehlerformat | MUSS | – | neutral | Entwurf | 3 | [09-server-und-betrieb.md](09-server-und-betrieb.md) |
| OAI-001 | Kompatibilität mit OpenAI-Clients | MUSS | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-002 | Modellliste | MUSS | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-010 | Chat-Vervollständigung | MUSS | – | neutral | Entwurf | 4 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-011 | Streaming | MUSS | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-012 | Erweiterungen gegenüber OpenAI | SOLL | – | neutral | Entwurf | 4 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-013 | Reasoning in der Antwort | MUSS | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-014 | Bildeingabe | SOLL | – | neutral | Entwurf | 2 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-015 | Strukturierte Ausgabe | MUSS | – | neutral | Entwurf | 2 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-020 | Tool-Definitionen und Tool-Aufrufe | MUSS | – | neutral | Entwurf | 5 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-021 | Tool-Unterstützung für alle Modelle | SOLL | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-022 | Streaming von Tool-Aufrufen | SOLL | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-023 | Steuerung der Tool-Wahl | SOLL | – | neutral | Entwurf | 2 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-024 | Bilder in Tool-Ergebnissen | KANN | – | neutral | Entwurf | 1 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-030 | Textvervollständigung | SOLL | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-031 | Embeddings | MUSS | – | neutral | Entwurf | 4 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-040 | Responses-Endpunkt | SOLL | – | neutral | Entwurf | 4 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-041 | Zustandsbehaftete Fortsetzung | SOLL | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-042 | Streaming der Responses API | SOLL | – | neutral | Entwurf | 1 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-043 | Tools in der Responses API | SOLL | – | neutral | Entwurf | 3 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| OAI-044 | Bildeingabe und Log-Wahrscheinlichkeiten | KANN | – | neutral | Entwurf | 2 | [10-openai-kompatible-api.md](10-openai-kompatible-api.md) |
| API-001 | Chat-Endpunkt | MUSS | – | neutral | Entwurf | 5 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-002 | Parameter der Chat-Anfrage | MUSS | – | neutral | Entwurf | 4 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-003 | Bildeingabe | SOLL | – | neutral | Entwurf | 2 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-004 | Zustandsbehaftete Chats | MUSS | – | neutral | Entwurf | 5 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-005 | Reasoning-Steuerung | SOLL | – | neutral | Entwurf | 4 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-006 | Streaming-Ereignisse | MUSS | – | neutral | Entwurf | 7 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-010 | Ausführung von Tools durch den Server | SOLL | – | neutral | Entwurf | 3 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-011 | Konfigurierte MCP-Server per Anfrage nutzen | SOLL | – | neutral | Entwurf | 3 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-012 | Entfernte MCP-Server je Anfrage | SOLL | – | neutral | Entwurf | 3 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-020 | Modelle auflisten | MUSS | – | neutral | Entwurf | 4 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-021 | Modell laden | MUSS | – | neutral | Entwurf | 4 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-022 | Modell entladen | MUSS | – | neutral | Entwurf | 2 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-030 | Modell herunterladen | SOLL | – | neutral | Entwurf | 3 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-031 | Downloadstatus | SOLL | – | neutral | Entwurf | 4 | [11-native-rest-api.md](11-native-rest-api.md) |
| API-040 | Vorgänger-API v0 | KANN | – | neutral | Entwurf | 3 | [11-native-rest-api.md](11-native-rest-api.md) |
| ANT-001 | Messages-Endpunkt | SOLL | – | neutral | Entwurf | 3 | [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) |
| ANT-002 | Streaming | SOLL | – | neutral | Entwurf | 1 | [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) |
| ANT-003 | Tool-Nutzung | SOLL | – | neutral | Entwurf | 4 | [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) |
| ANT-004 | Authentifizierungsheader | SOLL | – | neutral | Entwurf | 2 | [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) |
| ANT-005 | Reasoning-Steuerung | KANN | – | neutral | Entwurf | 2 | [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) |
| ANT-006 | Eignung für Coding-Agenten | SOLL | – | neutral | Entwurf | 2 | [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) |
| DEC-001 | Entscheidungs-Endpunkt | KANN | – | neutral | Entwurf | 3 | [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) |
| DEC-002 | System-One-Endpunkt | KANN | – | llama.cpp | Entwurf | 2 | [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) |
| CLI-001 | Auslieferung der CLI | MUSS | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-002 | Hilfeausgabe | MUSS | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-003 | Automatischer Start des Backends | MUSS | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-004 | Zugriff auf entfernte Instanzen | SOLL | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-005 | Maschinenlesbare Ausgabe | MUSS | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-006 | Steuerung der Protokollausgabe | KANN | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-007 | Exit-Codes und Fehlermeldungen | MUSS | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-008 | Nicht-interaktiver Betrieb | MUSS | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-010 | Interaktiver Chat | SOLL | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-011 | Einmal-Prompt und Pipe-Eingabe | SOLL | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-012 | Befehle innerhalb der Chat-Sitzung | KANN | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-014 | Modellsuche und Download | MUSS | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-015 | Auswahl der Modellvariante | MUSS | – | llama.cpp | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-016 | Filter nach Modellformat | SOLL | – | llama.cpp, MLX | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-017 | Download per Repository-URL | KANN | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-018 | Bezug von Hub-Artefakten | KANN | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-019 | Modell laden | MUSS | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-020 | Ladeparameter per Option | MUSS | – | neutral | Entwurf | 4 | [13-cli.md](13-cli.md) |
| CLI-021 | Speicherabschätzung ohne Laden | SOLL | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-022 | Parallelität und Auto-Fit beim Laden | KANN | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-023 | Modell entladen | MUSS | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-025 | Heruntergeladene Modelle auflisten | MUSS | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-026 | Geladene Modelle auflisten | MUSS | – | neutral | Entwurf | 2 | [13-cli.md](13-cli.md) |
| CLI-027 | Modelldatei importieren | SOLL | – | neutral | Entwurf | 4 | [13-cli.md](13-cli.md) |
| CLI-028 | API-Server starten | MUSS | – | neutral | Entwurf | 4 | [13-cli.md](13-cli.md) |
| CLI-029 | API-Server stoppen | MUSS | – | neutral | Entwurf | 1 | [13-cli.md](13-cli.md) |
| CLI-030 | Serverstatus abfragen | MUSS | – | neutral | Entwurf | 1 | [13-cli.md](13-cli.md) |
| CLI-031 | Log-Stream | SOLL | – | neutral | Entwurf | 4 | [13-cli.md](13-cli.md) |
| CLI-032 | Daemon starten, stoppen, abfragen | MUSS | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-033 | Daemon aktualisieren | SOLL | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-036 | Runtime-Verwaltung | SOLL | – | neutral | Entwurf | 5 | [13-cli.md](13-cli.md) |
| CLI-037 | Hardware-Übersicht | KANN | – | neutral | Entwurf | 1 | [13-cli.md](13-cli.md) |
| CLI-038 | Anmeldung am Hub | KANN | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-039 | Anmeldung in CI-Umgebungen | KANN | – | neutral | Entwurf | 1 | [13-cli.md](13-cli.md) |
| CLI-040 | Artefakt klonen | KANN | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-041 | Artefakt veröffentlichen | KANN | – | neutral | Entwurf | 4 | [13-cli.md](13-cli.md) |
| CLI-042 | Plugin-Entwicklungsserver | KANN | – | neutral | Entwurf | 4 | [13-cli.md](13-cli.md) |
| CLI-043 | Projektgerüst erzeugen | KANN | – | neutral | Entwurf | 1 | [13-cli.md](13-cli.md) |
| CLI-044 | Remote-Geräteverbund steuern | KANN | – | neutral | Entwurf | 3 | [13-cli.md](13-cli.md) |
| CLI-045 | Versionsausgabe | MUSS | – | neutral | Entwurf | 1 | [13-cli.md](13-cli.md) |
| SDK-001 | SDKs für TypeScript und Python | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-002 | Automatisches Auffinden der lokalen Instanz | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-003 | Explizite Serveradresse | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-004 | Authentifizierung per API-Token | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-005 | Synchrone und asynchrone Nutzung (Python) | KANN | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-010 | Chat-Antwort erzeugen | MUSS | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-011 | Textvervollständigung | SOLL | – | neutral | Entwurf | 1 | [14-sdk.md](14-sdk.md) |
| SDK-012 | Streaming von Fragmenten | MUSS | – | neutral | Entwurf | 3 | [14-sdk.md](14-sdk.md) |
| SDK-013 | Fortschritts- und Ereignis-Callbacks | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-014 | Abbruch einer Vorhersage | MUSS | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-015 | Vorhersagestatistiken | MUSS | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-016 | Vorhersagekonfiguration je Aufruf | MUSS | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-017 | Preset je Aufruf | KANN | – | neutral | Entwurf | 1 | [14-sdk.md](14-sdk.md) |
| SDK-018 | Strukturierte Ausgabe | MUSS | – | neutral | Entwurf | 3 | [14-sdk.md](14-sdk.md) |
| SDK-019 | Bildeingabe | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-020 | Spekulatives Dekodieren | KANN | – | llama.cpp, MLX | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-030 | Mehrstufige Tool-Schleife | SOLL | – | neutral | Entwurf | 3 | [14-sdk.md](14-sdk.md) |
| SDK-031 | Tool-Definition | SOLL | – | neutral | Entwurf | 3 | [14-sdk.md](14-sdk.md) |
| SDK-032 | Ereignisse der Agentenschleife | KANN | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-033 | Fehlerbehandlung bei Tool-Aufrufen | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-034 | Parallele Tool-Ausführung | KANN | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-040 | Embeddings erzeugen | MUSS | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-041 | Tokenisieren und Tokens zählen | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-042 | Prompt-Template anwenden | KANN | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-050 | Modell-Handle mit Laden bei Bedarf | MUSS | – | neutral | Entwurf | 3 | [14-sdk.md](14-sdk.md) |
| SDK-051 | Neue Instanz erzwingen | SOLL | – | neutral | Entwurf | 4 | [14-sdk.md](14-sdk.md) |
| SDK-052 | Ladekonfiguration | MUSS | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-053 | Verweildauer (TTL) setzen | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-054 | Modell entladen | MUSS | – | neutral | Entwurf | 1 | [14-sdk.md](14-sdk.md) |
| SDK-055 | Geladene und heruntergeladene Modelle auflisten | MUSS | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-056 | Modellinformationen | SOLL | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-057 | Modelle suchen und herunterladen | KANN | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-058 | Server- und Systemsteuerung | KANN | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| SDK-059 | Dokumente parsen und abrufen | KANN | – | neutral | Entwurf | 2 | [14-sdk.md](14-sdk.md) |
| RT-001 | Engines als getrennt versionierte Pakete | MUSS | – | neutral | Entwurf | 3 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-002 | Unterstützte Modellformate und Modelltypen | MUSS | – | llama.cpp, MLX | Entwurf | 3 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-003 | Standard-Engine je Modellformat | MUSS | – | neutral | Entwurf | 2 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-004 | Backend-Varianten | MUSS | – | llama.cpp | Entwurf | 3 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-010 | Runtime-Übersicht | SOLL | – | neutral | Entwurf | 3 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-011 | Automatische Aktualisierung der Engines | SOLL | – | neutral | Entwurf | 3 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-012 | Aufräumen ungenutzter Engine-Pakete | KANN | – | neutral | Entwurf | 2 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-013 | Kompatibilitätsprüfung | MUSS | – | neutral | Entwurf | 3 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-014 | Release-Kanal für Engines | KANN | – | neutral | Entwurf | 1 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| RT-015 | Engine als eigener Prozess | SOLL | – | neutral | Entwurf | 2 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| HW-001 | Hardware-Erkennung | MUSS | – | neutral | Entwurf | 3 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| HW-002 | Hardware-Ansicht | SOLL | – | neutral | Entwurf | 3 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| HW-003 | Umgebungsvariablen für Engines | KANN | – | neutral | Entwurf | 2 | [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) |
| HUB-001 | Artefakte beziehen | KANN | – | neutral | Entwurf | 3 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| HUB-002 | Artefakte veröffentlichen | KANN | – | neutral | Entwurf | 3 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| HUB-003 | Preset aus der GUI veröffentlichen | KANN | – | neutral | Entwurf | 2 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| HUB-004 | Änderungen an veröffentlichten Presets hochladen | KANN | – | neutral | Entwurf | 1 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| HUB-005 | Neueste Revision abrufen | KANN | – | neutral | Entwurf | 3 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| HUB-006 | Import per Hub-URL | KANN | – | neutral | Entwurf | 1 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| HUB-010 | Konto und Organisationen | KANN | – | neutral | Entwurf | 3 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| VMOD-001 | Modell-Definition | KANN | – | neutral | Entwurf | 3 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| VMOD-002 | Mehrere Quellen je Modell | KANN | – | neutral | Entwurf | 1 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| VMOD-003 | Metadaten überschreiben | KANN | – | neutral | Entwurf | 1 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| VMOD-004 | Eingebaute Konfiguration und Zusatzfelder | KANN | – | neutral | Entwurf | 3 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| LINK-001 | Privater Geräteverbund | KANN | – | neutral | Entwurf | 4 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| LINK-002 | Entfernte Modelle im Modelllader | KANN | – | neutral | Entwurf | 2 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| LINK-003 | Entfernte Modelle über den lokalen Server | KANN | – | neutral | Entwurf | 2 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| LINK-004 | Bevorzugtes Gerät | KANN | – | neutral | Entwurf | 1 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| LINK-005 | Geräteverwaltung | KANN | – | neutral | Entwurf | 3 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| LINK-006 | Begrenzung des Zugriffs | KANN | – | neutral | Entwurf | 1 | [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) |
| NFR-001 | Vollständiger Offline-Betrieb der Kernfunktionen | MUSS | – | neutral | Entwurf | 2 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-002 | Abgegrenzte Netzwerknutzung | MUSS | – | neutral | Entwurf | 2 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-003 | Inhalte verlassen das Gerät nicht | MUSS | – | neutral | Entwurf | 3 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-010 | Sichere Voreinstellungen des Servers | MUSS | – | neutral | Entwurf | 3 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-011 | Schutz von Geheimnissen | MUSS | – | neutral | Entwurf | 2 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-020 | Unterstützte Plattformen der Desktop-Anwendung | MUSS | – | neutral | Entwurf | 1 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-021 | Mindestausstattung | SOLL | – | neutral | Entwurf | 2 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-022 | Parallelbetrieb von Desktop-Anwendung und Daemon | KANN | – | neutral | Entwurf | 2 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-030 | Reaktionsfähigkeit der Oberfläche unter Last | SOLL | – | neutral | Entwurf | 2 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-031 | Transparenz der Leistung | MUSS | – | neutral | Entwurf | 1 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-032 | Konsistenz über alle Zugänge | MUSS | – | neutral | Entwurf | 2 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-033 | Abwärtskompatibilität von Benutzerdaten | SOLL | – | neutral | Entwurf | 2 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| NFR-040 | Zentrale Verwaltung in Organisationen | KANN | – | neutral | Entwurf | 1 | [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) |
| ENG-001 | Engine als externer Prozess | MUSS | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-002 | Unabhängigkeit von der Engine-Version | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-003 | Parameter-Schema aus der Engine | MUSS | 2 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-004 | Austauschbare Engine | MUSS | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-005 | Austauschbares Backend | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-006 | Engine-Installation registrieren | MUSS | 2 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-007 | Suche nach neuen Parametern und Anpassung an Engine-Updates | MUSS | 2 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-008 | Engine-Aktualisierung anstoßen | SOLL | 3 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-009 | Umgebungsvariablen | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-010 | Weitere Laufzeitumgebungen | SOLL | 14 | neutral | zurückgestellt | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-011 | Zwischenspeicher für Schemata | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-012 | Parameterübergabe per Konfigurationsdatei | MUSS | 2 | Radiance | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-013 | Wiederholbare Abschnitte des Schemas | MUSS | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-014 | Engine über das Produkt beziehen | MUSS | 3 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-015 | Prüfung der Voraussetzungen | MUSS | 2 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-016 | Radiance als nativ gebautes Programm | MUSS | 3 | Radiance | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-017 | Rezepte in der Oberfläche verwalten | MUSS | 3 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-018 | Verfügbare Version einer Engine ermitteln | MUSS | 6 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-019 | Suche nach Updates auf Wunsch und nach Zustimmung | MUSS | 6 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-020 | Updates anzeigen | MUSS | 6 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-021 | Vorversion behalten und zurückgehen | MUSS | 6 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-022 | Bestimmte Version beziehen | SOLL | 6 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-023 | Radiance über das Produkt beziehen | MUSS | 6 | Radiance | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-024 | Aktualisieren aus dem laufenden Betrieb | SOLL | 6 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-025 | Engine im Container ausführen | MUSS | 10 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-026 | Startoptionen des Containers aus dem Rezept | MUSS | 10 | neutral | Entwurf | 9 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-027 | Schema und Version aus dem Image | MUSS | 10 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-028 | Image beziehen, aktualisieren und zurückgehen | SOLL | 10 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-029 | Engine mit eigenem Startprogramm im Image (Paiton) | MUSS | 10 | Paiton | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-030 | Prüfungen des Rechners als Rezeptdaten | MUSS | 10 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-031 | llama.cpp als weitere Engine | MUSS | 13 | llama.cpp | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-032 | Radiance im Container | MUSS | 13 | Radiance | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| ENG-033 | Selbstheilung des Endpunkts der Container-Laufzeit | MUSS | 13 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-001 | Server starten | MUSS | 1 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-002 | Server beenden | MUSS | 1 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-003 | Zustandsmodell | MUSS | 1 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-004 | Mehrere Server gleichzeitig | KANN | 14 | neutral | zurückgestellt | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-005 | Absturz erkennen | MUSS | 1 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-006 | Neustart | SOLL | 2 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-007 | Prüfung vor dem Start | SOLL | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-008 | Keine verwaisten Engine-Prozesse | MUSS | 1 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-009 | Adresse des Servers | SOLL | 2 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-010 | Fortschritt beim Herunterladen | SOLL | 2 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-011 | Oberfläche wieder mit dem laufenden Server verbinden | MUSS | 2 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-012 | Hintergrunddienst als Eigentümer des Servers | MUSS | 1 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-013 | Schließen der Oberfläche bei laufendem Server | MUSS | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-014 | GPU-Speicher frei vor dem nächsten Start | MUSS | 9 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| PROC-015 | Prozessname und Übersicht geladener Dateien und Speicher | SOLL | 13 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-001 | Alle Flags in der Oberfläche einstellbar | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-002 | Typgerechte Bedienelemente | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-003 | Suche und Filter | MUSS | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-004 | Beschreibung und Standardwert | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-005 | Nur gesetzte Flags werden übergeben | MUSS | 1 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-006 | Vorschau des Befehls | MUSS | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-007 | Modellangabe | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-008 | Freitext-Argumente | MUSS | 1 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-009 | Presets gegen das aktuelle Schema prüfen | MUSS | 2 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-010 | Befehl bearbeiten (Abgleich in beide Richtungen) | MUSS | 2 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-011 | Geheime Werte | MUSS | 3 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-012 | Kuratierte Gruppierung | MUSS | 1 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| FLAG-013 | Gestufte Anzeige | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-001 | Preset speichern | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-002 | Presets je Modell | MUSS | 2 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-003 | Preset anwenden und starten | MUSS | 2 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-004 | Presets verwalten | MUSS | 2 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-005 | Presets als lokale Textdateien | MUSS | 2 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-006 | Export als eigenständig lauffähiges Artefakt | MUSS | 3 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-007 | Export als Konfigurationsdatei der Engine | KANN | 3 | vLLM | Entwurf | 1 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-008 | Standard-Preset je Modell | MUSS | 7 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-009 | Preset-Vorlagen | MUSS | 10 | neutral | Entwurf | 12 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-010 | Standard-Templates je Modell | MUSS | 13 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CMD-011 | Templates vergleichen | SOLL | 13 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| TERM-001 | Ausgabe live anzeigen | MUSS | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| TERM-002 | Terminaltreue Darstellung | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| TERM-003 | Verlauf, Suche, Kopieren | SOLL | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| TERM-004 | Ausgabe je Server | KANN | 14 | neutral | zurückgestellt | 1 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| TERM-005 | Sitzungsprotokolle | SOLL | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| RES-001 | Begrenzter Speicherbedarf | MUSS | 2 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| RES-002 | Nicht blockierende Oberfläche | MUSS | 2 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| RES-003 | GPU-Telemetrie | MUSS | 3 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| RES-004 | Abschätzung des GPU-Speicherbedarfs vor dem Start | MUSS | 3 | vLLM | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| RES-005 | Fehlertoleranz gegenüber äußeren Eingaben | MUSS | 1 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| RES-006 | Grenzen im Einstellungsbereich | MUSS | 2 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-001 | Lokal vorhandene Modelle | MUSS | 3 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-002 | Zugangstoken im Schlüsselbund | MUSS | 3 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-003 | Modell auf dem Datenträger in den Katalog aufnehmen | MUSS | 4 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-004 | Modellordner als Quelle | MUSS | 4 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-005 | Eingebaute Quellen | MUSS | 4 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-006 | Erkennung von Modellen und Formaten | MUSS | 4 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-007 | Angaben aus den Modelldateien | MUSS | 4 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-008 | Verwendbarkeit je Engine | MUSS | 4 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-009 | Eigene Angaben zum Eintrag | SOLL | 4 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-010 | Katalogansicht | MUSS | 4 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-011 | Modell aus dem Katalog verwenden | MUSS | 4 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-012 | Presets und Katalogeinträge | MUSS | 4 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-013 | Nicht mehr auffindbare Modelle | MUSS | 4 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-014 | Einlesen des Katalogs | MUSS | 4 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-015 | Nur lesender Zugriff auf Modelle | MUSS | 4 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-016 | Ablage des Katalogs | MUSS | 4 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-017 | Speicherschätzung aus dem Katalog | SOLL | 4 | vLLM | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| MDL-018 | Ein Modellordner für alle Engines | MUSS | 13 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| SMK-001 | Einzelprompt-Test gegen den laufenden Server | MUSS | 3 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-001 | Fester Modell-Endpunkt | MUSS | 7 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-002 | Liste der erreichbaren Modelle | MUSS | 7 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-003 | Modellnamen | MUSS | 7 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-004 | Wechsel des Modells bei Bedarf | MUSS | 7 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-005 | Reihenfolge wartender Anfragen | MUSS | 7 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-006 | Laufende Anfragen vor einem Wechsel | MUSS | 7 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-007 | Unveränderte Durchleitung | MUSS | 7 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-008 | Fehler des Modell-Endpunkts | MUSS | 7 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-009 | Mindesthaltezeit und Leerlauf | SOLL | 7 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-010 | Der Dienst bleibt für Anfragen bereit | MUSS | 7 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-011 | Sperre und Bedienung von Hand | SOLL | 7 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-012 | Modell-Endpunkt in der Oberfläche | MUSS | 7 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-013 | Engines mit eigenem Modellwechsel | SOLL | 7 | Radiance | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-014 | Datensparsamkeit und Zeitbedarf | MUSS | 7 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-015 | Schutz des Modell-Endpunkts | MUSS | 7 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-016 | Fester Modellname | MUSS | 9 | neutral | Entwurf | 9 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-017 | Name für den laufenden Server | SOLL | 9 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-018 | Leitplanken je Preset | MUSS | 9 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-019 | Vorgaben und Grenzen für Felder einer Anfrage | MUSS | 9 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-020 | Abbildung von Feldwerten | SOLL | 9 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-021 | Abbruch bei Endlosschleifen in gestreamten Antworten | SOLL | 9 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| GW-022 | Stillstandswächter | MUSS | 9 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| START-001 | Schnellstart in drei Befehlen | MUSS | 5 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| START-002 | Geprüfte Anleitung | MUSS | 5 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| START-003 | Einrichtungsassistent | MUSS | 5 | neutral | Entwurf | 10 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| START-004 | Leere Ansichten nennen den nächsten Schritt | MUSS | 5 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| START-005 | Systemprüfung | SOLL | 5 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| START-008 | Mängel der Voraussetzungen beheben | MUSS | 12 | neutral | Entwurf | 10 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| START-006 | Start für Mitentwickler mit einem Befehl | MUSS | 5 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| START-007 | Rechnerprüfung für Engines im Container | MUSS | 10 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-001 | Helles und dunkles Farbschema | MUSS | 8 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-002 | Bedienelemente heben sich ab, Anzeigen sind flach | MUSS | 8 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-003 | Kacheln im Raster und drei Ebenen | MUSS | 8 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-004 | Lesbarkeit und Bedienbarkeit in beiden Schemata | MUSS | 8 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-005 | Gestaltung ohne Netz und ohne Mehrlast | MUSS | 8 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-006 | Umschalter für das Ziel des festen Modellnamens | MUSS | 11 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-007 | Ansicht „Empfehlungen" | MUSS | 11 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-008 | Steuerungsebene in der Oberfläche | SOLL | 11 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-009 | Startseite mit Adresse und Modellnamen | MUSS | 13 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-010 | Verständliche Sprache der Oberfläche | MUSS | 13 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-011 | Umschalter zwischen bisheriger und neuer Oberfläche | MUSS | 13 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-012 | Aufbau und Wege der neuen Oberfläche | MUSS | 13 | neutral | Entwurf | 10 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| UI-013 | Gestaltung der neuen Oberfläche | MUSS | 13 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DEV-001 | Entwicklungsmodus im Browser | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DEV-002 | Gleiche Funktion in Entwicklung und Auslieferung | MUSS | 2 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DEV-003 | Testgetriebene Entwicklung | MUSS | 1 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DEV-004 | Abnahme auf Zielhardware | MUSS | 3 | vLLM, Radiance | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DEV-005 | Linux- und Engine-Tests im Container | MUSS | 1 | vLLM | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DEV-006 | Dienst zuerst | MUSS | 9 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DEV-007 | Rechnerabhängige Vorgaben erst nach Erhebung | MUSS | 9 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DEV-008 | Entscheidungen festhalten | MUSS | 9 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-001 | Native Linux-Anwendung | MUSS | 3 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-002 | Linux-Pakete | MUSS | 3 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-003 | Kein gebündelter Browser | MUSS | 3 | neutral | Entwurf | 1 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-004 | Implementierungssprache | MUSS | 1 | neutral | Entwurf | 1 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-005 | Lokal und ohne Datenabfluss | MUSS | 3 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-006 | Leistungsziele | SOLL | 3 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-007 | macOS und Windows | SOLL | 14 | neutral | zurückgestellt | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-008 | Veröffentlichung einer Version | MUSS | 5 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-009 | Installation als `.deb` | MUSS | 5 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-010 | AppImage ohne Installation | MUSS | 5 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-011 | Container-Image der Anwendung | MUSS | 5 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-012 | Server-Modus | MUSS | 5 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-013 | Compose-Datei mit Profilen | MUSS | 5 | neutral | Entwurf | 7 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-014 | Daten und Geheimnisse im Container | MUSS | 5 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-015 | Schutz des Server-Modus | MUSS | 5 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-016 | Einheitliche Konfiguration aller Wege | SOLL | 5 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-017 | Dienst einer älteren Version ersetzen | SOLL | 5 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-018 | Weboberfläche zuerst | MUSS | 9 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-019 | Server-Modus ohne Container | MUSS | 9 | neutral | Entwurf | 10 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-020 | Desktop-Pakete nachziehen | SOLL | 12 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-021 | Protokoll des Server-Modus im Terminal | MUSS | 12 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DIST-022 | Versionsführung und Anzeige in der Oberfläche | SOLL | 13 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-001 | Empfehlungsliste | MUSS | 10 | neutral | Entwurf | 6 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-002 | Zustand je Eintrag | MUSS | 10 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-003 | Bezug auf ausdrückliche Aktion | MUSS | 10 | neutral | Entwurf | 8 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-004 | Speicherplatz vor dem Bezug prüfen | MUSS | 10 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-005 | Fortschritt eines Bezugs | MUSS | 10 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-006 | Bezug abbrechen und fortsetzen | MUSS | 10 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-007 | Ablage und Aufnahme in den Modellkatalog | MUSS | 10 | neutral | Entwurf | 5 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-008 | Netz und Geheimnisse beim Bezug | MUSS | 10 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-009 | Empfehlungsliste pflegen | SOLL | 10 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-010 | Zweite Teildatei eines geteilten Modells bereitstellen | KANN | 14 | llama.cpp | zurückgestellt | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-011 | Empfehlungsliste aus der Ferne aktualisieren und Begleitdateien laden | SOLL | 13 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| DL-012 | Neue Radiance-Modelle auf Hugging Face entdecken und übernehmen | SOLL | 13 | Radiance | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CTL-001 | Steuerschnittstelle über HTTP | SOLL | 11 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CTL-002 | Fortlaufende Ströme | SOLL | 11 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| CTL-003 | Schutz der Steuerschnittstelle | MUSS | 11 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| STAT-001 | Lokale Nutzungs- und Leistungsstatistik | SOLL | 13 | neutral | Entwurf | 4 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| STAT-002 | Dauerhafte lokale Ablage, Aufbewahrung, Export und Zurücksetzen | SOLL | 13 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| STAT-003 | Auswertung nach Zeitraum und Modell | SOLL | 13 | neutral | Entwurf | 2 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
| STAT-004 | Statistik auf Start (neue Oberfläche) und Ansicht „Statistik“ (bisherige) | SOLL | 13 | neutral | Entwurf | 3 | [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) |
