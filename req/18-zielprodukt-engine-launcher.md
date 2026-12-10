# 18 — Zielprodukt: Steuerzentrale für vLLM und Radiance (InfVR)

Diese Datei beschreibt das **zu bauende Produkt**. Die Dateien 01–17 beschreiben den Referenzumfang von LM Studio; welche Teile davon für das Ziel gelten, steht in `19-zielabgleich.md`.

Präfixe: `ENG` (Engine-Anbindung), `PROC` (Prozesssteuerung), `FLAG` (Parameter-Oberfläche), `CMD` (Presets), `TERM` (Terminalausgabe), `RES` (Ressourcen, Telemetrie, Fehlertoleranz), `MDL` (Modelle und Zugangsdaten), `SMK` (Smoke-Test), `GW` (Modell-Endpunkt und Modellwechsel auf Anfrage), `START` (Inbetriebnahme), `UI` (Gestaltung der Oberfläche), `DEV` (Entwicklungsmodus und Vorgehen), `DIST` (Auslieferung, Installationswege und Technologie).

## Quellen und ihr Rang

| Kürzel | Quelle | Rang |
|---|---|---|
| **Spec** | [`spec/infvr-v1.0.md`](../spec/infvr-v1.0.md) — Requirements- und Architekturspezifikation, Draft v1.0 | maßgeblich; bei Widerspruch geht sie den übrigen Quellen vor |
| **CLAUDE.md** | Zielvorstellung im Projektstamm | Ausgangspunkt; von der Spec präzisiert und teils eingeschränkt |
| **REQUEST** | `REQUEST_TO_SPEC.md` — alle Einstellungen der Engine sollen sichtbar sein; die Oberfläche darf von LM Studio abweichen | ergänzend |
| **Präzisierung** | Aussagen des Auftraggebers vom 04.12.2026: (a) lose Kopplung heißt auch, nach neuen Parametern zu suchen und sich an Engine-Updates anzupassen; (b) Radiance läuft als kompiliertes Programm bzw. Container; (c) es besteht keine Bindung an eine Radiance-Version, bisher wird LM Studio genutzt; (d) die lokale Ausführung erfolgt unter Linux, andere Betriebssysteme sind vorerst nachrangig und nur für die Open-Source-Gemeinschaft von Belang; (e) die App darf Engines zum Download anbieten, ähnlich wie LM Studio seine Backends; (f) es soll eine Prüfung der Voraussetzungen (z. B. Python) mit Installationshinweisen geben, falls etwas fehlt oder veraltet ist; (g) Radiance soll kompiliert und performant laufen; (h) mehrere Server sind vorerst nicht vorgesehen; (i) das Schließen der App wird mit einer Warnung quittiert, der Server darf weiterlaufen, das Schließen der Oberfläche spart Ressourcen, und beim Wiederöffnen zeigt die Oberfläche dieselbe Instanz; (j) echtes vLLM läuft im Entwicklungsprojekt höchstens im Container, für Tests genügt das; (k) Rezeptdateien als Vorlagen sind gewünscht, sollen aber über die Oberfläche verwaltet werden; (l) Grenzen für Protokolle und Verlauf sollen im Einstellungsbereich bearbeitbar sein, in greifbaren Größen wie einer Zeilenzahl; (m) holt ein zweites Öffnen das bestehende Fenster nach vorn, ist das in Ordnung; (n) das Änderungsdokument v1.1 ist abgenommen. Vom 07.12.2026: (o) die Anwendung soll einen Modellkatalog führen, in dem der Benutzer auf Modelle auf dem Datenträger zeigen kann. Vom 09.12.2026: (p) die Inbetriebnahme ist zu kompliziert erklärt und soll einfacher und verständlicher werden; (q) die Installationswege sind `.deb`, AppImage und Container, möglichst einfach und flexibel; das Container-Image bleibt schlank, vLLM und Radiance werden aus der App heraus bezogen; (r) Updates für Engines sollen in der App gesucht und eingespielt werden können; nach einmaliger Zustimmung darf die App selbsttätig danach suchen; (s) es soll immer nur ein Modell geladen sein; eine Anfrage mit einem anderen Modellnamen soll das laufende Modell entladen und das angefragte laden, etwa über ein als Standard markiertes Preset; der Client läuft auf demselben Rechner; zunächst wird vollständig entladen; (t) die Oberfläche bekommt den Stil des Entwurfs E (Kacheln im Raster, flache Anzeigen, leicht plastische Bedienelemente) mit hellem und dunklem Modus | jünger als die Spec und geht ihr vor, wo beide sich widersprechen |
| **abgeleitet** | In keiner Quelle wörtlich gefordert, aber nötig, damit eine Forderung erfüllbar oder prüfbar ist | Vorschlag; vor Umsetzung zu bestätigen |

Die Spec legt Architektur und Technologie fest (Rust, Tauri v2, hexagonaler Aufbau, Datenmodell). Diese Datei wiederholt das nicht, sondern formuliert das **beobachtbare Verhalten** so, dass jedes Akzeptanzkriterium ein Test werden kann. Konkrete Bezeichner (Signale, Pfade, Zeitwerte) stehen dort, wo die Spec sie verbindlich nennt.

## Attribute in dieser Datei

Zusätzlich zu den Attributen aus der README trägt jede Anforderung eine **Phase** gemäß Phasenplan der Spec (§7):

| Phase | Inhalt | Umfang |
|---|---|---|
| 1 | Fundament und Kernlogik, Mock-Engine, Prozess-Lebenszyklus | MVP |
| 2 | Engine-Adapter, Entwicklungsserver, Kern-Oberfläche | MVP |
| 3 | Telemetrie, VRAM-Prüfung, Modell-Cache, Schlüsselbund, Smoke-Test, Linux-Pakete | MVP |
| 4 | Modellkatalog: Verweise auf Modelle auf dem Datenträger ([Spec v1.2](../spec/infvr-v1.2-modellkatalog.md)) | Ausbau nach Phase 3 |
| 5 | Installationswege und Inbetriebnahme: veröffentlichte Pakete, Container-Image, Schnellstart, Ersteinrichtung ([Spec v1.4](../spec/infvr-v1.4-installationswege.md), [Spec v1.3](../spec/infvr-v1.3-inbetriebnahme.md)) | Ausbau |
| 6 | Engines in der App verwalten: Updates suchen und einspielen, Vorversion, Radiance beziehen ([Spec v1.5](../spec/infvr-v1.5-engine-verwaltung.md)) | Ausbau |
| 7 | Modell-Endpunkt: Modellwechsel auf Anfrage, immer nur ein Modell geladen ([Spec v1.6](../spec/infvr-v1.6-modellwechsel.md)) | Ausbau |
| 8 | Gestaltung der Oberfläche: Stil des Entwurfs E, helles und dunkles Farbschema ([Spec v1.7](../spec/infvr-v1.7-oberflaechenstil.md)) | Ausbau |
| 9 | Weitere Laufzeitumgebungen (Container als Laufzeit der Engine, SSH, WSL2), macOS und Windows — in Spec v1.0 §7 als „Phase 4", in Spec v1.2 als „Phase 5", bis zum 09.12.2026 hier als Phase 8 geführt | nach dem MVP |

Die Phasennummer bestimmt auch, was `tools/check-ak.ps1 -Phase <n>` prüft: alle Requirements mit Phase ≤ n.

## Zuordnung Spec → Requirements

| Spec | Requirements |
|---|---|
| FR-01 | DEV-001, DEV-002, DIST-005 |
| FR-02 | ENG-004, ENG-005, ENG-006 |
| FR-03 | ENG-003, ENG-007, ENG-011 |
| FR-04 | FLAG-001 bis FLAG-004, FLAG-012, FLAG-013 |
| FR-05 | FLAG-005, FLAG-006, FLAG-008, FLAG-010 |
| FR-06 | PROC-001 bis PROC-003, PROC-005, PROC-008, TERM-001, TERM-002 |
| FR-07 | CMD-001 bis CMD-006, FLAG-009 |
| FR-08 | RES-003, RES-004 |
| FR-09 | MDL-001, MDL-002, FLAG-011 |
| FR-10 | SMK-001 |
| NFR-01 | RES-001, TERM-005 |
| NFR-02 | RES-002 |
| NFR-03 | DIST-005 |
| NFR-04 | DIST-002 |
| NFR-05 | RES-005 |
| §6 Teststrategie | DEV-003, DEV-004 sowie Prüf-AKs in FLAG-010, PROC-003, RES-004, FLAG-009 |
| §7 Phase 4 (hier Phase 9) | ENG-010, DIST-007 |
| Spec v1.2 Modellkatalog | MDL-003 bis MDL-017 |
| Spec v1.3 Inbetriebnahme | START-001 bis START-006 |
| Spec v1.4 Installationswege | DIST-008 bis DIST-017 |
| Spec v1.5 Engines verwalten | ENG-018 bis ENG-024; geändert: ENG-008, DIST-005 |
| Spec v1.6 Modellwechsel | GW-001 bis GW-014, CMD-008; geändert: PROC-009, PROC-012, ENG-016, DIST-005 |
| Spec v1.7 Oberflächenstil | UI-001 bis UI-005 |
| nicht in Spec v1.0 | ENG-008, ENG-012 bis ENG-017, PROC-006, PROC-007, PROC-011 bis PROC-013, RES-006, CMD-007, DEV-005 (Folgen der Präzisierungen, siehe Spec v1.1); PROC-004, TERM-004 (zurückgestellt) |

## Abweichungen, Lücken und Risiken

Punkte, an denen die Spec von anderen Quellen oder von recherchierten Fakten abweicht oder etwas offen lässt. Die Anforderungen unten sind so formuliert, dass sie unter jeder Auflösung gelten; die Spec sollte die Punkte vor Phase 2 klären.

1. **Radiance ist kein Python-Paket** — vom Auftraggeber am 04.12.2026 bestätigt: Radiance läuft als kompiliertes Programm bzw. Container. Die Spec behandelt Radiance dagegen als „vLLM-Derivat" mit Python-Interpreter und `argparse`-Introspektion. Die daraus nötigen Änderungen an der Spec stehen im nächsten Abschnitt. Das README eines Forks von `StillDeadcode/radiance` (Stand 1.6.0, 14.10.2026) beschreibt dagegen einen eigenständigen, kompilierten Server in C++ und HIP: Start `radiance --model <.rad | HF-Repo-ID | Checkpoint-Ordner> --port <n> [flags]`, Installation per Container-Image oder Quellcode-Build, eigenes Containerformat `.rad` mit Konverter. Viele Flags heißen wie bei vLLM (`--max-model-len`, `--max-num-seqs`, `--kv-cache-dtype`), andere sind eigen (`--tp`, `--gpu-headroom-mib`). Folgen, falls das für die eingesetzte Radiance-Version zutrifft:
   - `python_executable` und Python-Introspektion (Spec §3.1, FR-02, FR-03) greifen für Radiance nicht; der Weg über die Hilfeausgabe ist dort der einzige. Laut Anleitung liefert `radiance --help` „das vollständige Schema"; dessen Format ist nicht dokumentiert.
   - Das Container-Image ist der erstgenannte Installationsweg, der Container-Treiber ist aber erst Phase 9 (ENG-010).
   - Die VRAM-Schätzung aus `config.json` (FR-08) hat für `.rad`-Container keine Grundlage.
   - Die Anleitung nennt die Endpunkte `/health`, `/ping`, `/version` und `/v1/models`; was `/health` vor Abschluss des Ladens antwortet, ist nicht beschrieben.
   - **Seit Radiance 2.0 gibt es keine Flags mehr.** Laut Anleitung im Hauptzweig wird der Server ausschließlich über eine YAML-Datei konfiguriert (`radiance --config radiance.yaml`, Prüfung mit `--check`); frühere Kommandozeilen-Flags werden mit Verweis auf den YAML-Schlüssel abgewiesen. Die Datei ist gegliedert (`server`, `memory`, `scheduler`, `models.<id>`) und beschreibt mehrere Modelle je Server. Das zuvor gelesene README eines Forks mit Stand 1.6.0 zeigte noch Flags. **Entschieden am 04.12.2026:** Da keine Bindung an eine bestehende Radiance-Installation besteht, zielt der Radiance-Adapter auf die aktuelle Form (ab 2.0, Konfigurationsdatei); die Flags der 1.x-Reihe werden nicht unterstützt.
   ENG-003, ENG-004, ENG-006 und ENG-012 sind deshalb ohne die Annahmen „Python" und „flache Kommandozeile" formuliert. An der eigenen Installation zu prüfen: Version, Ausgabe von `radiance --help`, Verhalten von `/health`.
2. **Kurierte Engine-Kenntnis gegen „null Lock-in".** Die Overlay-Datei (FLAG-012) und die VRAM-Schätzung (RES-004) enthalten Wissen über konkrete Flag-Namen. Benennt eine Engine ein Flag um, dürfen beide nur an Komfort verlieren, nie die Bedienbarkeit brechen. Das ist als Akzeptanzkriterium aufgenommen.
3. **Export und Geheimnisse.** Ein exportiertes Skript oder eine systemd-Unit (FR-07) läuft ohne die Anwendung und hat damit keinen Zugriff auf das im Schlüsselbund abgelegte Token (FR-09). CMD-006 fordert deshalb, dass Exporte keine Geheimnisse enthalten und stattdessen auf eine vom Benutzer zu füllende Stelle verweisen. In der Spec nicht geregelt.
4. **Schutz vor verwaisten Prozessen.** Der in FR-06 genannte Linux-Mechanismus `PR_SET_PDEATHSIG` hängt am erzeugenden *Thread*, nicht am Prozess. In einer Laufzeit mit Thread-Pool kann er die Engine beenden, obwohl die Anwendung weiterläuft. Mit dem Hintergrunddienst (PROC-012) verschiebt sich die Frage: Die Engine hängt am Dienst, nicht an der Oberfläche. Der Mechanismus muss den Dienst als Ganzes überwachen; PROC-008 prüft beide Richtungen.
5. **Zeitgrenze der Installationsprüfung.** FR-02 verlangt Erkennung in unter 3 s. **Gemessen am 04.12.2026** an vLLM 0.34.0 im Container ohne GPU: `vllm --version` braucht 30 s, der Aufbau des Parsers rund 50 s. **Entschieden:** Die Erkennung liest die Version über den Interpreter aus der Shebang-Zeile des Startskripts aus den Paketmetadaten (0,4 s); die 3-s-Grenze in ENG-006 bleibt damit erreichbar. Die Schema-Ermittlung bleibt langsam und wird zwischengespeichert (ENG-011).
6. **Mehrere Server gleichzeitig.** Das Zustandsmodell der Spec beschreibt einen Server. **Entschieden:** Mehrere Server sind vorerst nicht vorgesehen (PROC-003 AK5); PROC-004 und TERM-004 sind zurückgestellt.
7. **Schließen der Anwendung.** Die Spec regelt den Absturz der Anwendung, nicht das reguläre Schließen bei laufender Engine. **Entschieden:** Das Schließen wird mit einer Warnung quittiert, der Server darf weiterlaufen, und die wieder geöffnete Oberfläche zeigt dieselbe Instanz (PROC-011, PROC-013). Das erfordert einen Hintergrunddienst als Eigentümer des Servers (PROC-012) und hebt die Regel aus FR-06 auf, nach der ein Absturz der Oberfläche die Engine beendet.
8. **„Alle Einstellungen sichtbar" gegen gestufte Anzeige.** REQUEST verlangt Sichtbarkeit aller Einstellungen, FR-04 blendet Experten-Flags zunächst aus. Beides ist vereinbar, solange kein Flag unerreichbar ist (FLAG-001 AK3, FLAG-013).
9. **Wortlaut in FR-07.** „verhindert die App keinen stillen Crash" ist als „verhindert einen stillen Absturz" gelesen.
10. **CLAUDE.md weicht von der Spec ab.** Dort stehen noch Vulkan als Backend, Go als Alternative zu Rust und alle drei Betriebssysteme ohne Stufung. Die Spec schließt Vulkan für das MVP aus, legt Rust fest und verschiebt macOS und Windows in Phase 4; der Auftraggeber hat die anderen Betriebssysteme am 04.12.2026 als vorerst nachrangig bestätigt. **Erledigt:** `CLAUDE.md` ist am 04.12.2026 an den Stand dieser Datei angeglichen.
11. **Betriebssystemunabhängiger Entwicklungsserver.** CLAUDE.md verlangt ihn, die Prozesssteuerung des MVP ist aber auf Linux ausgelegt. Mit der Präzisierung (d) ist das entschärft: Nachgewiesen wird im MVP nur unter Linux (DEV-001 AK3). Praktische Folge: Die Tests der Prozesssteuerung (Pseudo-Terminal, Prozessgruppen, Signale) laufen nur unter Linux; DEV-005 stellt dafür eine Container-Umgebung bereit, die auch von einem Windows-Rechner aus nutzbar ist.
12. **Grenze der losen Kopplung.** Der Wechsel von Radiance 1.x (Flags) auf 2.0 (YAML-Datei) zeigt: Neue, entfallene oder geänderte Parameter lassen sich selbsttätig erkennen; ändert eine Engine aber die *Form* ihrer Konfiguration, braucht der Adapter eine Anpassung. ENG-002 gilt daher innerhalb einer Konfigurationsform.
13. **Engine-Bezug hebt ein Nicht-Ziel der Spec auf.** Die Spec schließt jede Installation durch das Produkt aus (§1.3) und jede ausgehende Verbindung (NFR-03). Nach Präzisierung (e) und (f) bietet das Produkt Engines zum Bezug an und prüft Voraussetzungen (ENG-014, ENG-015). Die Grenze verläuft jetzt so: Engines ja, auf ausdrückliche Aktion und in ein eigenes Verzeichnis; Systempakete, Treiber und GPU-Laufzeiten nie, dafür gibt es nur Hinweise.
14. **Installationsrezepte sind Engine-Wissen.** Ändert eine Engine ihren Installationsweg, veraltet das Rezept. Rezepte liegen deshalb als änderbare Dateien außerhalb des Programms, und das manuelle Registrieren bleibt immer möglich (ENG-014 AK6, AK7).
15. **Echtes vLLM nur im Container.** Im Entwicklungsprojekt steht vLLM höchstens als Container zur Verfügung. Die Tests gegen echtes vLLM laufen deshalb innerhalb eines Containers, der vLLM enthält (DEV-005); ein Container-Treiber im Produkt ist dafür nicht nötig.
16. **Der Modell-Endpunkt hebt drei Grundsätze teilweise auf (09.12.2026).** Bisher galt: Das Produkt stellt keine Inferenz-API bereit (PROC-009 AK2), liegt nicht im Anfragepfad (ENG-016 AK3) und öffnet keinen Netzwerkport (DIST-005 AK3). vLLM kann laut seiner FAQ nicht mehrere Modelle an einem Port bedienen und nennt selbst eine vorgeschaltete Schicht als Weg; der Wunsch „eine Anfrage mit anderem Modellnamen wechselt das Modell" ist deshalb nur mit einer solchen Schicht erfüllbar. **Aufgelöst:** Die drei Kriterien nennen den Modell-Endpunkt als Ausnahme. Er ist in der Vorgabe aus, lauscht nur an der Loopback-Adresse, leitet unverändert durch und speichert keine Inhalte (GW-001, GW-007, GW-014). „Höchstens ein Server" (PROC-003 AK5) bleibt unverändert.
17. **Selbsttätige Suche nach Engine-Updates gegen „keine selbsttätigen Netzwerkzugriffe" (09.12.2026).** **Entschieden:** Nach einmaliger Zustimmung darf die Oberfläche suchen (ENG-019); in der Vorgabe bleibt es bei keiner Verbindung ohne Knopfdruck, installiert wird nie selbsttätig, und für das Produkt selbst gibt es keine Suche. CLAUDE.md ist entsprechend angepasst.
18. **Der Hintergrunddienst bleibt mit Modell-Endpunkt dauerhaft bestehen.** Das weicht von PROC-012 AK3 ab und macht das Produkt für diese Zeit zu einem Dienst, der auf Anfragen wartet. Folge: Speicherbedarf im Leerlauf (GW-010 AK4) und der Start mit der Anmeldung werden zu eigenen Prüfpunkten.
19. **Der Server-Modus ist eine Weboberfläche, die Programme starten kann.** Wer sie erreicht, kann im Rahmen des Containers beliebige Befehle ausführen (Rezepte, Engine-Start). DIST-015 verlangt die Prüfung von `Host` und `Origin` und einen Zugangsschlüssel für jede Freigabe über den eigenen Rechner hinaus; umgesetzt in Phase 5. Der Modell-Endpunkt startet und beendet ebenfalls Server; für ihn gilt seit dem Review der Phasen 5 bis 8 GW-015 mit denselben Namen und demselben Schlüssel, ergänzt um eine eigene Liste erlaubter Herkünfte.
20. **Ungeprüfte Annahmen der Ergänzungen vom 09.12.2026.** Nicht an Installation oder Zielhardware belegt sind: der GPU-Zugriff aus dem Container für AMD und NVIDIA und die Übernahme der Gerätegruppen (DIST-013); die Versionsabfrage für die ROCm-Variante von vLLM und die Angabe einer bestimmten Version im Bezug (ENG-018, ENG-022); ob das vorgebaute Radiance außerhalb eines Containers läuft und welche Versionsmarken es gibt (ENG-023); ob `--served-model-name` mehrere Namen annimmt (GW-003); wie schnell der GPU-Speicher nach dem Ende von vLLM frei ist (GW-004). Die Listen stehen in Spec v1.4 §9, v1.5 §6 und v1.6 §13.
21. **Der Radiance-Adapter kam erst in Phase 6.** ENG-012, ENG-013 und ENG-016 waren seit Phase 2 und 3 gefordert und bis dahin als begründete Lücken geführt; ENG-023 und GW-013 setzen den Adapter voraus. Er ist umgesetzt (`crates/adapters/src/engines/radiance.rs`); offen bleibt nur ENG-016/AK4, der Leistungsvergleich auf der Zielhardware (`tools/ak-luecken.txt`).
22. **Der neue Stil ist nur für das Dashboard gezeichnet (09.12.2026).** Entwurf E1 zeigt Rahmen und Dashboard in beiden Farbschemata; für die übrigen Ansichten und die Dialoge gelten die Regeln der Spec v1.7, gezeichnet sind sie nicht. UI-003 AK5 verlangt deshalb, dass der Auftraggeber die umgestalteten Ansichten an Bildschirmfotos abnimmt, bevor die Phase als erledigt gilt. Bei der Umsetzung belegt (Spec v1.7 §5.3): WebKitGTK meldet das Farbschema aus der GTK-Einstellung und gibt Änderungen weiter (UI-001 AK2); ob eine echte Arbeitsumgebung diese Einstellung setzt, ist ungeprüft. Inter, Manrope und JetBrains Mono stehen unter der SIL Open Font License 1.1 und liegen samt Lizenztext bei (UI-005 AK1). Weil WebKitGTK ohne beschleunigte Komposition keine Unschärfe zeichnet, sind Dialoge und Menüs deckend (UI-005 AK2).

## Erforderliche Änderungen an der Spec

Solange die Spec v1.0 nicht angepasst ist, widerspricht sie an diesen Stellen den Anforderungen dieser Datei; es gelten die Präzisierungen. Die Änderungen sind in [`spec/infvr-v1.1-aenderungen.md`](../spec/infvr-v1.1-aenderungen.md) ausformuliert; der Auftraggeber hat das Dokument am 04.12.2026 abgenommen.

| Stelle der Spec | Heutiger Inhalt | Nötige Änderung | Requirement |
|---|---|---|---|
| Kopf, §1.1, §1.3 | Radiance als „vLLM-Derivat", „vLLM-kompatible Engines" | Radiance als eigenständige Engine mit eigener Konfiguration führen | ENG-004 |
| §3.1 `EngineInstallation` | `python_executable`, `entrypoint_cmd` als Python-Aufruf | allgemeiner Startbefehl; Python-Interpreter nur für Python-Engines | ENG-006 |
| FR-02 | Registrierung „über den Pfad zur Python-Binary" | Pfad zum Programm der Engine | ENG-006 |
| FR-03 | Python-Introspektion als Hauptweg für beide Engines | Hauptweg je Adapter; für Radiance die Hilfeausgabe, ohne Warnhinweis | ENG-003 |
| §3.2 `FlagSchema` | flache Liste von Flags | gegliederte Parameter mit wiederholbaren Abschnitten (je Modell) | ENG-003, ENG-013 |
| §3.3 `ServerPreset` | ein `model_ref`, `flags`, `raw_extra_args` | mehrere Modelle je Server möglich; Parameter je Abschnitt | ENG-013, CMD-001 |
| FR-05 | Vorschau und Bearbeitung einer Shell-Zeile | für Datei-konfigurierte Engines: Vorschau und Bearbeitung der erzeugten Konfigurationsdatei | ENG-012, FLAG-006, FLAG-010 |
| FR-06 | Eskalation nach 10 s | Frist je Engine; Radiance räumt laut Anleitung standardmäßig 30 s zum Abarbeiten ein | PROC-002 |
| FR-08 | VRAM-Schätzung aus `config.json` und vLLM-Parametern | je Engine; für Radiance andere Stellgrößen (`gpu-headroom-mib`, `placement`) oder keine Schätzung | RES-004 |
| FR-09 | Modelle aus `$HF_HOME` | zusätzliche Modellorte je Engine (Radiance: eigener Cache, `.rad`-Dateien) | MDL-001 |
| §7 | Container-Treiber in Phase 4 | keine; für das MVP wird Radiance als lokal gebautes Programm betrieben | ENG-010 |
| Kopf „Ziel-Engines" | Radiance ohne Versionsangabe | Radiance ab 2.0 | ENG-004 |
| §1.3 | „Kein Python-Environment-Installer" | Engines auf Wunsch beziehen; Systemvoraussetzungen nur prüfen und Hinweise geben | ENG-014, ENG-015, ENG-016 |
| NFR-03 | keine ausgehenden Verbindungen | Ausnahme: vom Benutzer ausgelöster Bezug oder Aktualisierung einer Engine | DIST-005, ENG-008 |
| §2.2, §2.3 | Anwendungslogik im Prozess der Oberfläche | Hintergrunddienst als Eigentümer des Servers; Oberfläche als Client über lokalen Kanal | PROC-012 |
| FR-06 (Absturz der Oberfläche) | Engine wird beendet | Server läuft weiter und ist wieder verbindbar; beendet wird nur beim Ausfall des Dienstes | PROC-008, PROC-011 |
| — (fehlt) | Schließen bei laufendem Server | Warnung, Server darf weiterlaufen, Wiederverbinden mit derselben Instanz | PROC-013, PROC-011 |
| §3.4 | ein Server, implizit | ausdrücklich höchstens ein Server im MVP | PROC-003 |
| NFR-01 | 150 MB für die App | Die Grenze gilt dem Ausgabeverlauf, nicht der Anwendung: Die Ausgabe der Engine vergrößert den Speicherbedarf nur bis zu einer festen Schranke; für den Grundbedarf von Oberfläche und Dienst gibt es keinen festen Wert (Klarstellung vom 05.12.2026) | RES-001 |
| §6.1 Nr. 4 | Hardware-Tests gegen echte Engines | zusätzlich: Tests gegen echtes vLLM in einem Container ohne GPU | DEV-005 |
| §7 | Phasenplan | Dienst in Phase 1; Voraussetzungsprüfung in Phase 2; Engine-Bezug in Phase 3 | PROC-012, ENG-015, ENG-014 |

---

## Engine-Anbindung

### ENG-001 — Engine als externer Prozess
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Inferenz ausschließlich durch Starten des Programms einer lokal installierten Engine als eigenen Betriebssystemprozess bereitstellen und DARF selbst keinen Engine-Code enthalten oder mitliefern.
- **Akzeptanzkriterien:**
  - AK1: WENN die Abhängigkeiten und das Installationspaket geprüft werden, DANN ist keine Engine und keine Engine-Bibliothek enthalten.
  - AK2: WENN ein Server gestartet wird, DANN existiert ein vom Produkt gestarteter Kindprozess, dessen Programm die registrierte Engine ist.
  - AK3: GEGEBEN keine registrierte Engine, DANN startet das Produkt, weist darauf hin und bleibt bedienbar.
  - AK4: Engines kommen nur auf ausdrückliche Aktion des Benutzers hinzu (ENG-006, ENG-014); Systempakete, Treiber und GPU-Laufzeiten installiert das Produkt nie selbst (ENG-015).
- **Quelle:** CLAUDE.md · Spec §1.1 · Präzisierung (e)

### ENG-002 — Unabhängigkeit von der Engine-Version
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS mit einer aktualisierten Engine weiterarbeiten, ohne selbst geändert, neu gebaut oder aktualisiert zu werden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Engine-Version mit einem dem Produkt zum Bauzeitpunkt unbekannten Flag, WENN die Engine aktualisiert wird, DANN ist dieses Flag in der Oberfläche einstellbar, ohne dass das Produkt aktualisiert wurde.
  - AK2: GEGEBEN eine Engine-Version, die ein Flag entfernt oder dessen Typ ändert, DANN wird das Flag entsprechend angeboten und betroffene Presets werden gemäß FLAG-009 behandelt.
  - AK3: Die Testsuite enthält einen Lauf gegen die simulierte Engine, deren Flag-Satz sich zwischen zwei Starts ändert.
- **Details:** Gilt für Änderungen an Parametern innerhalb einer Konfigurationsform. Wechselt eine Engine die Form (Flags ↔ Konfigurationsdatei), ist der Adapter anzupassen; siehe „Abweichungen" Nr. 12.
- **Abhängigkeiten:** ENG-003, ENG-007, FLAG-008
- **Quelle:** CLAUDE.md · Spec §1.2 Kernziel 1

### ENG-003 — Parameter-Schema aus der Engine
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS das vollständige Parameter-Schema zur Laufzeit aus der installierten Engine ermitteln und DARF Flags nicht fest im Programm hinterlegen.
- **Akzeptanzkriterien:**
  - AK1: WENN das Schema ermittelt wird, DANN verwendet das System den im Adapter festgelegten Hauptweg der Engine: strukturiertes Auslesen der Parameterdefinition, wo die Engine es erlaubt, sonst die Hilfeausgabe.
  - AK2: FALLS das strukturierte Auslesen einer Engine scheitert, die es eigentlich erlaubt, DANN wird das Schema aus der Hilfeausgabe gewonnen und die Oberfläche zeigt den Hinweis „Fallback-Parser aktiv". Bei Engines, deren Hauptweg die Hilfeausgabe ist, erscheint kein Warnhinweis.
  - AK3: Das Schema enthält je Flag Name, Aliasse, Werttyp, Standardwert, Beschreibung und ein Kennzeichen „veraltet", soweit die Engine sie preisgibt.
  - AK4: FALLS sich der Werttyp eines Flags nicht bestimmen lässt, DANN wird es als Textfeld angeboten und nicht weggelassen.
  - AK5: Das ermittelte Schema wird vor der Verwendung auf Gültigkeit geprüft; ein ungültiges Ergebnis führt zu AK2 bzw. zu einer Fehlermeldung, nie zu einem Absturz.
  - AK6: FALLS beide Wege scheitern, DANN nennt das Produkt die Ursache und ein Start ausschließlich über Freitext-Argumente bleibt möglich.
  - AK7: Das Schema kann gegliedert sein: Parameter gehören zu Abschnitten, und Abschnitte können sich wiederholen (z. B. je Modell).
- **Details:** Werttypen laut Spec §3.2: Wahrheitswert (`--flag`/`--no-flag`, bei vLLM auch `--enable-x`/`--disable-x`), Text, Ganzzahl, Gleitkommazahl, Auswahl, Textliste, JSON-Objekt. Für vLLM ist der strukturierte Weg das Auslesen des `argparse`-Objekts über ein mitgeliefertes Skript im Interpreter der Engine. Geprüft an vLLM 0.34.0: Parser aus `vllm.entrypoints.common.cli_args.make_arg_parser`, 327 Parameter; Hilfetexte entstehen nur, wenn `--help` im Aufruf steht; der Ersatzweg braucht `vllm serve --help=all`, da `--help` nur eine Übersicht zeigt; ohne GPU muss die Testumgebung `VLLM_TARGET_DEVICE=cpu` setzen. Radiance ist kompiliert; Hauptweg ist dort `radiance --help`, dessen Format an der Installation zu erheben ist. „Flag" steht in dieser Datei allgemein für einen Parameter der Engine, auch wenn er als Schlüssel einer Konfigurationsdatei übergeben wird (ENG-012).
- **Quelle:** Spec FR-03, §3.2 · Präzisierung · https://codeberg.org/StillDeadcode/radiance

### ENG-004 — Austauschbare Engine
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS alle engine-spezifischen Einzelheiten hinter einer einheitlichen Adapter-Schnittstelle kapseln und Adapter für vLLM und Radiance mitliefern.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN je eine registrierte Installation beider Engines, WENN ein Preset der zweiten gestartet wird, DANN läuft deren Programm mit deren Flags.
  - AK2: Ein Adapter bestimmt mindestens: Versionsermittlung, Hauptweg der Schema-Ermittlung, Startbefehl, Form der Parameterübergabe (Kommandozeile oder Konfigurationsdatei), Übergabe des Modells, Endpunkt der Bereitschaftsprüfung, Frist für das Beenden und Standard-Umgebungsvariablen.
  - AK3: Die Kernlogik enthält keine Fallunterscheidung nach Engine; nachweisbar dadurch, dass der Adapter der simulierten Engine ohne Änderung der Kernlogik hinzugefügt ist.
  - AK4: Das Produkt setzt keine Flag-Namen einer Engine als vorhanden voraus.
- **Details:** vLLM ist ein Python-Programm und erwartet das Modell als Positionsargument (`vllm serve <modell>`) und Parameter als Flags. Radiance ist ein kompiliertes Programm; bis 1.x nahm es Flags (`--model`), seit 2.0 laut Anleitung nur eine Konfigurationsdatei (`radiance --config <datei>`). Der mitgelieferte Radiance-Adapter unterstützt Radiance ab 2.0; ältere Versionen weist er bei der Registrierung mit Hinweis ab.
- **Quelle:** CLAUDE.md · Spec FR-02 · Präzisierung

### ENG-005 — Austauschbares Backend
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Engine mehrere Installationen mit unterschiedlichem Rechen-Backend führen und je Preset wählbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN zwei Installationen derselben Engine, WENN ein Preset auf die andere umgestellt wird, DANN startet es mit dieser und alle übrigen Einstellungen bleiben erhalten.
  - AK2: Jede Installation trägt eine frei vergebbare Bezeichnung und zeigt Pfad und erkannte Version.
  - AK3: Backend-typische Umgebungsvariablen sind als Standard der Installation hinterlegbar (ENG-009).
- **Details:** Das Backend ergibt sich aus der installierten Variante der Engine (z. B. ROCm- oder CUDA-Build). Vulkan ist im MVP ausdrücklich nicht vorgesehen (Spec §1.3).
- **Quelle:** CLAUDE.md · Spec FR-02, §1.3

### ENG-006 — Engine-Installation registrieren
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS das Registrieren einer vorhandenen Engine-Installation über die Angabe ihres Programms bzw. Interpreters erlauben und die Angabe prüfen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Pfad angegeben wird, DANN erkennt der passende Adapter Engine-Typ, Version und Startbefehl innerhalb von 3 s.
  - AK2: FALLS die Erkennung scheitert, DANN wird die Installation nicht gespeichert und eine Diagnose mit konkreter Ursache angezeigt (z. B. Modul fehlt, falsche Umgebung, Programm nicht ausführbar).
  - AK3: Installationen in virtuellen Umgebungen, in Umgebungen von Paketmanagern und im Systempfad werden gleich behandelt.
  - AK4: Eine kompilierte Engine wird über den Pfad zu ihrem Programm registriert; ein Python-Interpreter ist dafür nicht erforderlich.
- **Details:** Zur 3-s-Grenze siehe „Abweichungen" Nr. 5.
- **Quelle:** Spec FR-02, §1.3 · Präzisierung

### ENG-007 — Suche nach neuen Parametern und Anpassung an Engine-Updates
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS selbsttätig erkennen, dass sich eine registrierte Engine geändert hat, und sein Parameter-Schema ohne Zutun des Benutzers anpassen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine außerhalb des Produkts aktualisierte Engine, WENN sie ausgewählt oder ein Preset von ihr geöffnet wird, DANN ist das Schema auf dem Stand der installierten Version, ohne dass der Benutzer etwas auslösen musste.
  - AK2: Eine Änderung wird an abweichender Versionsangabe oder an geändertem Inhalt des Engine-Pakets erkannt, also auch bei gleich gebliebener Versionsnummer.
  - AK3: WENN der Benutzer „nach neuen Parametern suchen" wählt, DANN wird das Schema sofort neu ermittelt.
  - AK4: WENN sich das Schema geändert hat, DANN zeigt das Produkt alte und neue Version sowie hinzugekommene, entfallene und in Typ, Standardwert oder Beschreibung geänderte Flags.
  - AK5: Hinzugekommene Flags sind gemäß FLAG-012 als neu gekennzeichnet.
  - AK6: Bestehende Presets behalten alle Werte; nicht mehr passende Flags werden gemäß FLAG-009 behandelt.
- **Abhängigkeiten:** ENG-003, ENG-011, FLAG-009, FLAG-012
- **Quelle:** Präzisierung · Spec FR-03, §1.2 Kernziel 1

### ENG-008 — Engine-Aktualisierung anstoßen
- **Priorität:** SOLL  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS eine über das Produkt bezogene Engine auf ausdrückliche Aktion des Benutzers aktualisieren und die Ausgabe des Vorgangs anzeigen können.
- **Akzeptanzkriterien:**
  - AK1: WENN die Aktualisierung gestartet wird, DANN läuft das Aktualisierungsrezept der Engine und seine Ausgabe erscheint wie in TERM-001.
  - AK2: SOLANGE ein Server dieser Installation läuft, wird die Aktualisierung nicht gestartet und der Grund genannt.
  - AK3: WENN die Aktualisierung abgeschlossen ist, DANN greift ENG-007 und zeigt die Änderungen am Schema.
  - AK4: FALLS die Aktualisierung scheitert, DANN bleibt die bisherige Installation nutzbar.
  - AK5: Es gibt keine selbsttätige Aktualisierung; eine selbsttätige Prüfung auf neue Versionen findet nur nach Zustimmung des Benutzers statt (ENG-019) und in der Vorgabe nicht.
- **Details:** War zwischenzeitlich verworfen (Spec §1.3 „Kein Python-Environment-Installer"); mit Präzisierung (e) wieder aufgenommen. Umsetzung (05.12.2026, abgeleitet): Eine Aktualisierung bezieht die Engine neu in ein eigenes Verzeichnis (eigene Aktualisierungsschritte des Rezepts oder dieselben wie beim Bezug) und stellt erst nach Erfolg die bestehende Installation darauf um; Kennung, Name und Presets bleiben, das alte Verzeichnis wird danach entfernt. Ein Upgrade an Ort und Stelle könnte eine Python-Umgebung bei einem Fehler unbrauchbar hinterlassen und verletzte AK4. Außerhalb des Produkts installierte Engines aktualisiert der Benutzer selbst; das Produkt erkennt die Änderung (ENG-007).
- **Abhängigkeiten:** ENG-014, ENG-007
- **Quelle:** CLAUDE.md · Präzisierung (e)

### ENG-009 — Umgebungsvariablen
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Installation und je Preset Umgebungsvariablen festlegen lassen, die dem Engine-Prozess übergeben werden.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Variable gesetzt ist, DANN ist sie im gestarteten Prozess vorhanden; Variablen des Presets überschreiben die der Installation.
  - AK2: Gesetzte Variablen erscheinen in der Befehlsvorschau vor dem Befehl (FLAG-006).
  - AK3: Als geheim markierte Variablen unterliegen FLAG-011.
- **Details:** Beispiel der Spec: `HIP_VISIBLE_DEVICES=0`. Bezug zur Referenz: HW-003.
- **Quelle:** Spec §3.1, §3.3, FR-05

### ENG-010 — Weitere Laufzeitumgebungen
- **Priorität:** SOLL  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Engines außer lokal auch in einem Container, über SSH auf einem entfernten Rechner und in einem Linux-Subsystem starten können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Installation mit anderer Laufzeitumgebung, DANN verhalten sich Start, Stopp, Zustand und Terminalausgabe wie bei lokalem Start.
  - AK2: WENN ein Server in einem Container gestoppt wird, DANN ist auch der Container beendet.
  - AK3: Im Container sind die GPU-Geräte der gewählten Plattform verfügbar.
  - AK4: Im MVP ist die Laufzeitumgebung so gekapselt, dass eine weitere ohne Änderung der Kernlogik hinzukommt.
- **Details:** Bleibt nach dem MVP (Phase 9; in Spec v1.0 als Phase 4 geführt). Gemeint ist die Engine in einem eigenen Container, gesteuert von der App; dass die App selbst als Container läuft, regelt DIST-011. Für das MVP wird Radiance als lokal gebautes Programm betrieben (Quellcode-Build unter Linux laut Anleitung möglich); das Container-Image ist damit keine Voraussetzung (ENG-016). Tests gegen echtes vLLM im Container brauchen diese Anforderung nicht (DEV-005). SSH und Linux-Subsystem dienen Clients unter anderen Betriebssystemen und sind entsprechend nachrangig (DIST-007).
- **Quelle:** Spec §7 Phase 4, §2.2 · Präzisierung

### ENG-011 — Zwischenspeicher für Schemata
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS ein ermitteltes Schema je Engine-Stand lokal zwischenspeichern und bei unveränderter Engine daraus bedienen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine unveränderte Engine, WENN ihr Schema erneut benötigt wird, DANN liegt es in unter 50 ms vor und es wird kein Engine-Prozess gestartet.
  - AK2: WENN eine Änderung nach ENG-007 erkannt wird, DANN wird der Eintrag verworfen und neu ermittelt.
  - AK3: FALLS der Zwischenspeicher beschädigt ist, DANN wird er verworfen und das Schema neu ermittelt.
- **Quelle:** Spec FR-03

### ENG-012 — Parameterübergabe per Konfigurationsdatei
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** Radiance  ·  **Status:** Entwurf
- **Anforderung:** WO eine Engine ihre Parameter als Konfigurationsdatei erwartet, MUSS das System diese Datei aus den Einstellungen erzeugen und der Engine beim Start übergeben.
- **Akzeptanzkriterien:**
  - AK1: WENN gestartet wird, DANN enthält die erzeugte Datei genau die gesetzten Parameter in der Gliederung der Engine, und der Startbefehl verweist auf sie.
  - AK2: Die erzeugte Datei ist deterministisch: Gleiche Einstellungen ergeben denselben Inhalt.
  - AK3: Die Datei liegt in einem vom Produkt verwalteten lokalen Verzeichnis und bleibt für die Dauer des Laufs unverändert.
  - AK4: Geheime Werte stehen nicht im Klartext in der Datei, sofern die Engine einen Verweis auf eine Umgebungsvariable erlaubt.
  - AK5: Alle Anforderungen an Flags (FLAG-001 bis FLAG-013) gelten sinngemäß für Schlüssel der Konfigurationsdatei.
- **Details:** Radiance ab 2.0: `radiance --config <datei.yaml>`, Abschnitte `server`, `memory`, `scheduler`, `models.<id>`; für den API-Schlüssel gibt es `api-key-env`. Nicht in der Spec; siehe „Erforderliche Änderungen an der Spec".
- **Abhängigkeiten:** ENG-004, FLAG-006, FLAG-010
- **Quelle:** Präzisierung (abgeleitet) · https://codeberg.org/StillDeadcode/radiance

### ENG-013 — Wiederholbare Abschnitte des Schemas
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO das Schema einer Engine einen Abschnitt als wiederholbar ausweist, MUSS die Oberfläche das Hinzufügen und Entfernen weiterer Exemplare dieses Abschnitts anbieten und das Preset sie speichern.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Exemplar eines wiederholbaren Abschnitts hinzugefügt wird, DANN erscheinen dessen Parameter als eigener Block mit denselben Bedienelementen wie beim ersten.
  - AK2: WENN gestartet wird, DANN enthält die erzeugte Konfiguration alle Exemplare des Presets.
  - AK3: GEGEBEN ein Schema ohne wiederholbare Abschnitte, DANN bietet die Oberfläche kein Hinzufügen an.
  - AK4: Die Kernlogik kennt keinen Sonderfall für „Modelle"; ob und was wiederholbar ist, bestimmt allein das Schema.
- **Details:** Mehrere Modelle in einem Server zu bedienen ist Sache der Engine. Das Produkt stellt nur dar, was das Schema hergibt: Bei Radiance ab 2.0 ist der Modell-Abschnitt (`models.<id>`) wiederholbar, bei vLLM gibt es keinen solchen Abschnitt. Folgt aus ENG-003 AK7 und FLAG-001; eine eigene Entscheidung über „mehrere Modelle" entfällt damit.
- **Abhängigkeiten:** ENG-012, CMD-001
- **Quelle:** Präzisierung (abgeleitet) · https://codeberg.org/StillDeadcode/radiance

### ENG-014 — Engine über das Produkt beziehen
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS die unterstützten Engines zum Bezug anbieten und sie auf ausdrückliche Aktion des Benutzers in ein vom Produkt verwaltetes Verzeichnis installieren.
- **Akzeptanzkriterien:**
  - AK1: WENN der Bereich „Engines" geöffnet wird, DANN sind die beziehbaren Engines mit ihren Varianten (z. B. je Rechen-Backend) und die bereits registrierten Installationen aufgeführt.
  - AK2: WENN ein Bezug gestartet werden soll, DANN läuft zuvor die Voraussetzungsprüfung (ENG-015); bei fehlenden Voraussetzungen startet der Bezug nicht.
  - AK3: SOLANGE der Bezug läuft, erscheint die Ausgabe des Vorgangs wie in TERM-001 und der Vorgang ist abbrechbar; ein Abbruch hinterlässt keine als nutzbar geführte Installation.
  - AK4: WENN der Bezug abgeschlossen ist, DANN ist die Installation geprüft und registriert (ENG-006), ohne dass der Benutzer einen Pfad angeben muss.
  - AK5: Jede so entstandene Installation liegt in einem eigenen Unterverzeichnis und lässt sich vollständig entfernen, ohne andere Installationen oder das System zu berühren.
  - AK6: Die Schritte des Bezugs stehen je Engine in einer lokalen Rezeptdatei, die als Vorlage mitgeliefert wird, der Installationsanleitung der Engine folgt und über die Oberfläche verwaltet wird (ENG-017); das Produkt enthält die Engine nicht.
  - AK7: FALLS ein Rezept scheitert, DANN zeigt das Produkt die Ausgabe des fehlgeschlagenen Schritts; das manuelle Registrieren einer selbst installierten Engine (ENG-006) bleibt immer möglich.
  - AK8: Der Bezug ist die einzige Funktion neben ENG-008, bei der das Produkt Verbindungen ins Netz veranlasst (DIST-005).
- **Details:** Vorbild in der Referenz: RT-001, RT-010. vLLM: isolierte Python-Umgebung je Installation, Variante nach Backend. Radiance: siehe ENG-016. Rezepte sind Engine-Wissen, das veralten kann; AK6 und AK7 begrenzen den Schaden. Hebt das Nicht-Ziel „Kein Python-Environment-Installer" der Spec (§1.3) auf. Umsetzung (05.12.2026, abgeleitet): Schritte sind Befehle ohne Shell mit dem einzigen Platzhalter `{dir}` und laufen nacheinander im Pseudo-Terminal des Dienstes; höchstens ein Auftrag zugleich, er überlebt das Schließen der Oberfläche. Die vLLM-Vorlage folgt der Installationsanleitung (uv, `--managed-python`; Varianten CUDA, ROCm, CPU); die von uv geholte Python-Version liegt im Verzeichnis der Installation, damit das Entfernen vollständig ist. Netzzugriffe gehen von den Programmen des Rezepts aus; eigener Code des Produkts verbindet sich nur mit dem lokalen Server (für AK8 in `tools/ci.sh` geprüft). Ein echter Bezug ist mit `pwsh tools/test-vllm.ps1 bezug` nachgewiesen.
- **Abhängigkeiten:** ENG-006, ENG-015
- **Quelle:** Präzisierung (e)

### ENG-015 — Prüfung der Voraussetzungen
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Engine prüfen, ob die benötigten Voraussetzungen auf dem Rechner vorhanden und aktuell genug sind, und für jede fehlende oder veraltete einen Installationshinweis geben.
- **Akzeptanzkriterien:**
  - AK1: Die Prüfung läuft beim Registrieren, vor einem Bezug und auf Wunsch des Benutzers.
  - AK2: Je Voraussetzung zeigt das Ergebnis einen der Zustände „vorhanden", „fehlt", „veraltet" sowie gefundene und geforderte Version.
  - AK3: Für „fehlt" und „veraltet" erscheint ein konkreter Hinweis zur Installation, passend zur erkannten Distribution, als kopierbarer Text.
  - AK4: Das Produkt installiert oder ändert keine Voraussetzung selbst und verlangt keine Administratorrechte.
  - AK5: Welche Voraussetzungen und Mindestversionen eine Engine hat, steht in der Rezeptdatei (ENG-014 AK6) bzw. wird, wo möglich, aus den Metadaten der installierten Engine gelesen; es ist nicht fest im Programm hinterlegt.
  - AK6: FALLS eine Voraussetzung nicht prüfbar ist, DANN wird sie als „nicht prüfbar" angezeigt und blockiert nichts.
  - AK7: Die Prüfung ist gegen eine simulierte Systemumgebung testbar.
- **Details:** Geprüft am 04.12.2026 an den Paketmetadaten von vLLM 0.34.0: Python ≥ 3.11 und < 3.15 (die frühere Recherche nannte 3.10 bis 3.13). Noch ungeprüft: für ROCm mindestens ROCm 6.3, vorgebaute ROCm-Pakete nur für Python 3.12. Ein Quellcode-Build von Radiance verlangt git, einen C++20-Compiler, CMake ab 3.21 und Ninja sowie einen passenden `amdgpu`-Treiber. Bezug zur Referenz: RT-013.
- **Quelle:** Präzisierung (f) · https://docs.vllm.ai/en/latest/getting_started/installation/gpu/ · https://codeberg.org/StillDeadcode/radiance

### ENG-016 — Radiance als nativ gebautes Programm
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** Radiance  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Radiance als nativ für die GPU des Rechners kompiliertes Programm beziehen und ohne zwischengeschaltete Schicht ausführen.
- **Akzeptanzkriterien:**
  - AK1: WENN Radiance über das Produkt in der Variante aus dem Quellcode bezogen wird, DANN wird es für die erkannte GPU-Familie gebaut; die erkannte Familie ist vor dem Build sichtbar und änderbar. Die vorgebaute Variante (ENG-023) bringt Kernel für die im Image gebündelten Familien mit.
  - AK2: Der gebaute Server läuft als gewöhnlicher Prozess des Wirtssystems, nicht in einem Container.
  - AK3: Das Produkt liegt nicht im Anfragepfad: Anfragen an den Port der Engine gehen unmittelbar an deren Server. Nur wer den Modell-Endpunkt anspricht (GW-001), geht bewusst über das Produkt.
  - AK4: Die mit dem Smoke-Test gemessene Leistung eines über das Produkt gestarteten Servers weicht von der eines mit gleicher Konfiguration aus der Shell gestarteten um höchstens einen in der Spec festzulegenden Prozentsatz ab.
- **Details:** Radiance wird laut Anleitung als Container-Image oder per Quellcode-Build verteilt, nicht als eigenständiges vorgebautes Programm; die vorgebaute Variante entnimmt das Programm dem Image (Spec v1.5 §4, belegt mit 2.7.0 am 09.12.2026); der Build nimmt die GPU-Zielfamilie als Parameter (z. B. `gfx1201`). AK4 ist auf der Zielhardware nachzuweisen (DEV-004).
- **Abhängigkeiten:** ENG-014, ENG-015, SMK-001
- **Quelle:** Präzisierung (g) · https://codeberg.org/StillDeadcode/radiance

### ENG-017 — Rezepte in der Oberfläche verwalten
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS die Rezepte für Bezug, Aktualisierung und Voraussetzungen der Engines anzeigen und bearbeitbar machen, ohne dass der Benutzer Dateien von Hand ändern muss.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Rezept geöffnet wird, DANN sind Varianten, Voraussetzungen mit Mindestversionen und Hinweisen sowie die einzelnen Schritte in der Oberfläche sichtbar.
  - AK2: WENN ein Wert geändert und gespeichert wird, DANN gilt er für den nächsten Bezug bzw. die nächste Prüfung.
  - AK3: Ein mitgeliefertes Rezept dient als Vorlage: Es lässt sich duplizieren und anpassen, und ein geändertes Rezept lässt sich auf die Vorlage zurücksetzen.
  - AK4: FALLS ein Rezept nach der Bearbeitung ungültig ist, DANN wird es nicht gespeichert und die fehlerhafte Stelle benannt.
  - AK5: Vor dem Ausführen zeigt die Oberfläche die Schritte so, wie sie ausgeführt werden; ein geändertes Rezept ist als „vom Benutzer angepasst" gekennzeichnet.
  - AK6: Rezepte bleiben lesbare lokale Dateien; eine außerhalb der Oberfläche vorgenommene Änderung wird beim nächsten Öffnen übernommen.
- **Details:** Ein Rezept führt Befehle auf dem Rechner aus; AK5 sorgt dafür, dass der Benutzer sieht, was läuft.
- **Abhängigkeiten:** ENG-014, ENG-015
- **Quelle:** Präzisierung (k)

### ENG-018 — Verfügbare Version einer Engine ermitteln
- **Priorität:** MUSS  ·  **Phase:** 6  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die neueste verfügbare Version einer Engine nach den Angaben ihres Rezepts ermitteln und mit der installierten vergleichen.
- **Akzeptanzkriterien:**
  - AK1: Das Rezept nennt je Variante, wie die neueste Version zu ermitteln ist (Befehl und wie die Version aus dessen Ausgabe zu lesen ist), woher die Auskunft stammt und wo die Änderungen beschrieben sind; das Programm enthält dafür weder Adressen noch Paketnamen.
  - AK2: WENN die ermittelte Version höher ist als die installierte, DANN gilt für diese Installation ein Update als verfügbar; bei gleicher oder niedrigerer nicht.
  - AK3: FALLS der Befehl scheitert, nichts Lesbares liefert oder kein Netz besteht, DANN bleibt der letzte bekannte Stand erhalten, der Fehler ist einsehbar und nichts anderes ist beeinträchtigt.
  - AK4: FALLS das Rezept keine Angaben dazu enthält, DANN wird für diese Variante nicht gesucht und die Oberfläche sagt das.
  - AK5: Die Angaben sind wie das übrige Rezept in der Oberfläche sichtbar und änderbar (ENG-017).
- **Details:** Belegt am 09.12.2026: `https://pypi.org/pypi/vllm/json` nennt unter `info.version` die neueste Version von vLLM. Siehe Spec v1.5 §2.1.
- **Abhängigkeiten:** ENG-014, ENG-017
- **Quelle:** Präzisierung (r) · Spec v1.5

### ENG-019 — Suche nach Updates auf Wunsch und nach Zustimmung
- **Priorität:** MUSS  ·  **Phase:** 6  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS die Suche nach Engine-Updates auf Knopfdruck anbieten und DARF selbsttätig nur suchen, wenn der Benutzer dem zugestimmt hat.
- **Akzeptanzkriterien:**
  - AK1: WENN „Nach Updates suchen" gewählt wird, DANN wird für jede Installation mit Angaben nach ENG-018 gesucht und das Ergebnis angezeigt.
  - AK2: Die Oberfläche fragt genau einmal, ob selbsttätig gesucht werden darf, und nennt dabei die Stellen, die abgefragt würden. Ohne Antwort gilt Nein.
  - AK3: GEGEBEN keine Zustimmung, DANN veranlasst das Produkt ohne Knopfdruck keine Verbindung nach außen (DIST-005 AK1).
  - AK4: GEGEBEN die Zustimmung, DANN wird beim Öffnen der Oberfläche gesucht, höchstens einmal in 24 Stunden.
  - AK5: SOLANGE keine Oberfläche verbunden ist, wird nicht gesucht.
  - AK6: Die Entscheidung ist in den Einstellungen sichtbar und jederzeit umstellbar.
  - AK7: Es wird nie selbsttätig etwas installiert oder aktualisiert.
- **Abhängigkeiten:** ENG-018, DIST-005
- **Quelle:** Präzisierung (r) · Spec v1.5

### ENG-020 — Updates anzeigen
- **Priorität:** MUSS  ·  **Phase:** 6  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS je Installation installierte und verfügbare Version zeigen und auf vorliegende Updates hinweisen, ohne die Arbeit zu unterbrechen.
- **Akzeptanzkriterien:**
  - AK1: Je Installation sind installierte Version, verfügbare Version, Zeitpunkt der letzten erfolgreichen Suche und der Verweis auf die Änderungen sichtbar.
  - AK2: WENN Updates vorliegen, DANN zeigt der Reiter „Engines" deren Zahl; das Dashboard weist nur darauf hin, wenn die Engine des laufenden Servers betroffen ist.
  - AK3: Es erscheint kein Dialog, der eine Eingabe erzwingt.
  - AK4: Für eine außerhalb des Produkts installierte Engine erscheint statt „Aktualisieren" der Hinweis, dass der Benutzer sie selbst aktualisiert.
- **Abhängigkeiten:** ENG-018
- **Quelle:** Präzisierung (r) · Spec v1.5 · Bezug zur Referenz: RT-010

### ENG-021 — Vorversion behalten und zurückgehen
- **Priorität:** MUSS  ·  **Phase:** 6  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Engine aktualisiert wurde, MUSS das System die vorherige Version vorhalten und das Zurückgehen auf sie mit einer Aktion erlauben.
- **Akzeptanzkriterien:**
  - AK1: Nach einer erfolgreichen Aktualisierung ist die vorherige Version weiter vorhanden; die Oberfläche nennt ihre Versionsnummer und ihren Platzbedarf.
  - AK2: WENN „Zurück zu Version X" gewählt wird, DANN verwendet die Installation wieder diese Version; Kennung, Name und Presets der Installation bleiben.
  - AK3: Nach dem Zurückgehen greift der Abgleich des Schemas wie nach einer Aktualisierung (ENG-007).
  - AK4: Je Installation wird höchstens eine Vorversion vorgehalten; die nächste Aktualisierung löst sie ab.
  - AK5: WENN der Benutzer die Vorversion entfernt, DANN ist ihr Speicherplatz frei und die aktuelle Version unberührt.
- **Details:** Ändert die Umsetzung von ENG-008, die das alte Verzeichnis bisher nach dem Umstellen entfernt.
- **Abhängigkeiten:** ENG-008, ENG-007
- **Quelle:** abgeleitet · Bezug zur Referenz: RT-010 AK3

### ENG-022 — Bestimmte Version beziehen
- **Priorität:** SOLL  ·  **Phase:** 6  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS beim Bezug und beim Aktualisieren die Angabe einer bestimmten Version erlauben, wo das Rezept dies vorsieht.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN keine Angabe, DANN wird die neueste Version bezogen.
  - AK2: WENN eine Version angegeben ist, DANN ist nach dem Bezug genau diese installiert.
  - AK3: FALLS das Rezept keine Versionsangabe vorsieht, DANN bietet die Oberfläche die Wahl nicht an.
  - AK4: FALLS die angegebene Version nicht beziehbar ist, DANN scheitert der Bezug mit der Meldung des Rezeptschritts und die bisherige Installation bleibt nutzbar.
- **Abhängigkeiten:** ENG-014
- **Quelle:** abgeleitet

### ENG-023 — Radiance über das Produkt beziehen
- **Priorität:** MUSS  ·  **Phase:** 6  ·  **Engine-Bezug:** Radiance  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS Radiance wie vLLM zum Bezug anbieten, nach einem mitgelieferten Rezept und mit Prüfung der Voraussetzungen.
- **Akzeptanzkriterien:**
  - AK1: Im Reiter „Engines" steht Radiance mit seinen Varianten zum Bezug bereit; für den Bezug gelten ENG-014 und ENG-015.
  - AK2: WENN der Bezug abgeschlossen ist, DANN ist die Installation registriert, ihr Schema ermittelt und ein Preset damit anlegbar (ENG-012, ENG-013).
  - AK3: Der gestartete Server läuft als gewöhnlicher Prozess, nicht in einem Container (ENG-016 AK2).
  - AK4: Updates für Radiance werden wie für vLLM gesucht und eingespielt (ENG-018 bis ENG-021).
  - AK5: Jede Variante des Rezepts ist an der Anleitung von Radiance belegt; die Quelle steht im Rezept.
- **Details:** Setzt den Radiance-Adapter voraus (ENG-012, ENG-013, ENG-016, bisher begründete Lücken). Varianten laut Spec v1.5 §4: vorgebaut (Inhalt des veröffentlichten Images entnommen; ungeprüft, ob es außerhalb eines Containers läuft) und aus dem Quellcode für die GPU-Familie.
- **Abhängigkeiten:** ENG-012, ENG-013, ENG-014, ENG-015, ENG-016
- **Quelle:** Präzisierung (q), (g) · Spec v1.5

### ENG-024 — Aktualisieren aus dem laufenden Betrieb
- **Priorität:** SOLL  ·  **Phase:** 6  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Aktualisierung gewählt wird, während ein Server dieser Installation läuft, MUSS die Oberfläche anbieten, den Server zu beenden und danach zu aktualisieren, und nach dem Umstellen die Folgen zeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN das Angebot angenommen wird, DANN wird der Server gemäß PROC-002 beendet und erst danach aktualisiert; ohne Annahme geschieht nichts.
  - AK2: WENN die Aktualisierung abgeschlossen ist, DANN zeigt die Oberfläche die Änderungen am Schema, die davon betroffenen Presets (FLAG-009) und bietet den Smoke-Test an.
  - AK3: Der Server wird nach der Aktualisierung nicht von selbst wieder gestartet.
- **Abhängigkeiten:** ENG-008, PROC-002, FLAG-009
- **Quelle:** abgeleitet

## Prozesssteuerung

### PROC-001 — Server starten
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN der Benutzer „Starten" wählt, MUSS das System die Engine mit genau den eingestellten Parametern in einem Pseudo-Terminal und in einer eigenen Prozessgruppe starten.
- **Akzeptanzkriterien:**
  - AK1: Die Argumentliste und die Umgebung des Prozesses entsprechen exakt der Befehlsvorschau (FLAG-006).
  - AK2: Argumente werden einzeln übergeben und nicht von einer Shell interpretiert; Werte mit Leer- oder Sonderzeichen kommen unverändert an.
  - AK3: GEGEBEN ein Server im Zustand „startet", WENN erneut „Starten" ausgelöst wird, DANN entsteht kein zweiter Prozess.
  - AK4: FALLS das Programm nicht gestartet werden kann, DANN nennt die Oberfläche die Ursache des Betriebssystems.
- **Details:** Bezug zur Referenz: LOAD-001, SRV-001.
- **Quelle:** CLAUDE.md · Spec FR-06, §6.1

### PROC-002 — Server beenden
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN der Benutzer „Stopp" wählt, MUSS das System die Engine samt aller von ihr gestarteten Kindprozesse beenden.
- **Akzeptanzkriterien:**
  - AK1: WENN gestoppt wird, DANN erhält die gesamte Prozessgruppe ein reguläres Beendigungssignal (`SIGTERM`).
  - AK2: FALLS nach 10 s noch ein Prozess der Gruppe läuft, DANN erhält die Gruppe das Zwangssignal (`SIGKILL`); die Frist ist einstellbar und der Zustand zeigt die Eskalation an.
  - AK3: WENN das Beenden abgeschlossen ist, DANN existiert kein Prozess der Gruppe mehr, der Port ist frei und der von der Engine belegte GPU-Speicher ist freigegeben.
  - AK4: Der Test verwendet die simulierte Engine mit echten Kindprozessen.
  - AK5: Der Vorgabewert der Frist stammt aus dem Adapter und ist nicht kürzer als die Zeit, die die Engine selbst für ein geordnetes Beenden einräumt.
- **Details:** Bezug zur Referenz: LOAD-004. Radiance räumt laut Anleitung standardmäßig 30 s ein (`drain-timeout`); eine feste Frist von 10 s würde dort laufende Anfragen abschneiden.
- **Quelle:** CLAUDE.md · Spec FR-06, §6.1

### PROC-003 — Zustandsmodell
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS den Server als Zustandsmaschine mit festgelegten Zuständen und Übergängen führen und den Zustand in der Oberfläche anzeigen.
- **Akzeptanzkriterien:**
  - AK1: Die Zustände sind: untätig, prüft, lädt herunter (mit Fortschritt und Datei), startet (mit Stufe), bereit (mit Prozess-ID, Adresse, Startzeit), wird beendet (mit Eskalationskennzeichen), abgestürzt (mit Exit-Code, Signal, letzter Fehlermeldung).
  - AK2: Der Übergang von „startet" zu „bereit" erfolgt ausschließlich nach einer erfolgreichen Antwort (HTTP 200) des Bereitschafts-Endpunkts der Engine, nie aufgrund von Logzeilen.
  - AK3: Jeder nicht erlaubte Übergang wird abgewiesen und verändert den Zustand nicht.
  - AK4: Ein Test deckt die vollständige Matrix aller Kombinationen aus Zustand und Ereignis ab.
  - AK5: Es gibt zu jedem Zeitpunkt höchstens einen Server; ein weiterer Start wird abgewiesen, solange der Zustand nicht „untätig" oder „abgestürzt" ist.
- **Details:** Bereitschafts-Endpunkt bei vLLM: `/health`; je Engine im Adapter festgelegt (ENG-004). Radiance nennt ebenfalls `/health`; ob es vor Abschluss des Ladens bereits 200 liefert, ist an der Installation zu prüfen, sonst ist dort ein anderer Endpunkt (z. B. `/v1/models`) zu verwenden.
- **Quelle:** Spec §3.4, FR-06, §6.1

### PROC-004 — Mehrere Server gleichzeitig
- **Priorität:** KANN  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** zurückgestellt
- **Anforderung:** Das System MUSS mehrere Server gleichzeitig starten und unabhängig voneinander verwalten können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein laufender Server, WENN ein zweites Preset mit anderem Port gestartet wird, DANN laufen beide und sind einzeln beendbar.
  - AK2: Zustand, Terminalausgabe und Telemetrie-Zuordnung jedes Servers sind getrennt einsehbar.
  - AK3: Absturz oder Stopp eines Servers beeinflusst die anderen nicht.
- **Details:** Zurückgestellt: Mehrere Server sind laut Präzisierung (h) vorerst nicht vorgesehen; im MVP gilt PROC-003 AK5. Der Hintergrunddienst (PROC-012) soll eine spätere Erweiterung nicht verbauen. Bezug zur Referenz: LOAD-003.
- **Quelle:** CLAUDE.md (abgeleitet)

### PROC-005 — Absturz erkennen
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS die Engine endet, ohne dass der Benutzer sie gestoppt hat, MUSS das System den Zustand „abgestürzt" mit Ursache anzeigen und die Ausgabe erhalten.
- **Akzeptanzkriterien:**
  - AK1: WENN der Prozess unerwartet endet, DANN zeigt der Zustand Exit-Code bzw. Signal und die letzte Fehlermeldung aus der Ausgabe.
  - AK2: Die bisherige Terminalausgabe bleibt einsehbar und das Produkt bedienbar.
  - AK3: WENN die Engine während „startet" endet, DANN wird nicht weiter auf Bereitschaft gewartet.
- **Quelle:** Spec §3.4, §6.1

### PROC-006 — Neustart
- **Priorität:** SOLL  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS einen Server mit den aktuell eingestellten Parametern neu starten können.
- **Akzeptanzkriterien:**
  - AK1: WENN Parameter eines laufenden Servers geändert wurden, DANN weist die Oberfläche darauf hin, dass sie erst nach Neustart gelten.
  - AK2: WENN „Neu starten" gewählt wird, DANN wird gemäß PROC-002 beendet und danach gemäß PROC-001 gestartet.
- **Details:** Bezug zur Referenz: LOAD-005.
- **Quelle:** CLAUDE.md (abgeleitet)

### PROC-007 — Prüfung vor dem Start
- **Priorität:** SOLL  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN gestartet werden soll, MUSS das System zuvor prüfen, ob der eingestellte Port frei ist und angegebene Pfade existieren.
- **Akzeptanzkriterien:**
  - AK1: SOLANGE die Prüfung läuft, ist der Zustand „prüft".
  - AK2: FALLS der Port belegt ist, DANN wird nicht gestartet und der belegende Prozess genannt, soweit ermittelbar.
  - AK3: FALLS ein Pfad nicht existiert, DANN wird vor dem Start gewarnt.
  - AK4: WO die Engine eine eigene Prüfung der Konfiguration anbietet, wird diese vor dem Start ausgeführt und ihr Ergebnis angezeigt.
- **Details:** Radiance: `radiance --config <datei> --check`.
- **Quelle:** Spec §3.4 (Zustand „Inspecting") (abgeleitet)

### PROC-008 — Keine verwaisten Engine-Prozesse
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS sicherstellen, dass kein von ihm gestarteter Engine-Prozess weiterläuft, ohne von ihm verwaltet zu werden.
- **Akzeptanzkriterien:**
  - AK1: FALLS der Hintergrunddienst (PROC-012) abstürzt oder zwangsweise beendet wird, DANN sind kurz darauf alle Prozesse der Engine beendet und ihr GPU-Speicher ist frei.
  - AK2: FALLS nur die Oberfläche abstürzt oder zwangsweise beendet wird, DANN läuft der Server unter dem Hintergrunddienst weiter und ist nach PROC-011 wieder erreichbar; er gilt nicht als verwaist.
  - AK3: SOLANGE der Hintergrunddienst läuft, beendet der Schutzmechanismus keine Engine, auch wenn einzelne interne Threads des Dienstes enden.
  - AK4: Die Tests beenden Dienst und Oberfläche jeweils einzeln zwangsweise, während die simulierte Engine mit Kindprozessen läuft.
- **Details:** Ersetzt die Regel aus Spec FR-06, nach der ein Absturz der Oberfläche die Engine beenden soll; das widerspräche Präzisierung (i). Siehe „Abweichungen" Nr. 4.
- **Quelle:** Spec §1.2 Kernziel 4 · Präzisierung (i)

### PROC-009 — Adresse des Servers
- **Priorität:** SOLL  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE ein Server bereit ist, MUSS die Oberfläche die Adresse seiner API anzeigen und kopierbar machen.
- **Akzeptanzkriterien:**
  - AK1: Die Adresse ist aus den wirksamen Werten für Host und Port gebildet.
  - AK2: Das Produkt stellt selbst keine Inferenz-API bereit; die API ist die der Engine. Der Modell-Endpunkt (GW-001) leitet Anfragen nur unverändert an sie durch.
- **Details:** Bezug zur Referenz: SRV-006.
- **Quelle:** Spec §3.4 (`endpoint_url`)

### PROC-010 — Fortschritt beim Herunterladen
- **Priorität:** SOLL  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE die Engine vor dem Start ein Modell herunterlädt, MUSS das System den Zustand „lädt herunter" mit Fortschritt anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Engine Download-Fortschritt ausgibt, DANN zeigt der Zustand Prozentwert und aktuelle Datei, soweit erkennbar.
  - AK2: FALLS der Fortschritt nicht erkennbar ist, DANN bleibt der Zustand „startet" und die Terminalausgabe zeigt den Verlauf.
- **Details:** Modelle lädt das Produkt nie selbst herunter; das ist Sache der Engine.
- **Quelle:** Spec §3.4

### PROC-011 — Oberfläche wieder mit dem laufenden Server verbinden
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN die Oberfläche geöffnet wird, während ein Server läuft, MUSS sie sich mit genau dieser Instanz verbinden und deren aktuellen Stand zeigen.
- **Akzeptanzkriterien:**
  - AK1: Nach dem Öffnen zeigt die Oberfläche denselben Server mit unveränderter Prozess-ID und Startzeit; es wird kein Prozess neu gestartet.
  - AK2: Zustand, verwendetes Preset mit allen Parametern, Befehlsvorschau und Adresse entsprechen dem laufenden Server.
  - AK3: Die Terminalausgabe zeigt den während der Abwesenheit aufgelaufenen Verlauf im Umfang des Ringspeichers (RES-001) und läuft danach live weiter.
  - AK4: Stoppen, Neustarten und Smoke-Test wirken auf den laufenden Server.
  - AK5: FALLS der Server während der Abwesenheit abgestürzt ist, DANN zeigt die Oberfläche beim Öffnen den Zustand „abgestürzt" mit Ursache und der letzten Ausgabe.
  - AK6: WENN die Oberfläche ein zweites Mal gestartet wird, DANN entsteht keine zweite Verwaltung desselben Servers; das bestehende Fenster kommt nach vorn.
- **Abhängigkeiten:** PROC-012
- **Quelle:** Präzisierung (i)

### PROC-012 — Hintergrunddienst als Eigentümer des Servers
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS den Engine-Prozess in einem von der Oberfläche unabhängigen Hintergrunddienst starten, überwachen und dessen Ausgabe puffern.
- **Akzeptanzkriterien:**
  - AK1: Der Hintergrunddienst startet selbsttätig, wenn die Oberfläche ihn braucht; der Benutzer richtet nichts ein.
  - AK2: Pseudo-Terminal, Zustandsmaschine, Ringspeicher der Ausgabe und Sitzungsprotokoll gehören dem Dienst und bestehen fort, wenn die Oberfläche endet.
  - AK3: WENN kein Server läuft und keine Oberfläche verbunden ist, DANN beendet sich der Dienst von selbst, außer der Modell-Endpunkt ist eingeschaltet (GW-010).
  - AK4: Oberfläche und Dienst sprechen über einen lokalen Kanal, der nur dem angemeldeten Benutzer zugänglich ist; es wird kein Netzwerkport geöffnet (DIST-005).
  - AK5: Es läuft höchstens ein Dienst je Benutzer; ein zweiter Startversuch verbindet sich mit dem bestehenden.
  - AK6: FALLS Oberfläche und Dienst unterschiedliche Versionen haben, DANN wird das erkannt und dem Benutzer gemeldet, statt fehlerhaft zu arbeiten.
  - AK7: FALLS sich der Dienst nach AK3 beendet, während der Zustand „abgestürzt" ist, DANN sichert er Zustand und letzte Ausgabe lokal, und der nächste Dienst zeigt sie, bis der Benutzer den Absturz zur Kenntnis nimmt (PROC-011/AK5).
- **Details:** Folge von Präzisierung (i): Ein Server kann die Oberfläche nur überleben, wenn ihm ein anderer Prozess das Terminal offen hält und ihn überwacht. AK7 löst den Widerspruch zwischen AK3 (Dienst endet ohne Server und Oberfläche) und PROC-011/AK5 (Absturz beim Wiederöffnen sichtbar); ergänzt am 04.12.2026 (abgeleitet). Im Entwicklungsmodus übernimmt der Entwicklungsserver diese Rolle; das Schließen des Browser-Tabs entspricht dem Schließen der Oberfläche. Vorbild in der Referenz: APP-023, SRV-040.
- **Quelle:** Präzisierung (i) (abgeleitet)

### PROC-013 — Schließen der Oberfläche bei laufendem Server
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN die Oberfläche geschlossen wird, während ein Server läuft, MUSS sie den Benutzer warnen und den Server auf Wunsch weiterlaufen lassen.
- **Akzeptanzkriterien:**
  - AK1: Die Warnung nennt den laufenden Server und bietet „Server weiterlaufen lassen", „Server beenden" und „Abbrechen".
  - AK2: WENN „weiterlaufen lassen" gewählt wird, DANN endet der Prozess der Oberfläche vollständig und gibt seinen Speicher frei; der Server läuft unverändert weiter.
  - AK3: WENN „beenden" gewählt wird, DANN gilt PROC-002, bevor die Oberfläche endet.
  - AK4: GEGEBEN kein laufender Server, DANN schließt die Oberfläche ohne Warnung.
- **Abhängigkeiten:** PROC-011, PROC-012
- **Quelle:** Präzisierung (i)

## Parameter-Oberfläche

### FLAG-001 — Alle Flags in der Oberfläche einstellbar
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS jedes Flag der gewählten Engine-Installation als Bedienelement anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN das Schema n Flags enthält, DANN sind n Flags in der Oberfläche auffindbar.
  - AK2: Kein Flag muss als Text eingetippt werden, um es zu setzen.
  - AK3: Kein Flag ist dauerhaft verborgen; ausgeblendete Flags sind über Umschalter und Suche erreichbar.
- **Details:** Deckt die Lade- und Serverparameter der Referenz ab (`19-zielabgleich.md`).
- **Abhängigkeiten:** ENG-003
- **Quelle:** CLAUDE.md · REQUEST · Spec FR-04, §1.2 Kernziel 2

### FLAG-002 — Typgerechte Bedienelemente
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS je Flag ein zu dessen Werttyp passendes Bedienelement mit Prüfung der Eingabe verwenden.
- **Akzeptanzkriterien:**
  - AK1: Wahrheitswerte erscheinen als Schalter, Auswahltypen als Auswahlliste, Ganz- und Gleitkommazahlen als Zahlenfeld, Textlisten als Listeneditor, JSON-Objekte als geprüftes Textfeld.
  - AK2: FALLS eine Eingabe nicht zum Typ passt, DANN ist sie als fehlerhaft markiert und wird nicht in den Befehl übernommen.
  - AK3: Jedes Bedienelement hat eine Schaltfläche „auf Standard zurücksetzen".
- **Quelle:** CLAUDE.md · Spec FR-04, §3.2

### FLAG-003 — Suche und Filter
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS alle Flags über eine globale Suche und einen Filter auf geänderte Werte eingrenzbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Suchbegriff eingegeben wird, DANN bleiben nur Flags sichtbar, deren Name, Alias oder Beschreibung ihn enthält.
  - AK2: GEGEBEN ein Schema mit mehr als 100 Flags, DANN ist das Ergebnis jeder Eingabeänderung in unter 16 ms berechnet.
  - AK3: WENN „nur geänderte Werte" aktiv ist, DANN sind ausschließlich Flags sichtbar, deren Wert vom Standard der Engine abweicht.
  - AK4: Die Suche findet auch Flags, die durch FLAG-013 ausgeblendet sind.
- **Quelle:** CLAUDE.md · Spec FR-04

### FLAG-004 — Beschreibung und Standardwert
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS zu jedem Flag dessen Namen auf der Kommandozeile, den unveränderten Hilfetext der Engine und den Standardwert anzeigen.
- **Akzeptanzkriterien:**
  - AK1: Der angezeigte Hilfetext entspricht wörtlich dem der installierten Engine-Version.
  - AK2: Der exakte Flag-Name ist sichtbar und kopierbar.
  - AK3: Als veraltet gekennzeichnete Flags sind als solche markiert.
- **Quelle:** CLAUDE.md · Spec FR-04, §3.2

### FLAG-005 — Nur gesetzte Flags werden übergeben
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS nur vom Benutzer gesetzte Flags in den Befehl aufnehmen, sodass für alle anderen der Standard der Engine gilt.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN kein gesetztes Flag, DANN besteht der Befehl nur aus Startbefehl und Modell.
  - AK2: WENN ein Flag gesetzt ist, DANN ist es als geändert markiert.
  - AK3: WENN ein Flag zurückgesetzt wird, DANN erscheint es nicht mehr im Befehl.
- **Quelle:** Spec §3.3 · abgeleitet

### FLAG-006 — Vorschau des Befehls
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS dauerhaft den exakt auszuführenden Befehl einschließlich Umgebungsvariablen anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Bedienelement oder eine Umgebungsvariable geändert wird, DANN ist die Vorschau ohne weitere Aktion aktualisiert.
  - AK2: Die Vorschau ist deterministisch: Gleiche Einstellungen ergeben dieselbe Zeichenkette mit derselben Reihenfolge.
  - AK3: Die Vorschau ist nach POSIX-Regeln korrekt maskiert; in eine Shell kopiert startet sie die Engine mit denselben Parametern.
  - AK4: WO die Engine per Konfigurationsdatei gesteuert wird (ENG-012), zeigt die Vorschau den Startbefehl und den vollständigen Inhalt der erzeugten Datei.
- **Abhängigkeiten:** FLAG-011, ENG-012
- **Quelle:** Spec FR-05

### FLAG-007 — Modellangabe
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS das Modell als lokalen Pfad per Auswahl oder als freien Bezeichner angeben lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Pfad gewählt wird, DANN wird er so übergeben, wie es der Adapter vorsieht.
  - AK2: WENN ein Bezeichner eingegeben wird, DANN wird er unverändert übergeben.
  - AK3: Modelle aus dem lokalen Cache sind direkt wählbar (MDL-001).
- **Quelle:** Spec §3.3 (`model_ref`)

### FLAG-008 — Freitext-Argumente
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Argumente, die es keinem Flag des Schemas zuordnen kann, verlustfrei als Freitext-Argumente führen und unverändert an den Befehl anhängen.
- **Akzeptanzkriterien:**
  - AK1: Freitext-Argumente erscheinen in Vorschau und Prozessargumenten nach den Flags aus den Bedienelementen.
  - AK2: Freitext-Argumente sind in der Oberfläche farblich von bekannten Flags unterschieden.
  - AK3: FALLS ein Freitext-Argument ein auch per Bedienelement gesetztes Flag wiederholt, DANN weist die Oberfläche darauf hin.
- **Quelle:** Spec §3.3 (`raw_extra_args`), FR-05

### FLAG-009 — Presets gegen das aktuelle Schema prüfen
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Preset geladen wird, MUSS das System es gegen das aktuelle Schema der Engine prüfen und Abweichungen dem Benutzer zur Entscheidung vorlegen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Preset mit einem im Schema nicht mehr vorhandenen Flag, WENN es geladen wird, DANN erscheint ein Hinweis mit der Liste der entfernten und der im Typ geänderten Flags.
  - AK2: Je betroffenem Flag stehen mit einem Klick „Entfernen" und „In Freitext-Argumente verschieben" zur Wahl.
  - AK3: Ohne Entscheidung des Benutzers geht kein Wert verloren und es wird nichts stillschweigend geändert.
  - AK4: Das Laden eines solchen Presets führt nie zu einem Absturz und nie zu einem Start mit unbemerkt verändertem Befehl.
  - AK5: Tests decken entfernte, umbenannte und typgeänderte Flags ab.
- **Quelle:** Spec FR-07, §6.1

### FLAG-010 — Befehl bearbeiten (Abgleich in beide Richtungen)
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS das direkte Bearbeiten des Befehls erlauben und Änderungen in die Bedienelemente übernehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN im Befehl ein dem Schema bekanntes Flag eingefügt wird, DANN zeigt dessen Bedienelement den Wert.
  - AK2: WENN ein dem Schema unbekanntes Flag eingefügt wird, DANN wird es verlustfrei in die Freitext-Argumente übernommen (FLAG-008).
  - AK3: FALLS die Zeile syntaktisch ungültig ist (z. B. offenes Anführungszeichen), DANN bleiben alle bisherigen Werte unverändert und eine Meldung nennt die Position des Fehlers.
  - AK4: Für jedes gültige Preset gilt: Der aus ihm erzeugte Befehl ergibt, wieder eingelesen, dasselbe Preset. Ein eigenschaftsbasierter Test mit generierten Presets weist das nach.
  - AK5: WO die Engine per Konfigurationsdatei gesteuert wird (ENG-012), gelten AK1, AK3 und AK4 für den Text der Konfigurationsdatei statt für die Shell-Zeile; die Position eines Fehlers ist die Zeile. Anstelle von AK2: Ein dem Schema unbekannter Schlüssel wird mit seiner Zeile abgewiesen, und alle bisherigen Werte bleiben unverändert, weil eine Konfigurationsdatei keine Stelle für Freitext hat.
- **Quelle:** Spec FR-05, §6.1 · AK5 abgeleitet

### FLAG-011 — Geheime Werte
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS geheime Flag-Werte und Umgebungsvariablen in Oberfläche, Befehlsvorschau und Protokollen maskieren.
- **Akzeptanzkriterien:**
  - AK1: Ein geheimer Wert erscheint in der Vorschau maskiert und wird nur auf ausdrückliche Aktion angezeigt.
  - AK2: WENN der Befehl kopiert wird, DANN enthält die Kopie den geheimen Wert nur nach ausdrücklicher Bestätigung.
  - AK3: Gespeicherte Sitzungsprotokolle und Preset-Dateien enthalten keinen geheimen Wert im Klartext.
- **Details:** Bezug zur Referenz: NFR-011.
- **Abhängigkeiten:** MDL-002
- **Quelle:** Spec FR-09

### FLAG-012 — Kuratierte Gruppierung
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Flags anhand einer lokalen, versionierbaren Zuordnungsdatei in Kategorien einordnen, innerhalb der Kategorie nach Priorität sortieren und nicht zugeordnete Flags als neu kennzeichnen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Zuordnungsdatei ein Flag nennt, DANN erscheint es in der genannten Kategorie an der durch die Priorität bestimmten Stelle.
  - AK2: WENN ein Flag des Schemas in der Datei fehlt, DANN erscheint es in „Nicht zugeordnet" mit der Kennzeichnung „NEU".
  - AK3: Die Datei beeinflusst nur Darstellung und Reihenfolge; sie kann kein Flag verbergen, umbenennen oder dessen Typ ändern.
  - AK4: FALLS die Datei fehlt, fehlerhaft ist oder Flags nennt, die das Schema nicht kennt, DANN bleibt jedes Flag des Schemas bedienbar.
  - AK5: Die Datei ist ohne Neubau des Produkts änderbar.
- **Details:** Kategorien der Spec: Wesentliches; Speicher und KV-Cache; Quantisierung und Genauigkeit; Parallelität und Hardware; Leistung und Batching; API und Fähigkeiten; Protokollierung und Fehlersuche; Nicht zugeordnet. Siehe „Abweichungen" Nr. 2.
- **Quelle:** Spec FR-04, §3.2

### FLAG-013 — Gestufte Anzeige
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS beim Öffnen der Konfiguration nur die wichtigsten Kategorien und Basis-Flags aufgeklappt zeigen und die übrigen über einen Umschalter einblenden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Schema mit mehr als 100 Flags, WENN die Konfiguration geöffnet wird, DANN sind nur die als wesentlich eingestuften Flags ohne weitere Aktion sichtbar.
  - AK2: WENN der Experten-Umschalter aktiviert wird, DANN sind alle Flags sichtbar; die Stellung bleibt über Sitzungen erhalten.
  - AK3: Ein gesetztes Flag ist unabhängig von seiner Einstufung sichtbar.
- **Quelle:** Spec FR-04 · REQUEST

## Presets

### CMD-001 — Preset speichern
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS die aktuellen Einstellungen als benanntes Preset speichern.
- **Akzeptanzkriterien:**
  - AK1: Ein Preset enthält Engine-Installation, Modellangabe, alle gesetzten Flags, Umgebungsvariablen, Freitext-Argumente, den Stand des Schemas beim Speichern und den Änderungszeitpunkt.
  - AK2: WENN ein gespeichertes Preset bei unveränderter Engine geladen wird, DANN ist der Befehl identisch zu dem beim Speichern.
  - AK3: Nicht gesetzte Flags werden nicht gespeichert.
- **Details:** Ein Preset enthält die Startparameter der Engine; es entspricht in der Referenz eher MOD-020 als PRE-001.
- **Quelle:** CLAUDE.md · Spec FR-07, §3.3

### CMD-002 — Presets je Modell
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Presets ihrem Modell zuordnen und mehrere Presets je Modell erlauben.
- **Akzeptanzkriterien:**
  - AK1: Die Presetliste ist nach Modell gruppiert.
  - AK2: WENN ein Modell gewählt wird, DANN werden dessen Presets angeboten.
- **Quelle:** CLAUDE.md · Spec FR-07

### CMD-003 — Preset anwenden und starten
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Preset gewählt wird, MUSS die Oberfläche alle Bedienelemente auf dessen Werte setzen und den Start mit einer einzigen Aktion erlauben.
- **Akzeptanzkriterien:**
  - AK1: Bedienelemente und Vorschau zeigen die Werte des Presets.
  - AK2: WENN in der Presetliste „Starten" gewählt wird und keine Abweichung nach FLAG-009 vorliegt, DANN startet der Server ohne weiteren Dialog.
- **Quelle:** CLAUDE.md · Spec FR-07

### CMD-004 — Presets verwalten
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS Presets anlegen, umbenennen, duplizieren, überschreiben und nach Bestätigung löschen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein gewähltes Preset geändert, aber nicht gespeichert ist, DANN ist es als ungespeichert markiert und die Änderung lässt sich speichern oder verwerfen.
  - AK2: WENN ein Preset dupliziert wird, DANN wirkt eine Änderung an der Kopie nicht auf das Original.
- **Quelle:** Spec §7 Phase 2 (Preset-CRUD)

### CMD-005 — Presets als lokale Textdateien
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS jedes Preset als eigene, menschenlesbare Datei im Konfigurationsverzeichnis des Benutzers speichern.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Preset gespeichert wird, DANN liegt eine Textdatei vor, deren Inhalt ohne das Produkt verständlich ist.
  - AK2: Unverändertes erneutes Speichern ändert die Datei nicht (stabile Reihenfolge der Schlüssel), sodass die Dateien unter Versionskontrolle sinnvoll vergleichbar sind.
  - AK3: WENN eine Preset-Datei außerhalb des Produkts geändert oder hinzugefügt wird, DANN übernimmt das Produkt sie beim nächsten Laden.
  - AK4: Die Datei enthält keine geheimen Werte.
- **Details:** Ort laut Spec: `$XDG_CONFIG_HOME/infvr/`, Format TOML oder JSON. Bezug zur Referenz: APP-024, PRE-004.
- **Quelle:** Spec §2.1 · CLAUDE.md

### CMD-006 — Export als eigenständig lauffähiges Artefakt
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS ein Preset wahlweise als ausführbares Shell-Skript oder als systemd-Benutzerdienst exportieren, die ohne das Produkt lauffähig sind.
- **Akzeptanzkriterien:**
  - AK1: WENN das exportierte Skript auf demselben Rechner ausgeführt wird, DANN startet die Engine mit denselben Parametern und Umgebungsvariablen wie aus dem Produkt.
  - AK2: WENN die exportierte Dienstdatei installiert und gestartet wird, DANN läuft die Engine als Benutzerdienst.
  - AK3: Der Export enthält keinen geheimen Wert; an dessen Stelle steht ein Verweis, den der Benutzer selbst füllt, und der Export weist darauf hin.
- **Details:** AK3 ist abgeleitet, siehe „Abweichungen" Nr. 3.
- **Quelle:** Spec FR-07

### CMD-007 — Export als Konfigurationsdatei der Engine
- **Priorität:** KANN  ·  **Phase:** 3  ·  **Engine-Bezug:** vLLM  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS ein Preset als Konfigurationsdatei der Engine exportieren können, wo die Engine eine solche unterstützt.
- **Akzeptanzkriterien:**
  - AK1: WENN die Engine mit der exportierten Datei gestartet wird, DANN gelten dieselben Parameter wie beim Start aus dem Preset.
- **Details:** vLLM liest `--config <datei.yaml>` mit den Langnamen der Flags. Nicht in der Spec.
- **Quelle:** abgeleitet · https://docs.vllm.ai/en/latest/configuration/serve_args/

### CMD-008 — Standard-Preset je Modell
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS je Katalogeintrag ein Preset als Standard markieren lassen, mit dem das Modell gestartet wird, wenn kein Preset ausdrücklich gewählt ist.
- **Akzeptanzkriterien:**
  - AK1: Je Katalogeintrag ist höchstens ein Preset als Standard markiert; das Markieren eines anderen hebt die bisherige Markierung auf.
  - AK2: Das Standard-Preset ist in Presetliste und Katalog gekennzeichnet.
  - AK3: WENN im Katalog „Starten" gewählt wird, DANN startet das Standard-Preset des Eintrags; hat der Eintrag keines, wird eines verlangt.
  - AK4: WENN das Standard-Preset gelöscht wird, DANN hat der Eintrag keines mehr und der Benutzer wird vorher darauf hingewiesen.
  - AK5: Die Markierung steht in der Preset-Datei und bleibt beim Kopieren der Datei erhalten.
- **Abhängigkeiten:** CMD-002, MDL-012
- **Quelle:** Präzisierung (s) · Spec v1.6

## Terminalausgabe

### TERM-001 — Ausgabe live anzeigen
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE ein Server läuft, MUSS die Oberfläche die Ausgabe seines Pseudo-Terminals fortlaufend anzeigen.
- **Akzeptanzkriterien:**
  - AK1: Neue Ausgabe erreicht die Oberfläche gebündelt in Abständen von höchstens 50 ms.
  - AK2: Die Reihenfolge der Ausgabe bleibt erhalten.
  - AK3: WENN der Prozess endet, DANN bleibt die Ausgabe einsehbar.
  - AK4: SOLANGE keine Oberfläche verbunden ist, wird die Ausgabe weiter gepuffert und, falls aktiviert, protokolliert (PROC-012, TERM-005).
- **Details:** Bezug zur Referenz: SRV-050.
- **Quelle:** CLAUDE.md · Spec FR-06, NFR-02

### TERM-002 — Terminaltreue Darstellung
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS Farbcodes und zeilenüberschreibende Ausgaben so darstellen wie ein Terminal.
- **Akzeptanzkriterien:**
  - AK1: Die Engine erkennt ihre Ausgabe als Terminal und gibt Farben und Fortschrittsbalken aus.
  - AK2: WENN die Engine einen Fortschrittsbalken ausgibt, der dieselbe Zeile per Wagenrücklauf überschreibt, DANN zeigt die Oberfläche eine sich aktualisierende Zeile.
  - AK3: ANSI-Farbcodes werden als Farbe dargestellt, nicht als Steuerzeichen.
- **Quelle:** Spec FR-06

### TERM-003 — Verlauf, Suche, Kopieren
- **Priorität:** SOLL  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS in der Ausgabe zurückscrollen, suchen und Text kopieren lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Benutzer zurückscrollt, DANN hält die Ansicht ihre Position, auch wenn neue Ausgabe eintrifft; ein Befehl springt ans Ende.
  - AK2: WENN ein Begriff gesucht wird, DANN werden alle Treffer im vorgehaltenen Verlauf hervorgehoben.
  - AK3: Die Ansicht rendert nur den sichtbaren Ausschnitt.
- **Quelle:** Spec NFR-02 · abgeleitet

### TERM-004 — Ausgabe je Server
- **Priorität:** KANN  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** zurückgestellt
- **Anforderung:** WO mehrere Server laufen, MUSS die Oberfläche die Ausgabe jedes Servers getrennt führen.
- **Akzeptanzkriterien:**
  - AK1: WENN zwischen Servern gewechselt wird, DANN zeigt die Ansicht nur die Ausgabe des gewählten.
- **Abhängigkeiten:** PROC-004
- **Quelle:** abgeleitet

### TERM-005 — Sitzungsprotokolle
- **Priorität:** SOLL  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO die Einstellung aktiv ist, MUSS das System die vollständige Ausgabe einer Sitzung rotierend in lokale Dateien schreiben.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Sitzung endet, DANN liegt ihre vollständige Ausgabe als Datei vor, auch wenn der Verlauf im Speicher bereits Zeilen verworfen hat.
  - AK2: Ältere Protokolle werden nach einer einstellbaren Grenze entfernt (RES-006).
  - AK3: Geheime Werte sind maskiert (FLAG-011).
- **Details:** Ort laut Spec: `$XDG_STATE_HOME/infvr/logs/`. Bezug zur Referenz: SRV-051.
- **Quelle:** Spec NFR-01

## Ressourcen, Telemetrie, Fehlertoleranz

### RES-001 — Begrenzter Speicherbedarf
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS den Speicherbedarf des Ausgabeverlaufs unabhängig von Laufzeit und Ausgabemenge der Engine begrenzen, damit lange Sitzungen den Arbeitsspeicher nicht füllen.
- **Akzeptanzkriterien:**
  - AK1: Der im Speicher gehaltene Ausgabeverlauf ist ein Ringspeicher mit standardmäßig 5 000 Zeilen; ältere Zeilen werden verworfen. Die Zeilenzahl ist einstellbar (RES-006).
  - AK2: Bei der Standardeinstellung wächst der Speicherbedarf von Oberfläche und Hintergrunddienst zusammen (PSS) durch die Ausgabe der Engine um höchstens 80 MB über den Grundbedarf, gleich wie viel die Engine ausgibt. Für den Grundbedarf selbst (Fenster, Web-Ansicht, Dienst) gilt kein fester Grenzwert.
  - AK3: GEGEBEN eine Engine, die über Stunden fortlaufend ausgibt, DANN wächst der Speicherbedarf nach dem Füllen des Ringspeichers nicht weiter.
  - AK4: SOLANGE die Oberfläche geschlossen ist, hängt der Speicherbedarf des Hintergrunddienstes über seinen Grundbedarf hinaus nur von der eingestellten Zeilenzahl ab.
  - AK5: AK2 gilt für die Standardeinstellungen; erhöht der Benutzer die Grenzen, zeigt die Oberfläche den dadurch zu erwartenden Speicherbedarf (RES-006).
- **Details:** Die Grenze wird dem Benutzer nicht als Megabyte-Wert, sondern als Zeilenzahl angeboten. Die Standardwerte entsprechen etwa 5 MB für den Ringspeicher im Dienst (Spec NFR-01). Klarstellung des Auftraggebers am 05.12.2026: Die Begrenzung betrifft den Ausgabeverlauf wie bei LM Studio, nicht den Umfang der Anwendung; diese darf schwerer sein. Die frühere Fassung von AK2 (Oberfläche und Dienst zusammen unter 150 MB RSS) entfällt; gemessen lag der Grundbedarf mit WebKitGTK bei etwa 200 MB PSS. Die Schranke von 80 MB ist abgeleitet und gemessen (Xvfb, 05.12.2026): Ausgabefluten von je 200 000 Zeilen vergrößern den Bedarf um 40 bis 65 MB (Dienst etwa 10 MB, Web-Ansicht 30 bis 55 MB einschließlich Schwankung der Speicherbereinigung). Voraussetzung ist, dass die Anwendungshülle eine Flut gebündelt und auf das Ende gekappt an die Web-Ansicht gibt und danach den vollständigen Stand nachreicht; ungebündelt wuchs die Web-Ansicht mit jeder Flut weiter. PSS statt RSS, weil die RSS-Summe mehrerer Prozesse gemeinsam genutzte Bibliotheken mehrfach zählt.
- **Quelle:** CLAUDE.md · Spec NFR-01 · Präzisierung (i), (l)

### RES-002 — Nicht blockierende Oberfläche
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Prozessüberwachung, Ein-/Ausgabe, Schema-Ermittlung und Telemetrie nebenläufig zur Oberfläche ausführen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Engine, die mehr als 10 000 Zeilen pro Sekunde ausgibt, DANN bleibt die Oberfläche bedienbar.
  - AK2: FALLS die Oberfläche die Ausgabe nicht schnell genug abnimmt, DANN wird die Weitergabe gedrosselt, ohne dass der Speicher über RES-001 hinaus wächst und ohne dass die Engine blockiert.
  - AK3: SOLANGE ein Schema ermittelt oder ein Server gestartet wird, bleibt die Oberfläche bedienbar.
  - AK4: Der Test verwendet die simulierte Engine mit Ausgabeflut einschließlich Farbcodes und Wagenrückläufen.
- **Details:** Bezug zur Referenz: NFR-030.
- **Quelle:** CLAUDE.md · Spec NFR-02, §6.1

### RES-003 — GPU-Telemetrie
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS je GPU Speicherbelegung, Auslastung, Temperatur und Leistungsaufnahme fortlaufend anzeigen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Linux-System mit AMD-GPU, DANN werden belegter und gesamter GPU-Speicher, Auslastung, Temperatur und Leistungsaufnahme angezeigt.
  - AK2: GEGEBEN ein Linux-System mit NVIDIA-GPU, DANN gilt dasselbe.
  - AK3: Die Werte werden höchstens einmal pro Sekunde abgefragt.
  - AK4: Die Abfrage benötigt keine Administratorrechte.
  - AK5: FALLS ein Wert nicht ermittelbar ist, DANN wird er als „nicht verfügbar" angezeigt und nicht als Null.
  - AK6: Die Logik ist gegen eine simulierte Telemetriequelle ohne GPU testbar.
  - AK7: SOLANGE keine Oberfläche verbunden ist, werden keine Telemetriewerte abgefragt.
- **Details:** Quellen laut Spec: `amdsmi` bzw. `sysfs` für AMD, NVML für NVIDIA. Bezug zur Referenz: HW-001, HW-002. Umsetzung (05.12.2026, abgeleitet): AMD über sysfs (`mem_info_vram_used`/`_total` in Bytes, `gpu_busy_percent`, hwmon `temp*_input` in Milligrad, `power1_average` bzw. `power1_input` in Mikrowatt; geprüft an der Kernel-Dokumentation; ungeprüft sind die Kanalbeschriftungen wie „junction“). NVIDIA über `nvidia-smi --query-gpu`, das selbst auf NVML aufsetzt, statt einer direkten NVML-Anbindung: kein Bibliothekscode im Programm und testbar über die Textausgabe. Feldnamen und Einheiten von `nvidia-smi` stehen nicht in der offiziellen Dokumentation und sind bis zur Abnahme auf echter Hardware (DEV-004) ungeprüft. Die Oberfläche fragt den Dienst, solange die Anzeige sichtbar ist; der Dienst fragt die Quellen höchstens einmal je Sekunde und nie von sich aus.
- **Quelle:** Spec FR-08

### RES-004 — Abschätzung des GPU-Speicherbedarfs vor dem Start
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** vLLM  ·  **Status:** Entwurf
- **Anforderung:** WO die Konfigurationsdatei des gewählten Modells lesbar ist, MUSS das System den voraussichtlichen GPU-Speicherbedarf der aktuellen Einstellungen berechnen und vor absehbarem Speichermangel warnen.
- **Akzeptanzkriterien:**
  - AK1: Die Schätzung weist ihre Bestandteile getrennt aus: Gewichte, KV-Cache, Grundbedarf.
  - AK2: WENN Kontextlänge, Datentyp bzw. Quantisierung, Datentyp des KV-Cache oder der Anteil nutzbaren GPU-Speichers geändert wird, DANN ist die Schätzung ohne weitere Aktion aktualisiert.
  - AK3: Das Ergebnis wird im Verhältnis zum verfügbaren GPU-Speicher dreistufig eingeordnet (unkritisch, knapp, voraussichtlich zu groß).
  - AK4: Gleiche Eingaben ergeben dieselbe Schätzung; Referenztests vergleichen gegen festgehaltene Ergebnisse für reale Modellkonfigurationen verschiedener Architekturen.
  - AK5: FALLS die Konfigurationsdatei fehlt oder die benötigten Flags im Schema der Engine nicht vorkommen, DANN wird „keine Schätzung möglich" angezeigt und der Start bleibt möglich.
  - AK6: Die Warnung verhindert den Start nicht.
- **Details:** Engine-gebunden, weil die Berechnung die Bedeutung bestimmter Flags kennen muss; siehe „Abweichungen" Nr. 1 und Nr. 2. Für Radiance mit anderen Stellgrößen und eigenem Modellformat greift AK5, bis die Spec eine eigene Berechnung festlegt. Bezug zur Referenz: LOAD-020, LOAD-021.
- **Quelle:** Spec FR-08, §6.1

### RES-005 — Fehlertoleranz gegenüber äußeren Eingaben
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS eine von außen kommende Eingabe fehlerhaft ist, MUSS das System einen typisierten Fehler mit Ursache an die Oberfläche melden und DARF nicht abstürzen.
- **Akzeptanzkriterien:**
  - AK1: Als äußere Eingaben gelten mindestens: eingegebene Befehlszeilen, das Ergebnis der Schema-Ermittlung, ausgelesene GPU-Werte, Terminalausgabe, Preset-Dateien.
  - AK2: Für jede dieser Quellen existiert ein Test mit beschädigter Eingabe, nach dem das Produkt weiterläuft und eine Fehlermeldung mit Quelle und Ursache anzeigt.
  - AK3: Eine statische Prüfung im Build weist nach, dass in den Verarbeitungspfaden dieser Eingaben kein unbedingter Programmabbruch vorkommt.
- **Quelle:** Spec NFR-05

### RES-006 — Grenzen im Einstellungsbereich
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS die Grenzen für Verlauf und Protokolle in einem Einstellungsbereich bearbeitbar machen, ausgedrückt in für den Benutzer greifbaren Größen.
- **Akzeptanzkriterien:**
  - AK1: Einstellbar sind mindestens: Zeilenzahl des Terminalverlaufs im Speicher, Sitzungsprotokolle ein/aus, Aufbewahrung der Sitzungsprotokolle (Anzahl oder Gesamtgröße) und die Frist bis zum Zwangsbeenden (PROC-002).
  - AK2: Grenzen des Verlaufs werden als Zeilenzahl angegeben, nicht als Bytes; zu jeder Einstellung zeigt die Oberfläche den ungefähr zu erwartenden Speicher- bzw. Plattenbedarf.
  - AK3: WENN eine Einstellung geändert wird, DANN gilt sie ohne Neustart der Oberfläche; eine verkleinerte Zeilenzahl verwirft die ältesten Zeilen.
  - AK4: FALLS ein Wert außerhalb des zulässigen Bereichs eingegeben wird, DANN wird er abgelehnt und der Bereich genannt.
  - AK5: Jede Einstellung lässt sich einzeln auf den Standard zurücksetzen.
  - AK6: Die Einstellungen gelten auch für den Hintergrunddienst, wenn keine Oberfläche verbunden ist.
- **Details:** Bezug zur Referenz: APP-004.
- **Abhängigkeiten:** RES-001, TERM-005, PROC-012
- **Quelle:** Präzisierung (l)

## Modelle und Zugangsdaten

### MDL-001 — Lokal vorhandene Modelle
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS die im lokalen Hugging-Face-Cache vorhandenen Modelle mit Speicherplatzverbrauch auflisten und zur Auswahl anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN die Modellauswahl geöffnet wird, DANN sind alle Modelle des Cache-Verzeichnisses mit Bezeichner und belegtem Speicherplatz aufgeführt.
  - AK2: WENN ein Modell gewählt wird, DANN ist die Modellangabe gesetzt (FLAG-007).
  - AK3: Die Liste entsteht ohne Netzwerkzugriff.
  - AK4: Das Cache-Verzeichnis folgt der Umgebungsvariable `HF_HOME`, ersatzweise dem Standardpfad.
  - AK5: Ein Adapter kann weitere Modellorte und Dateiformate seiner Engine beisteuern; die Liste zeigt je Eintrag, für welche Engine er verwendbar ist.
- **Details:** Das Produkt sucht und lädt keine Modelle aus dem Netz. Radiance nutzt laut Anleitung einen eigenen Cache (`~/.cache/radiance/hf`) und eigene Containerdateien (`.rad`). Bezug zur Referenz: MOD-001.
- **Quelle:** Spec FR-09 · AK5 abgeleitet

### MDL-002 — Zugangstoken im Schlüsselbund
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS ein hinterlegtes Zugangstoken ausschließlich im Schlüsselbund des Betriebssystems ablegen und erst beim Start in die Umgebung des Engine-Prozesses einsetzen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Token gespeichert wird, DANN steht es weder in der lokalen Datenbank noch in einer Preset- oder Konfigurationsdatei im Klartext.
  - AK2: WENN ein Server gestartet wird, DANN enthält die Umgebung seines Prozesses das Token.
  - AK3: In Vorschau und Protokollen ist das Token maskiert (FLAG-011).
  - AK4: FALLS kein Schlüsselbund verfügbar ist, DANN wird das Token nicht ersatzweise im Klartext gespeichert und der Benutzer darauf hingewiesen.
- **Details:** AK4 ist abgeleitet.
- **Quelle:** Spec FR-09

## Modellkatalog

Architektur, Datenmodell und Abläufe dazu stehen in [`spec/infvr-v1.2-modellkatalog.md`](../spec/infvr-v1.2-modellkatalog.md). Grundsatz: Der Katalog **verweist** auf Modelle, er besitzt sie nicht. Er kopiert, verschiebt, ändert, löscht und lädt keine Modelldateien.

### MDL-003 — Modell auf dem Datenträger in den Katalog aufnehmen
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS das Aufnehmen eines Modells in den Katalog durch Zeigen auf dessen Ordner oder Datei auf dem Datenträger erlauben.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Ordner oder eine Datei über den Auswahldialog gewählt oder als Pfad eingegeben wird, DANN zeigt die Oberfläche vor dem Aufnehmen, was erkannt wurde (Format, Name, Größe, soweit ermittelbar).
  - AK2: WENN das Aufnehmen bestätigt wird, DANN erscheint das Modell im Katalog und ist sofort in der Modellauswahl verwendbar (MDL-011).
  - AK3: Der Katalog speichert nur den Verweis; am gewählten Ort ist danach keine Datei hinzugekommen, verändert oder entfernt.
  - AK4: FALLS der Ort bereits im Katalog ist (auch über einen anderen Pfad, der auf denselben Ort führt), DANN entsteht kein zweiter Eintrag und der vorhandene wird gezeigt.
  - AK5: FALLS der Pfad nicht existiert oder nicht lesbar ist, DANN wird nichts aufgenommen und die Ursache genannt.
  - AK6: FALLS am Ort kein bekanntes Modellformat erkannt wird, DANN kann der Benutzer ihn dennoch als Eintrag mit unbekanntem Format aufnehmen.
- **Details:** Umsetzung (07.12.2026): Der Auswahldialog blättert über den Hintergrunddienst (`fs.browse`), nicht über einen Dateidialog des Systems; so funktioniert er auch im Entwicklungsmodus, in dem der Dienst im Container läuft und die Oberfläche im Browser. Im Container sieht der Dienst nur eingehängte Ordner (`tools/dev-server.ps1 -Modelle`).
- **Abhängigkeiten:** MDL-006, MDL-015
- **Quelle:** Präzisierung (o)

### MDL-004 — Modellordner als Quelle
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS das Hinterlegen eines Ordners als Quelle erlauben, dessen enthaltene Modelle der Katalog selbsttätig aufführt.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Ordner als Quelle hinterlegt wird, DANN erscheinen alle darin erkannten Modelle bis zur eingestellten Suchtiefe als Einträge mit dem Vermerk, aus welcher Quelle sie stammen.
  - AK2: WENN in der Quelle ein Modell hinzukommt oder verschwindet, DANN zeigt der Katalog das nach dem nächsten Einlesen (MDL-014).
  - AK3: Mehrere Quellen sind möglich; ein Modell, das über zwei Quellen erreichbar ist, erscheint einmal.
  - AK4: WENN der Benutzer einen gefundenen Eintrag ausblendet, DANN bleibt er auch nach erneutem Einlesen ausgeblendet und lässt sich wieder einblenden.
  - AK5: WENN eine Quelle entfernt wird, DANN verschwinden ihre Einträge; Einträge, denen Presets zugeordnet sind, bleiben als einzeln aufgenommene Einträge erhalten.
  - AK6: FALLS ein Unterordner nicht lesbar ist oder Verknüpfungen im Kreis führen, DANN wird er übersprungen, das Einlesen endet und die übersprungenen Orte werden genannt.
- **Details:** Suchtiefe einstellbar, Vorgabe 4 Ebenen. Ein als Modell erkannter Ordner wird nicht weiter durchsucht.
- **Abhängigkeiten:** MDL-006, MDL-014
- **Quelle:** Präzisierung (o) (abgeleitet) · Bezug zur Referenz: MOD-010, MOD-011

### MDL-005 — Eingebaute Quellen
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Katalog MUSS den lokalen Hugging-Face-Cache und die von Adaptern beigesteuerten Modellorte als abschaltbare Quellen führen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung, DANN erscheinen die Modelle aus MDL-001 als Katalogeinträge der Quelle „Hugging-Face-Cache".
  - AK2: WENN eine eingebaute Quelle abgeschaltet wird, DANN verschwinden ihre Einträge aus dem Katalog; MDL-004 AK5 gilt entsprechend.
  - AK3: Einträge aus dem Hugging-Face-Cache werden an die Engine als Bezeichner (`org/name`) übergeben, Einträge vom Datenträger als Pfad.
  - AK4: Eingebaute Quellen lassen sich abschalten, aber nicht entfernen.
- **Details:** Die Übergabe als Bezeichner entspricht dem bisherigen Verhalten der Modellauswahl.
- **Abhängigkeiten:** MDL-001
- **Quelle:** Präzisierung (o) (abgeleitet)

### MDL-006 — Erkennung von Modellen und Formaten
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS an einem Ort erkennen, ob dort ein Modell liegt und in welchem Format, ohne Gewichte zu laden.
- **Akzeptanzkriterien:**
  - AK1: Ein Ordner mit einer Modellkonfiguration (`config.json`) und mindestens einer Gewichtsdatei wird ohne Zutun eines Adapters als Modell im Format „Hugging-Face-Ordner" erkannt.
  - AK2: Ein Adapter kann weitere Formate seiner Engine beisteuern (Kennung, Erkennungsmerkmal wie Dateiendung oder Kennzeichendatei); die Kernlogik kennt diese Formate nicht.
  - AK3: Die Erkennung liest nur Verzeichniseinträge und kleine Beschreibungsdateien; für ein Modell beliebiger Größe liest sie höchstens eine in der Spec festgelegte Datenmenge.
  - AK4: FALLS ein Ort mehrere Formate erfüllt, DANN werden alle zutreffenden geführt.
  - AK5: Ein Ordner, der nur Teile eines Modells enthält (Konfiguration ohne Gewichte oder umgekehrt), wird beim Einlesen einer Quelle nicht als Modell geführt.
- **Details:** Welche Formate vLLM und Radiance laden, ist an Dokumentation oder Installation zu belegen, bevor ein Adapter sie meldet. Bekannt aus der Radiance-Anleitung: eigene Containerdateien (`.rad`).
- **Quelle:** Präzisierung (o) (abgeleitet)

### MDL-007 — Angaben aus den Modelldateien
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Katalog MUSS zu jedem Eintrag die aus den lokalen Dateien ablesbaren Angaben anzeigen.
- **Akzeptanzkriterien:**
  - AK1: Angezeigt werden, soweit ablesbar: Format, belegter Speicherplatz, Architektur, größte Kontextlänge, Datentyp der Gewichte, ein Hinweis auf Quantisierung, Zahl der Gewichtsdateien und Zeitpunkt der letzten Änderung.
  - AK2: Eine nicht ablesbare Angabe erscheint als „unbekannt" und wird nicht geschätzt oder erraten.
  - AK3: Die Angaben stammen ausschließlich aus lokalen Dateien; es wird nichts aus dem Netz ergänzt.
  - AK4: FALLS eine Beschreibungsdatei fehlt oder beschädigt ist, DANN bleibt der Eintrag bestehen, zeigt einen Hinweis und das Produkt läuft weiter (RES-005).
  - AK5: Der belegte Speicherplatz wird im Hintergrund ermittelt; die Liste erscheint, bevor alle Größen vorliegen.
- **Abhängigkeiten:** RES-005
- **Quelle:** Präzisierung (o) (abgeleitet) · Bezug zur Referenz: MOD-001

### MDL-008 — Verwendbarkeit je Engine
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Katalog MUSS je Eintrag zeigen, mit welchen registrierten Engines das Modell verwendbar ist.
- **Akzeptanzkriterien:**
  - AK1: Die Verwendbarkeit ergibt sich aus dem Format des Eintrags und den Formaten, die der Adapter der Engine meldet.
  - AK2: WENN die Modellauswahl für eine Engine geöffnet wird, DANN stehen verwendbare Einträge vorn und nicht verwendbare sind als solche gekennzeichnet.
  - AK3: WENN ein als nicht verwendbar gekennzeichneter Eintrag gewählt wird, DANN warnt die Oberfläche und lässt die Wahl zu.
  - AK4: Ein Eintrag mit unbekanntem Format gilt für keine Engine als verwendbar und ist dennoch wählbar.
- **Details:** Die Warnung statt einer Sperre folgt der losen Kopplung: Was ein Adapter über Formate weiß, kann hinter der Engine zurückliegen.
- **Abhängigkeiten:** MDL-006, ENG-004
- **Quelle:** Präzisierung (o) (abgeleitet) · MDL-001 AK5

### MDL-009 — Eigene Angaben zum Eintrag
- **Priorität:** SOLL  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS je Katalogeintrag einen Anzeigenamen, Schlagworte und eine Notiz erfassen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Anzeigename gesetzt ist, DANN erscheint er überall statt des aus dem Pfad abgeleiteten Namens; der Pfad bleibt einsehbar.
  - AK2: Eigene Angaben werden im Katalog gespeichert, nicht bei den Modelldateien.
  - AK3: Eigene Angaben bleiben erhalten, wenn der Eintrag neu eingelesen oder sein Pfad neu zugewiesen wird.
- **Quelle:** abgeleitet

### MDL-010 — Katalogansicht
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS den Katalog in einem eigenen Bereich als durchsuchbare, filterbare und sortierbare Liste zeigen.
- **Akzeptanzkriterien:**
  - AK1: Je Eintrag zeigt die Liste Name, Format, belegten Speicherplatz, größte Kontextlänge, verwendbare Engines, Zahl der zugeordneten Presets und den Zustand.
  - AK2: Die Suche findet Einträge über Name, Pfad, Architektur und Schlagworte.
  - AK3: Filterbar ist nach Format, Engine, Quelle und Zustand; sortierbar nach Name, Größe, letzter Änderung und letzter Verwendung.
  - AK4: Die Ansicht nennt die Zahl der Einträge und den insgesamt belegten Speicherplatz.
  - AK5: Der Eintrag des laufenden Servers ist gekennzeichnet.
  - AK6: Je Eintrag stehen zur Verfügung: Preset anlegen, zugeordnete Presets öffnen, Pfad kopieren, Ort im Dateimanager zeigen, aus dem Katalog entfernen.
  - AK7: GEGEBEN ein Katalog mit 500 Einträgen, DANN ist das Ergebnis jeder Such- oder Filteränderung in unter 16 ms berechnet.
- **Details:** Die Grenze in AK7 entspricht FLAG-003. „Ort im Dateimanager zeigen“ (AK6) gibt es nur in der Desktop-App, die neben dem Dienst auf demselben Rechner läuft; im Browser bietet die Oberfläche stattdessen „Pfad kopieren“ an.
- **Quelle:** Präzisierung (o) (abgeleitet) · Bezug zur Referenz: MOD-001, MOD-004

### MDL-011 — Modell aus dem Katalog verwenden
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Modellauswahl des Parameter-Editors MUSS die Einträge des Katalogs anbieten und das gewählte Modell so übergeben, wie es der Adapter der Engine vorsieht.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Eintrag gewählt wird, DANN zeigt die Befehlsvorschau den Pfad bzw. Bezeichner des Eintrags an der Stelle, an der die Engine das Modell erwartet.
  - AK2: WENN im Katalog „Preset anlegen" gewählt wird, DANN öffnet sich der Editor mit einem neuen Preset, in dem Modell und passende Engine vorbelegt sind.
  - AK3: Die freie Eingabe eines Pfads oder Bezeichners bleibt möglich (FLAG-007).
  - AK4: WENN ein frei eingegebener Pfad einem Katalogeintrag entspricht, DANN wird das Preset diesem Eintrag zugeordnet.
- **Abhängigkeiten:** FLAG-007, MDL-008
- **Quelle:** Präzisierung (o)

### MDL-012 — Presets und Katalogeinträge
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS ein Preset dem Katalogeintrag seines Modells zuordnen und zugleich für sich allein verwendbar halten.
- **Akzeptanzkriterien:**
  - AK1: Die Presetliste ist nach Katalogeintrag gruppiert und zeigt dessen Anzeigenamen; Presets ohne Zuordnung sind wie bisher nach ihrer Modellangabe gruppiert (CMD-002).
  - AK2: WENN der Pfad eines Eintrags neu zugewiesen wird (MDL-013), DANN starten alle zugeordneten Presets mit dem neuen Pfad, ohne einzeln geändert zu werden.
  - AK3: Die Preset-Datei enthält neben der Zuordnung die Modellangabe im Klartext; FALLS die Zuordnung auf einem Rechner nicht auflösbar ist, DANN wird die Modellangabe aus der Datei verwendet.
  - AK4: Vor Einführung des Katalogs gespeicherte Presets laden und starten unverändert.
  - AK5: WENN ein Eintrag aus dem Katalog entfernt wird, DANN bleiben seine Presets mit ihrer Modellangabe erhalten und der Benutzer wird vorher auf sie hingewiesen.
- **Abhängigkeiten:** CMD-001, CMD-002, CMD-005
- **Quelle:** abgeleitet

### MDL-013 — Nicht mehr auffindbare Modelle
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS der Ort eines Katalogeintrags nicht mehr erreichbar ist, MUSS der Katalog den Eintrag behalten, als „nicht gefunden" kennzeichnen und das Neuzuweisen des Pfads anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN der Ort fehlt (verschoben, gelöscht, Datenträger nicht eingehängt), DANN bleibt der Eintrag mit allen eigenen Angaben und Presets bestehen und trägt den Zustand „nicht gefunden".
  - AK2: WENN der Ort wieder erreichbar ist, DANN trägt der Eintrag nach dem nächsten Einlesen wieder den Zustand „vorhanden", ohne Zutun des Benutzers.
  - AK3: WENN ein neuer Pfad zugewiesen wird, DANN prüft das System, ob dort ein Modell desselben Formats liegt, und weist auf Abweichungen hin, bevor es übernimmt.
  - AK4: WENN ein Preset gestartet werden soll, dessen Modell „nicht gefunden" ist, DANN warnt die Oberfläche vor dem Start und bietet das Neuzuweisen an (PROC-007).
  - AK5: Kein Eintrag wird selbsttätig aus dem Katalog entfernt, außer durch MDL-004 AK2 bei Einträgen einer Quelle ohne eigene Angaben und ohne Presets.
- **Abhängigkeiten:** PROC-007
- **Quelle:** abgeleitet

### MDL-014 — Einlesen des Katalogs
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS den Katalog beim Öffnen der Katalogansicht und auf Wunsch des Benutzers neu einlesen, ohne die Oberfläche zu blockieren.
- **Akzeptanzkriterien:**
  - AK1: WENN die Katalogansicht geöffnet wird, DANN erscheint sofort der zuletzt bekannte Stand und das Einlesen läuft im Hintergrund.
  - AK2: SOLANGE eingelesen wird, zeigt die Oberfläche den Fortschritt, bleibt bedienbar und bietet den Abbruch an (RES-002).
  - AK3: Für Einträge, deren Dateien sich seit dem letzten Einlesen nicht geändert haben, werden die Angaben nicht neu ermittelt.
  - AK4: SOLANGE keine Oberfläche verbunden ist, liest das System nicht ein.
  - AK5: Das Einlesen eines Katalogs mit 500 unveränderten Einträgen ist in einer in der Spec festgelegten Zeit abgeschlossen.
  - AK6: Das Einlesen läuft auch, während ein Server läuft, und beeinflusst ihn nicht.
- **Details:** Bewusst keine dauerhafte Überwachung des Dateisystems; das spart Ressourcen und vermeidet Last auf langsamen oder entfernten Datenträgern. Gemessen (07.12.2026, Container ohne GPU): 500 unveränderte Einträge in etwa 150 ms; die Grenze der Spec (2 s) bleibt mit Reserve für langsame Datenträger. Wird während eines Durchlaufs ausdrücklich neu eingelesen (Quelle geändert, „Neu einlesen“), folgt ein weiterer Durchlauf, damit die Änderung nicht verloren geht.
- **Abhängigkeiten:** RES-002, PROC-012
- **Quelle:** abgeleitet

### MDL-015 — Nur lesender Zugriff auf Modelle
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Katalog DARF Modelldateien und ihre Ordner weder anlegen noch ändern, verschieben, löschen oder aus dem Netz laden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Verzeichnisbaum mit Modellen, WENN aufgenommen, eingelesen, neu zugewiesen und entfernt wird, DANN sind danach Inhalt, Namen und Änderungszeiten aller Dateien des Baums unverändert.
  - AK2: „Aus dem Katalog entfernen" entfernt nur den Verweis; die Oberfläche sagt das im Bestätigungsdialog ausdrücklich.
  - AK3: Der Katalog veranlasst keine Verbindung ins Netz (DIST-005).
  - AK4: Der Katalog funktioniert mit Orten, an denen der Benutzer nur Leserechte hat.
- **Abhängigkeiten:** DIST-005
- **Quelle:** CLAUDE.md (Nicht-Ziele, „lokal und privat") · Präzisierung (o)

### MDL-016 — Ablage des Katalogs
- **Priorität:** MUSS  ·  **Phase:** 4  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS den Katalog als menschenlesbare lokale Datei im Konfigurationsverzeichnis speichern und abgeleitete Angaben getrennt davon vorhalten.
- **Akzeptanzkriterien:**
  - AK1: Die Katalogdatei enthält Quellen, einzeln aufgenommene Einträge, ausgeblendete Einträge und eigene Angaben; ihr Inhalt ist ohne das Produkt verständlich.
  - AK2: Unverändertes erneutes Speichern ändert die Datei nicht (stabile Reihenfolge).
  - AK3: WENN die Katalogdatei außerhalb des Produkts geändert wird, DANN übernimmt das Produkt die Änderung beim nächsten Laden.
  - AK4: FALLS die Katalogdatei beschädigt ist, DANN meldet das Produkt die Stelle des Fehlers, überschreibt die Datei nicht und läuft mit leerem Katalog weiter.
  - AK5: Aus den Modelldateien abgeleitete Angaben liegen im Zwischenspeicher; WENN dieser gelöscht wird, DANN geht keine Eingabe des Benutzers verloren und die Angaben werden neu ermittelt.
  - AK6: Der Katalog gehört dem Hintergrunddienst; Oberfläche und Entwicklungsmodus sehen denselben Stand.
- **Details:** Bezug zur Referenz: APP-024.
- **Abhängigkeiten:** CMD-005, PROC-012
- **Quelle:** abgeleitet · CLAUDE.md („lokal und privat")

### MDL-017 — Speicherschätzung aus dem Katalog
- **Priorität:** SOLL  ·  **Phase:** 4  ·  **Engine-Bezug:** vLLM  ·  **Status:** Entwurf
- **Anforderung:** WO für einen Katalogeintrag eine Speicherschätzung möglich ist, MUSS die Katalogansicht sie für eine gewählte Engine mit deren Standardwerten zeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Eintrag gewählt wird, DANN zeigt die Ansicht die Schätzung nach RES-004 mit ihren Bestandteilen und der dreistufigen Einordnung gegenüber dem verfügbaren GPU-Speicher.
  - AK2: FALLS keine Schätzung möglich ist, DANN steht dort „keine Schätzung möglich" mit Grund.
  - AK3: Die Schätzung verwendet für Einträge vom Datenträger den Ordner des Eintrags, ohne dass ein Preset existieren muss.
- **Abhängigkeiten:** RES-004
- **Quelle:** abgeleitet · Bezug zur Referenz: DISC-005, LOAD-020

## Smoke-Test

### SMK-001 — Einzelprompt-Test gegen den laufenden Server
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE ein Server bereit ist, MUSS die Oberfläche das Absenden eines einzelnen Test-Prompts erlauben und Antwort sowie Leistungswerte anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Prompt gesendet wird, DANN geht eine gestreamte Anfrage an den Endpunkt `/v1/chat/completions` des Servers.
  - AK2: Die Antwort wird als Rohdaten angezeigt.
  - AK3: Angezeigt werden Zeit bis zum ersten Token in Millisekunden, Zeit je Ausgabetoken in Millisekunden und Tokens pro Sekunde.
  - AK4: Es gibt keinen Verlauf über mehrere Nachrichten und keine Aufbereitung der Antwort als Markdown.
  - AK5: GEGEBEN der Server ist nicht bereit, DANN ist die Funktion gesperrt.
- **Details:** Einziges Zugeständnis an einen Chat; alles Weitere ist ausdrücklich Nicht-Ziel (Spec §1.3). Bezug zur Referenz: CHAT-002, CHAT-060.
- **Quelle:** Spec FR-10, §1.3

## Modell-Endpunkt

Ablauf, Begriffe und Begründung stehen in [`spec/infvr-v1.6-modellwechsel.md`](../spec/infvr-v1.6-modellwechsel.md). Grundsatz: Es ist immer höchstens ein Modell geladen. Eine Anfrage für ein anderes Modell löst den Wechsel aus.

### GW-001 — Fester Modell-Endpunkt
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO der Benutzer ihn eingeschaltet hat, MUSS der Hintergrunddienst unter einer festen lokalen Adresse einen OpenAI-kompatiblen Endpunkt anbieten, der Anfragen an die laufende Engine vermittelt.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Vorgabe, DANN ist der Modell-Endpunkt ausgeschaltet und das Produkt öffnet dafür keinen Port.
  - AK2: WENN er eingeschaltet wird, DANN lauscht er an `127.0.0.1` auf dem eingestellten Port (Vorgabe 8788) und an keiner anderen Adresse.
  - AK3: Ein OpenAI-kompatibler Client, der nur die Basisadresse des Modell-Endpunkts und einen Modellnamen kennt, erhält dieselbe Antwort wie bei direkter Anfrage an die Engine.
  - AK4: Der eigene Port der Engine bleibt unabhängig davon erreichbar (PROC-009).
  - AK5: FALLS der Port belegt ist, DANN bleibt der Endpunkt aus und die Oberfläche nennt die Ursache.
- **Quelle:** Präzisierung (s) · Spec v1.6 · Bezug zur Referenz: SRV-001, OAI-001

### GW-002 — Liste der erreichbaren Modelle
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modell-Endpunkt MUSS unter `GET /v1/models` alle über ihn erreichbaren Modellnamen im Format der OpenAI-Schnittstelle nennen, unabhängig davon, welches Modell geladen ist.
- **Akzeptanzkriterien:**
  - AK1: Die Liste enthält die Namen und Aliase aller Standard-Presets (CMD-008).
  - AK2: Jeder Name der Liste führt als `model` einer Anfrage zum Start bzw. zur Verwendung des zugehörigen Presets.
  - AK3: Das Abfragen der Liste startet und beendet keinen Server.
- **Abhängigkeiten:** CMD-008, GW-003
- **Quelle:** Spec v1.6 · Bezug zur Referenz: OAI-002

### GW-003 — Modellnamen
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS jedem erreichbaren Preset einen oder mehrere eindeutige Modellnamen zuordnen und dafür sorgen, dass die Engine eine Anfrage mit diesem Namen annimmt.
- **Akzeptanzkriterien:**
  - AK1: Der Modellname eines Presets ist der Name, unter dem die Engine das Modell anbietet; weitere Namen kann der Benutzer am Preset eintragen.
  - AK2: FALLS zwei erreichbare Presets denselben Namen tragen würden, DANN verhindert die Oberfläche das Speichern und nennt beide.
  - AK3: WENN ein Preset über den Modell-Endpunkt gestartet wird, DANN nimmt die Engine Anfragen unter jedem seiner Namen an.
  - AK4: WO die Engine keine zusätzlichen Namen annimmt, ersetzt der Modell-Endpunkt in der Anfrage ausschließlich das Feld `model` durch den Namen, den die Engine kennt.
  - AK5: Der Vergleich der Namen ist genau; es gibt kein Raten ähnlicher Namen.
- **Details:** Bei vLLM geschieht AK3 über den Parameter für Modellnamen (`--served-model-name`); ob er mehrere Werte annimmt, ist am Schema zu belegen. Welcher Parameter es ist, liefert der Adapter.
- **Abhängigkeiten:** CMD-008, ENG-004
- **Quelle:** Spec v1.6

### GW-004 — Wechsel des Modells bei Bedarf
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Anfrage ein erreichbares Modell nennt, dessen Preset nicht läuft, MUSS das System den laufenden Server beenden, das Standard-Preset des angefragten Modells starten und die Anfrage beantworten, sobald die Engine bereit ist.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN Modell A läuft, WENN eine Anfrage für Modell B eintrifft, DANN erhält der Client die Antwort von B, ohne etwas anderes zu tun, als die Anfrage zu senden.
  - AK2: Zu keinem Zeitpunkt leben zwei Engine-Prozesse; der neue startet erst, wenn der alte gemäß PROC-002 vollständig beendet ist.
  - AK3: GEGEBEN kein Server läuft, WENN eine Anfrage für ein erreichbares Modell eintrifft, DANN wird dessen Preset gestartet.
  - AK4: GEGEBEN das angefragte Modell läuft bereits, DANN wird nichts beendet oder gestartet.
  - AK5: Ein Wechsel durchläuft die Zustände nach PROC-003; die Oberfläche zeigt ihn wie einen von Hand ausgelösten Neustart.
  - AK6: Ein Test führt viele Wechsel zwischen mehreren Modellen aus und prüft AK2 fortlaufend.
- **Abhängigkeiten:** PROC-001, PROC-002, PROC-003, CMD-008
- **Quelle:** Präzisierung (s) · Spec v1.6 · Bezug zur Referenz: SRV-021, SRV-022

### GW-005 — Reihenfolge wartender Anfragen
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modell-Endpunkt MUSS Anfragen in der Reihenfolge ihres Eintreffens bedienen und aufeinanderfolgende Anfragen für dasselbe Modell gemeinsam an die Engine geben.
- **Akzeptanzkriterien:**
  - AK1: Anfragen für das laufende Modell gehen sofort an die Engine, solange keine Anfrage für ein anderes Modell wartet.
  - AK2: WENN eine Anfrage für ein anderes Modell wartet, DANN stellen sich später eintreffende Anfragen für das laufende Modell hinter ihr an.
  - AK3: Alle während eines Wechsels eintreffenden Anfragen für das Zielmodell werden nach dessen Bereitschaft gemeinsam weitergegeben.
  - AK4: Bei abwechselnden Anfragen für zwei Modelle wird jede Anfrage bedient; keine wartet unbegrenzt.
- **Quelle:** Spec v1.6

### GW-006 — Laufende Anfragen vor einem Wechsel
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Wechsel ansteht, MUSS das System laufende Anfragen bis zu einer einstellbaren Frist zu Ende antworten lassen, bevor es den Server beendet.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine laufende Anfrage, die innerhalb der Abarbeitungsfrist endet, DANN erhält ihr Client die vollständige Antwort und der Wechsel beginnt danach.
  - AK2: FALLS eine Anfrage bei Ablauf der Frist noch läuft, DANN wird gewechselt und ihr Client erhält einen Fehler, der den Wechsel als Grund nennt.
  - AK3: Die Frist ist einstellbar; Vorgabe 60 s.
  - AK4: Anfragen ohne Modellangabe, die während eines Wechsels eintreffen, erhalten sofort 503 mit `Retry-After`; sie verlängern die Abarbeitung nicht, sodass ein Client, der laufend etwa `/health` abfragt, keinen Wechsel aufhält.
- **Quelle:** Spec v1.6

### GW-007 — Unveränderte Durchleitung
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modell-Endpunkt MUSS aus einer Anfrage nur den Modellnamen lesen und Anfrage wie Antwort im Übrigen unverändert zwischen Client und Engine weiterreichen.
- **Akzeptanzkriterien:**
  - AK1: Der Körper einer Anfrage kommt Byte für Byte gleich bei der Engine an, außer im Fall GW-003 AK4.
  - AK2: Eine gestreamte Antwort erreicht den Client Stück für Stück in der Reihenfolge und Stückelung der Engine, ohne Zwischenspeichern der gesamten Antwort.
  - AK3: Pfad, Methode, Statuscode und Kopfzeilen bleiben erhalten; jeder Pfad wird weitergereicht, nicht nur bekannte.
  - AK4: Das Modell wird aus dem Feld `model` auf oberster Ebene des JSON-Körpers gelesen; das gilt für alle Pfade gleich.
  - AK5: Anfragen ohne Modellangabe gehen an den laufenden Server; FALLS keiner läuft, DANN antwortet der Endpunkt mit 503.
  - AK6: WENN der Client die Verbindung schließt, DANN wird die Anfrage an die Engine abgebrochen.
  - AK7: FALLS der Körper die einstellbare Höchstgröße übersteigt (Vorgabe 256 MiB), DANN antwortet der Endpunkt mit 413.
- **Quelle:** Spec v1.6

### GW-008 — Fehler des Modell-Endpunkts
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS der Modell-Endpunkt eine Anfrage nicht vermitteln kann, MUSS er mit einem Fehler in der Form der OpenAI-Schnittstelle antworten, der Ursache und Abhilfe erkennen lässt.
- **Akzeptanzkriterien:**
  - AK1: FALLS der Modellname unbekannt ist, DANN lautet der Status 404, die Meldung nennt die erreichbaren Namen, und es wird nichts gestartet oder beendet.
  - AK2: FALLS das angefragte Modell nicht innerhalb der Ladefrist bereit ist (einstellbar, Vorgabe 600 s), DANN erhalten die wartenden Anfragen 503.
  - AK3: FALLS der Start des angefragten Modells scheitert, DANN erhalten alle darauf wartenden Anfragen 503 mit der letzten Fehlermeldung der Engine; das vorherige Modell wird nicht von selbst wieder gestartet.
  - AK4: WO „während des Wechsels sofort antworten" eingestellt ist, erhalten Anfragen während eines Wechsels sofort 503 mit `Retry-After` statt zu warten.
  - AK5: Jeder dieser Fehler ist von einer offiziellen OpenAI-Clientbibliothek als Fehler mit Meldung auswertbar.
- **Quelle:** Spec v1.6 · Bezug zur Referenz: SRV-060

### GW-009 — Mindesthaltezeit und Leerlauf
- **Priorität:** SOLL  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS einstellbar machen, wie lange ein geladenes Modell mindestens geladen bleibt und nach welcher Zeit ohne Anfragen der Server beendet wird.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Mindesthaltezeit, WENN vor ihrem Ablauf eine Anfrage für ein anderes Modell eintrifft, DANN beginnt der Wechsel erst nach Ablauf; Vorgabe 0 s.
  - AK2: GEGEBEN eine Leerlaufzeit, WENN so lange keine Anfrage eintrifft, DANN wird der Server beendet und der GPU-Speicher frei; die nächste Anfrage startet ihn wieder. Vorgabe: aus.
  - AK3: Die Leerlaufzeit beendet keinen Server, der von Hand ohne den Modell-Endpunkt gestartet wurde.
- **Quelle:** Spec v1.6 · Bezug zur Referenz: SRV-020

### GW-010 — Der Dienst bleibt für Anfragen bereit
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE der Modell-Endpunkt eingeschaltet ist, MUSS der Hintergrunddienst bestehen bleiben und Anfragen annehmen, auch wenn keine Oberfläche verbunden ist und kein Server läuft.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eingeschalteter Modell-Endpunkt, keine Oberfläche und kein Server, WENN eine Anfrage eintrifft, DANN wird sie nach GW-004 bedient.
  - AK2: WENN der Modell-Endpunkt ausgeschaltet wird, DANN gilt wieder PROC-012 AK3.
  - AK3: WO „mit der Anmeldung starten" gewählt ist, ist der Modell-Endpunkt nach einer Anmeldung des Benutzers erreichbar, ohne dass die Oberfläche geöffnet wurde.
  - AK4: Im Leerlauf ohne Server und ohne Oberfläche bleibt der Speicherbedarf des Dienstes in den Grenzen von RES-001 AK4.
- **Abhängigkeiten:** PROC-012, RES-001
- **Quelle:** Spec v1.6 · Bezug zur Referenz: SRV-041

### GW-011 — Sperre und Bedienung von Hand
- **Priorität:** SOLL  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS den Wechsel durch Anfragen vorübergehend sperren lassen und das Starten und Stoppen von Hand weiter erlauben.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Sperre, WENN eine Anfrage für ein anderes Modell eintrifft, DANN erhält sie sofort 503 mit diesem Grund und das laufende Modell bleibt.
  - AK2: WENN der Benutzer ein Preset von Hand startet oder stoppt, DANN richtet sich der Modell-Endpunkt nach dem neuen Zustand, ohne selbst einzugreifen.
  - AK3: Die Sperre endet nicht von selbst und ist in der Oberfläche sichtbar.
- **Quelle:** Spec v1.6

### GW-012 — Modell-Endpunkt in der Oberfläche
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS den Zustand des Modell-Endpunkts zeigen und seine Einstellungen bearbeitbar machen.
- **Akzeptanzkriterien:**
  - AK1: Sichtbar sind: ein/aus, Adresse zum Kopieren, Zustand (aus, bereit mit Modell, wechselt mit Stufe, gesperrt), Zahl laufender und wartender Anfragen.
  - AK2: Die letzten Wechsel sind mit Zeitpunkt, Auslöser, Dauer und Ergebnis aufgeführt.
  - AK3: Einstellbar sind Port, Abarbeitungsfrist, Ladefrist, Mindesthaltezeit, Leerlaufzeit, Verhalten während des Wechsels, der Start mit der Anmeldung und die erlaubten Herkünfte (GW-015); jede Einstellung ist einzeln zurücksetzbar.
  - AK4: Im Terminal ist ein Wechsel als abgesetzte Zeile zwischen den Ausgaben der beiden Server erkennbar.
  - AK5: Der Smoke-Test kann wahlweise über den Modell-Endpunkt laufen.
- **Abhängigkeiten:** RES-006, SMK-001
- **Quelle:** Spec v1.6

### GW-013 — Engines mit eigenem Modellwechsel
- **Priorität:** SOLL  ·  **Phase:** 7  ·  **Engine-Bezug:** Radiance  ·  **Status:** Entwurf
- **Anforderung:** WO eine Engine mehrere Modelle in einem Server selbst lädt und entlädt, MUSS das System den Wechsel zwischen den Modellen eines Presets der Engine überlassen.
- **Akzeptanzkriterien:**
  - AK1: Alle Modellnamen eines Presets mit mehreren Modellen führen am Modell-Endpunkt zu demselben Server; ein Wechsel zwischen ihnen startet nichts neu.
  - AK2: WENN im Preset „Nur ein Modell gleichzeitig" gewählt ist, DANN enthält die erzeugte Konfiguration die Einstellungen der Engine, mit denen sie nie zwei dieser Modelle gleichzeitig geladen hält und verdrängte Modelle entlädt.
  - AK3: Welche Einstellungen das sind, liefert der Adapter; die Kernlogik kennt sie nicht.
  - AK4: Liegen angefragte Modelle in verschiedenen Presets, gilt GW-004.
- **Details:** Laut Anleitung von Radiance: eine Gruppe mit `exclusive` und `park: unload`; am Schema der eingesetzten Version zu belegen. Setzt den Radiance-Adapter voraus (ENG-023).
- **Abhängigkeiten:** ENG-013, ENG-023, GW-004
- **Quelle:** Spec v1.6 · https://codeberg.org/StillDeadcode/radiance (docs/MULTIMODEL.md)

### GW-014 — Datensparsamkeit und Zeitbedarf
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modell-Endpunkt DARF Inhalte von Anfragen und Antworten weder speichern noch protokollieren und MUSS den Zeitbedarf einer Anfrage nur geringfügig erhöhen.
- **Akzeptanzkriterien:**
  - AK1: Protokolle und Verlauf des Modell-Endpunkts enthalten Zeitpunkt, Modellname, Dauer und Ergebnis, aber keinen Teil eines Anfrage- oder Antwortkörpers und keine Kopfzeilen zur Anmeldung.
  - AK2: Gegen die simulierte Engine gemessen, vergehen zwischen dem ersten Byte der Engine und dem ersten Byte beim Client höchstens 5 ms.
  - AK3: Der Modell-Endpunkt veranlasst keine Verbindung nach außen (DIST-005).
- **Details:** Der Wert in AK2 ist ein Vorschlag und zu messen.
- **Abhängigkeiten:** DIST-005
- **Quelle:** Spec v1.6 · CLAUDE.md („lokal und privat")

### GW-015 — Schutz des Modell-Endpunkts
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modell-Endpunkt MUSS Anfragen abweisen, die eine fremde Webseite im Browser des Benutzers oder ein Rechner außerhalb der erlaubten Namen auslösen könnte, bevor er etwas startet, beendet oder weiterleitet.
- **Akzeptanzkriterien:**
  - AK1: FALLS der Name in `Host` (ohne Port) weder `127.0.0.1`, `localhost` noch `[::1]` ist und nicht zu den im Server-Modus erlaubten Namen gehört (DIST-015), DANN antwortet der Endpunkt mit 403 und startet, beendet und leitet nichts weiter.
  - AK2: FALLS eine Anfrage einen `Origin` trägt, der nicht in der Liste erlaubter Herkünfte steht (Vorgabe: leer), oder der Browser sie ohne `Origin` als seitenfremd kennzeichnet (`Sec-Fetch-Site: cross-site`), DANN gilt dasselbe; unabhängig von Methode, Pfad und Content-Type.
  - AK3: Für eine erlaubte Herkunft beantwortet der Endpunkt die Vorabanfrage des Browsers (`OPTIONS` mit `Access-Control-Request-Method`) selbst und setzt in jeder Antwort `Access-Control-Allow-Origin` auf diese Herkunft; das ist die einzige Ausnahme von GW-007/AK3.
  - AK4: GEGEBEN ein gesetzter Zugangsschlüssel des Server-Modus (`INFVR_ZUGANG`), WENN eine Anfrage über einen anderen als die Loopback-Namen aus AK1 eintrifft, DANN braucht sie den Schlüssel als `Authorization: Bearer …`, sonst antwortet der Endpunkt mit 401.
  - AK5: Die Abweisung hat die Form nach GW-008, nennt den Grund und die Einstellung, mit der sich eine Herkunft oder ein Name erlauben lässt; der Zugangsschlüssel erscheint darin nicht.
  - AK6: Die Liste erlaubter Herkünfte ist in der Oberfläche einstellbar und einzeln zurücksetzbar (GW-012/AK3).
- **Details:** Ohne diese Prüfung kann jede Webseite ohne Vorabanfrage ein `POST` mit `text/plain` an den Endpunkt senden und so einen Modellwechsel auslösen; ohne Prüfung von `Host` kann sie ihn über DNS-Rebinding auch lesen. Programme außerhalb eines Browsers (OpenAI-Clientbibliotheken, Server von Chat-Oberflächen) senden keinen `Origin` und sind nicht betroffen. Der Port in `Host` bleibt unberücksichtigt, weil der Container den Endpunkt an einem anderen Port veröffentlichen kann. Die Kopfzeile aus AK4 erreicht die Engine unverändert (GW-007/AK3); wer der Engine einen eigenen API-Schlüssel gibt, muss ihn dort dem Zugangsschlüssel gleichsetzen. Ob vLLM oder Radiance selbst CORS-Kopfzeilen senden, ist ungeprüft; für fremde Herkünfte ist das durch AK2 unerheblich.
- **Abhängigkeiten:** DIST-015, GW-007, GW-012
- **Quelle:** Review der Phasen 5 bis 8 (Befund 1) · CLAUDE.md („lokal und privat")

## Inbetriebnahme

Aufbau der Dokumentation, Ersteinrichtung und Systemprüfung stehen in [`spec/infvr-v1.3-inbetriebnahme.md`](../spec/infvr-v1.3-inbetriebnahme.md).

### START-001 — Schnellstart in drei Befehlen
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die README MUSS für jeden der drei Installationswege einen Schnellstart enthalten, der mit höchstens drei kopierbaren Befehlen zur laufenden Anwendung führt.
- **Akzeptanzkriterien:**
  - AK1: Je Weg (`.deb`, AppImage, Container) besteht der Schnellstart aus einer Zeile Voraussetzung, höchstens drei Befehlen mit je höchstens 100 Zeichen und einem Satz, was danach zu tun ist.
  - AK2: Der Schnellstart steht in der README vor allen Angaben für Mitentwickler; Angaben für Mitentwickler stehen in einem eigenen Dokument.
  - AK3: Kein Befehl des Schnellstarts setzt PowerShell, Rust oder Node voraus.
  - AK4: Optionen und Sonderfälle stehen nicht im Schnellstart, sondern in der Installationsanleitung, auf die er verweist.
- **Abhängigkeiten:** DIST-008
- **Quelle:** Präzisierung (p) · Spec v1.3

### START-002 — Geprüfte Anleitung
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Befehle des Schnellstarts MÜSSEN bei jeder Gesamtprüfung wörtlich aus der README gelesen und in einer frischen Umgebung ausgeführt werden.
- **Akzeptanzkriterien:**
  - AK1: Ein Prüfskript liest die Befehle je Weg aus der README, führt sie in einer frischen Umgebung aus und stellt fest, dass die Anwendung danach läuft.
  - AK2: FALLS ein Befehl der README scheitert oder die Form aus START-001 AK1 verletzt ist, DANN schlägt die Gesamtprüfung fehl.
  - AK3: Vor einer Veröffentlichung richtet die Prüfung die Download-Adressen auf lokal bereitgestellte Dateien; auf einem Rechner ohne GPU wählt sie beim Container-Weg das Profil `cpu`. Sie verändert die Befehle sonst nicht.
- **Abhängigkeiten:** START-001
- **Quelle:** Spec v1.3 (abgeleitet)

### START-003 — Ersteinrichtung
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN die Oberfläche geöffnet wird und noch keine Engine registriert ist, MUSS sie durch die Schritte Engine, Modelle und erstes Preset bis zum ersten laufenden Server führen.
- **Akzeptanzkriterien:**
  - AK1: Die drei Schritte sind als Liste sichtbar; ein Schritt gilt als erledigt, sobald sein Ergebnis vorliegt (Engine registriert, Katalog hat einen Eintrag, ein Preset existiert), gleich auf welchem Weg es entstand.
  - AK2: Jeder Schritt führt in die vorhandene Ansicht, in der er erledigt wird; es gibt keine eigene, abweichende Bedienung.
  - AK3: Die Ersteinrichtung ist überspringbar und ausblendbar; bis dahin bleibt die Liste auf dem Dashboard.
  - AK4: Ein Benutzer, der nur den Schritten folgt, erreicht ohne weitere Anleitung einen laufenden Server der simulierten Engine.
  - AK5: Im Container nennt der Schritt „Modelle" die eingehängten Ordner und wie weitere eingehängt werden.
- **Abhängigkeiten:** ENG-006, ENG-014, MDL-003, CMD-001
- **Quelle:** Präzisierung (p) · Spec v1.3 · Bezug zur Referenz: APP-020

### START-004 — Leere Ansichten nennen den nächsten Schritt
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Jede Ansicht ohne Inhalt MUSS in einem Satz sagen, was fehlt, und die Aktion anbieten, die es behebt.
- **Akzeptanzkriterien:**
  - AK1: Dashboard, Parameter, Modelle und Engines zeigen im leeren Zustand je einen Satz und mindestens eine Schaltfläche, die zur behebenden Aktion führt.
  - AK2: Keine dieser Ansichten zeigt im leeren Zustand nur eine leere Fläche oder eine leere Tabelle.
- **Quelle:** Spec v1.3 (abgeleitet)

### START-005 — Systemprüfung
- **Priorität:** SOLL  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS in der Oberfläche und als Befehl eine Systemprüfung anbieten, die zeigt, ob GPU, Engines, Voraussetzungen, Verzeichnisse, Ports und Schlüsselbund betriebsbereit sind.
- **Akzeptanzkriterien:**
  - AK1: Je geprüftem Punkt steht ein Ergebnis und bei einem Mangel ein Satz zur Abhilfe.
  - AK2: Im Container prüft sie zusätzlich, ob die GPU-Geräte durchgereicht und für den Benutzer des Dienstes zugänglich sind.
  - AK3: Das Ergebnis ist als Text kopierbar und enthält keine Geheimnisse.
  - AK4: Oberfläche und Befehl liefern dasselbe Ergebnis.
  - AK5: Die Prüfung ist gegen eine simulierte Umgebung testbar (keine GPU, nicht beschreibbares Verzeichnis, belegter Port).
- **Abhängigkeiten:** ENG-015, RES-003
- **Quelle:** Spec v1.3 (abgeleitet)

### START-006 — Start für Mitentwickler mit einem Befehl
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das Projekt MUSS den Entwicklungsmodus und die Gesamtprüfung unter Linux mit je einem Befehl starten lassen, für den auf dem Rechner nur Docker nötig ist.
- **Akzeptanzkriterien:**
  - AK1: WENN `tools/dev.sh` ausgeführt wird, DANN laufen Dienst und Oberfläche, und der Befehl nennt die Adresse, unter der die Oberfläche erreichbar ist.
  - AK2: WENN `tools/test.sh` ausgeführt wird, DANN läuft dieselbe Gesamtprüfung wie bisher über `tools/test-container.ps1`.
  - AK3: Beide laufen auf einem Rechner ohne PowerShell, ohne Rust und ohne Node.
  - AK4: Unter Windows bleiben gleichwertige Aufrufe über PowerShell bestehen; die Logik steht nur einmal.
  - AK5: Modellordner lassen sich beim Start des Entwicklungsmodus wie bisher nur lesend einhängen.
- **Abhängigkeiten:** DEV-001, DEV-005
- **Quelle:** Präzisierung (p) · Spec v1.3

## Gestaltung der Oberfläche

Aussehen und Farbschema nach [Spec v1.7](../spec/infvr-v1.7-oberflaechenstil.md) und Entwurf E1 (`design/leinwand/BentoDashboard.dc.html`). Die Anforderungen ändern keine Funktion; sie legen fest, wie vorhandene Inhalte dargestellt werden.

### UI-001 — Helles und dunkles Farbschema
- **Priorität:** MUSS  ·  **Phase:** 8  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS ein helles und ein dunkles Farbschema bieten und in der Vorgabe dem Farbschema des Systems folgen.
- **Akzeptanzkriterien:**
  - AK1: Die Einstellungen bieten „Erscheinungsbild" mit den Werten System, Hell und Dunkel; die Vorgabe ist System.
  - AK2: SOLANGE „System" gewählt ist, zeigt die Oberfläche das Farbschema, das das System meldet, und wechselt ohne Neuladen, WENN sich diese Meldung ändert.
  - AK3: WENN der Benutzer das Erscheinungsbild ändert, DANN wechselt die Oberfläche sofort und ohne Neuladen; gewähltes Preset, ungespeicherte Eingaben und die Position im Terminal bleiben erhalten.
  - AK4: Die Wahl bleibt über Neustarts erhalten und gilt für die Desktop-App und die Oberfläche im Browser desselben Dienstes gleichermaßen.
  - AK5: GEGEBEN eine gespeicherte Wahl, DANN steht das Farbschema fest, bevor die Oberfläche zum ersten Mal zeichnet; das andere Schema blitzt beim Öffnen nicht auf.
  - AK6: Jede Ansicht und jeder Dialog ist in beiden Schemata gestaltet. Farbwerte stehen nur in der Farbdefinition; ein Prüfskript findet in den Ansichten keinen festen Farbwert.
  - AK7: Bedienelemente des Systems innerhalb der Oberfläche (Auswahllisten, Bildlaufleisten) folgen dem gewählten Schema.
- **Details:** Die Terminalausgabe bleibt in beiden Schemata hell auf dunklem Grund. Ob die Web-Ansicht der Desktop-App das Farbschema des Systems meldet, ist bei der Umsetzung zu belegen; meldet sie es nicht, zeigt „System" dort das dunkle Schema, und die Einstellung sagt das.
- **Quelle:** Präzisierung (t) · Spec v1.7 §5

### UI-002 — Bedienelemente heben sich ab, Anzeigen sind flach
- **Priorität:** MUSS  ·  **Phase:** 8  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS Bedienelemente durch Tiefe von reinen Anzeigen unterscheiden.
- **Akzeptanzkriterien:**
  - AK1: Schaltflächen, Auswahllisten, Reiter, wählbare Listeneinträge und die Knöpfe von Schaltern sind erhaben dargestellt (Verlauf, Lichtkante, Rand, Schatten); Eingabefelder und die Spuren von Schaltern sind eingelassen (Rand, Innenschatten).
  - AK2: Kacheln, Überschriften, Beschriftungen, Messwerte, Statusanzeigen, Balken- und Ringanzeigen sowie Ausgaben tragen weder Schatten noch Verlauf.
  - AK3: Kein Element, das sich nicht bedienen lässt, trägt die Darstellung eines Bedienelements; ein Test prüft in jeder Ansicht, dass die Stile für „erhaben" und „eingelassen" nur an bedienbaren Elementen vorkommen.
  - AK4: Jedes Bedienelement unterscheidet sichtbar die Zustände Ruhe, Zeiger darüber, gedrückt, gewählt, Fokus und deaktiviert; ein deaktiviertes Bedienelement ist flach.
  - AK5: Ein gewählter Eintrag ist eingedrückt und getönt dargestellt und trägt seinen Zustand auch für Hilfstechnik (`aria-pressed`, `aria-current` oder `aria-selected`).
- **Quelle:** Präzisierung (t) · Spec v1.7 §2, §4

### UI-003 — Kacheln im Raster und drei Ebenen
- **Priorität:** MUSS  ·  **Phase:** 8  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das Dashboard MUSS seine Inhalte als Kacheln in einem Raster zeigen, und die Oberfläche MUSS mit drei Ebenen auskommen.
- **Akzeptanzkriterien:**
  - AK1: Das Dashboard zeigt je eine Kachel für Server, GPU-Speicher, Auslastung, Temperatur und Leistung, Terminal, Smoke-Test, aktive Parameter und Modell-Endpunkt, soweit die jeweilige Funktion im Produkt vorhanden ist; die Ersteinrichtung (START-003) bleibt als eigene Kachel sichtbar, solange sie nicht erledigt oder ausgeblendet ist.
  - AK2: Das Raster hat ab 1100 px Breite vier Spalten, darunter zwei und unter 640 px eine; bei keiner Breite ab 360 px wird Inhalt abgeschnitten oder die Seite waagerecht verschoben.
  - AK3: Es gibt genau drei Ebenen: Grund, flache Kacheln, erhabene Bedienelemente. Schwebend, also mit Schlagschatten über den Kacheln, sind nur die Leiste der Reiter, Dialoge und aufgeklappte Menüs.
  - AK4: Keine Funktion und kein Inhalt einer Ansicht entfällt durch die Umgestaltung; die vorhandenen Tests der Ansichten bestehen weiter, geändert wird an ihnen nur, was am Aufbau hängt.
  - AK5: Der Auftraggeber hat Bildschirmfotos jeder Ansicht und jedes Dialogs in beiden Farbschemata abgenommen.
- **Details:** AK5 ist nicht automatisch prüfbar und wird als begründete Lücke geführt; das Skript, das die Bildschirmfotos erzeugt, gehört zur Umsetzung.
- **Abhängigkeiten:** START-003, GW-012
- **Quelle:** Präzisierung (t) · Spec v1.7 §2, §6

### UI-004 — Lesbarkeit und Bedienbarkeit in beiden Schemata
- **Priorität:** MUSS  ·  **Phase:** 8  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS in beiden Farbschemata lesbar und mit der Tastatur bedienbar sein.
- **Akzeptanzkriterien:**
  - AK1: Jede Paarung von Textfarbe und Untergrund der Farbdefinition erreicht ein Kontrastverhältnis von mindestens 4,5 zu 1; ein Test rechnet das für beide Schemata nach.
  - AK2: Ränder von Eingabefeldern, Spuren und Knöpfe von Schaltern, Füllungen von Balken- und Ringanzeigen, Statuspunkte und der Fokusrahmen erreichen mindestens 3 zu 1 gegen ihre Umgebung; derselbe Test rechnet das nach.
  - AK3: Jedes Bedienelement ist mit der Tastatur erreichbar und zeigt den Fokus mit einem Rahmen.
  - AK4: Ein Zustand wird nie nur durch Farbe gezeigt; „läuft", Warnungen, Fehler und geänderte Werte tragen zusätzlich Text oder ein Symbol.
  - AK5: Schaltflächen, Auswahllisten und Eingabefelder sind mindestens 40 px hoch, auf dem Dashboard und in Dialogen 44 px; Schalter haben eine Spur von 50 × 30 px und ihre Beschriftung als weitere Zielfläche; Verweise im Fließtext sind ausgenommen. Bedienelemente nur mit Symbol tragen eine Beschriftung für Hilfstechnik.
  - AK6: FALLS das System verringerte Bewegung verlangt, DANN verzichtet die Oberfläche auf Übergänge und Bewegungen.
- **Quelle:** Spec v1.7 §3, §4 (abgeleitet)

### UI-005 — Gestaltung ohne Netz und ohne Mehrlast
- **Priorität:** MUSS  ·  **Phase:** 8  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Gestaltung MUSS ohne Zugriff auf das Netz auskommen und DARF die Reaktionsfähigkeit der Oberfläche NICHT verschlechtern.
- **Akzeptanzkriterien:**
  - AK1: Schriften und Symbole liegen dem Paket bei oder stammen vom System; die Oberfläche lädt für ihre Gestaltung nichts aus dem Netz (DIST-005 AK2 bleibt erfüllt). Mitgelieferte Schriften tragen ihren Lizenztext.
  - AK2: Die Unschärfe hinter schwebenden Flächen ist auf die Leiste der Reiter beschränkt; Dialoge und Menüs sind deckend; FALLS die Web-Ansicht sie nicht unterstützt, DANN ist die Fläche deckend und ihr Inhalt gleich gut lesbar.
  - AK3: Die Leistungsprüfung des Projekts (`tools/leistung.ps1`) besteht mit dem neuen Stil wie zuvor.
- **Abhängigkeiten:** DIST-005, RES-002
- **Quelle:** CLAUDE.md (lokal und privat, sparsam) · Spec v1.7 §3, §7

## Entwicklungsmodus und Vorgehen

### DEV-001 — Entwicklungsmodus im Browser
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS sich für die Entwicklung als eigenständiger lokaler Server starten lassen, über den die Oberfläche in einem beliebigen Browser bedienbar ist.
- **Akzeptanzkriterien:**
  - AK1: WENN Entwicklungsserver und Frontend gestartet sind, DANN sind alle Funktionen (Schema-Ermittlung, Prozessstart, Terminalausgabe, Telemetrie) im Browser nutzbar.
  - AK2: Der Entwicklungsserver bindet nur an die Loopback-Adresse.
  - AK3: Oberfläche und Transportschicht enthalten keine Annahme über das Betriebssystem; der Nachweis erfolgt im MVP unter Linux, auf weiteren Betriebssystemen erst mit DIST-007.
- **Details:** Siehe „Abweichungen" Nr. 11.
- **Quelle:** CLAUDE.md · Spec FR-01, §2.3

### DEV-002 — Gleiche Funktion in Entwicklung und Auslieferung
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS im Entwicklungsmodus und in der ausgelieferten Anwendung dieselbe Oberfläche und dieselbe Anwendungslogik verwenden.
- **Akzeptanzkriterien:**
  - AK1: Die Oberfläche spricht ausschließlich über eine Transportschnittstelle mit der Anwendungslogik; es gibt je Modus genau eine Umsetzung dieser Schnittstelle.
  - AK2: Die Abnahmetests der Oberfläche laufen unverändert gegen beide Modi.
  - AK3: Die Datentypen der Schnittstelle werden aus einer Quelle erzeugt; der Build schlägt fehl, wenn Oberfläche und Anwendungslogik voneinander abweichen.
- **Quelle:** Spec §2.3, FR-01, §6.1

### DEV-003 — Testgetriebene Entwicklung
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Jede Anforderung MUSS durch automatisierte Tests abgesichert sein, die vor der Implementierung geschrieben werden.
- **Akzeptanzkriterien:**
  - AK1: Zu jedem Akzeptanzkriterium einer umgesetzten Anforderung existiert mindestens ein automatisierter Test, der dessen Kennung (`<ID>/AK<n>`) trägt.
  - AK2: Keine Funktion wird übernommen, deren Tests nicht zuvor fehlgeschlagen und danach bestanden sind.
  - AK3: Eine simulierte Engine bildet steuerbar nach: gültiges und beschädigtes Schema, verzögerte Bereitschaft, echte Kindprozesse, Absturz mit Exit-Code, Ausgabeflut mit Farbcodes und Wagenrückläufen sowie beide Formen der Parameterübergabe (Kommandozeile und Konfigurationsdatei).
  - AK4: Die Tests der Kernlogik und der Adapter laufen ohne GPU, ohne Python und ohne installierte Engine in unter 10 s.
  - AK5: Die Kernlogik hat keine Abhängigkeit auf Betriebssystem oder Ein-/Ausgabe.
- **Quelle:** CLAUDE.md · Spec §6, §1.2 Kernziel 5, §2.2

### DEV-004 — Abnahme auf Zielhardware
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** vLLM, Radiance  ·  **Status:** Entwurf
- **Anforderung:** Vor einer Veröffentlichung MUSS das System gegen echte Installationen beider Engines auf der Zielhardware geprüft werden.
- **Akzeptanzkriterien:**
  - AK1: Je Engine sind Registrieren, Schema-Ermittlung, Start bis „bereit", Smoke-Test, Stopp ohne verbleibende Prozesse und Telemetrie nachgewiesen.
  - AK2: Das Ergebnis ist mit Engine-Version und Hardware dokumentiert.
- **Details:** Zielhardware der Spec: AMD Radeon AI PRO R9700.
- **Quelle:** Spec §6.1

### DEV-005 — Linux- und Engine-Tests im Container
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** vLLM  ·  **Status:** Entwurf
- **Anforderung:** Das Projekt MUSS eine Container-Umgebung bereitstellen, in der die Linux-spezifischen Tests und die Tests gegen ein echtes vLLM von jedem Entwicklungsrechner aus laufen.
- **Akzeptanzkriterien:**
  - AK1: Ein einziger Befehl baut die Umgebung und führt die Linux-spezifischen Tests (Pseudo-Terminal, Prozessgruppen, Signale, Hintergrunddienst) darin aus, auch von einem Windows-Rechner aus.
  - AK2: Eine zweite Stufe derselben Umgebung enthält ein echtes vLLM; darin sind Registrieren, Voraussetzungsprüfung und Schema-Ermittlung einschließlich des Wegs über die Hilfeausgabe nachgewiesen.
  - AK3: Beide Stufen benötigen keine GPU.
  - AK4: Die vLLM-Version der zweiten Stufe ist festgeschrieben und wird bewusst angehoben; ein zusätzlicher Lauf gegen die jeweils neueste Version zeigt früh, ob ein Update die Schema-Ermittlung bricht.
- **Details:** Start bis „bereit" und Inferenz mit echtem vLLM sind ohne GPU nicht Teil dieser Tests; dafür gilt DEV-004. Die erste Stufe braucht weder Python noch eine Engine (DEV-003 AK4).
- **Quelle:** Präzisierung (j) (abgeleitet)

## Auslieferung und Technologie

### DIST-001 — Native Linux-Anwendung
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS als installierbare, native Anwendung für Linux auf x86_64 ausgeliefert werden.
- **Akzeptanzkriterien:**
  - AK1: Nach der Installation ist die Anwendung über das Anwendungsmenü startbar und über die Paketverwaltung entfernbar.
  - AK2: Die Anwendung benötigt keine vom Benutzer separat zu installierende Laufzeitumgebung außer den Systembibliotheken der Distribution.
- **Details:** Bezug zur Referenz: NFR-020.
- **Quelle:** CLAUDE.md · Spec Kopf, FR-01

### DIST-002 — Linux-Pakete
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Eine automatisierte Build-Kette MUSS reproduzierbar ein .deb-Paket und ein AppImage erzeugen.
- **Akzeptanzkriterien:**
  - AK1: Beide Formate entstehen bei jedem Release ohne Handarbeit.
  - AK2: Beide starten auf einer frischen Installation einer in der Spec benannten Distribution.
  - AK3: Aus beiden Formaten heraus kann die Anwendung Prozesse des Wirtssystems starten und diese erreichen die GPU-Geräte (`/dev/kfd`, `/dev/dri`, `/dev/nvidia*`).
- **Details:** Ergänzt am 05.12.2026 (abgeleitet, gemessen): Gebaut wird auf der ältesten unterstützten Distribution (Ubuntu 24.04 LTS), weil ein AppImage Bibliotheken der Build-Distribution mit solchen des Systems mischt; auf Debian trixie gebaut, scheitert es unter Ubuntu 24.04 (libgcrypt gegen libgpg-error). „Frische Installation" in AK2 heißt Desktop-Grundausstattung: GTK 3 und die Grafikschicht (Mesa), die AppImages grundsätzlich vom System nehmen; WebKitGTK ist dabei nicht vorinstalliert. Geprüft auf Debian 13 und Ubuntu 24.04 (`tools/package.ps1`).
- **Quelle:** CLAUDE.md · Spec NFR-04

### DIST-003 — Kein gebündelter Browser
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die ausgelieferte Anwendung DARF keine eigene Browser-Laufzeit mitführen und MUSS die Web-Ansicht des Systems verwenden.
- **Akzeptanzkriterien:**
  - AK1: Das Installationspaket enthält weder Electron noch eine andere gebündelte Chromium- oder Node.js-Laufzeit.
- **Details:** Ergänzt am 05.12.2026 (abgeleitet): Das .deb nutzt die WebKitGTK-Bibliothek der Distribution (Paketabhängigkeit). Ein AppImage muss ohne installierte Web-Ansicht starten (DIST-002/AK2) und bringt deshalb die WebKitGTK-Bibliotheken der Build-Distribution mit; es ist dieselbe System-Web-Ansicht, keine eigene Browser-Laufzeit im Sinne von AK1.
- **Quelle:** CLAUDE.md · Spec §2.1, §1.2 Kernziel 3

### DIST-004 — Implementierungssprache
- **Priorität:** MUSS  ·  **Phase:** 1  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendungslogik MUSS in Rust implementiert und zu nativem Code kompiliert sein.
- **Akzeptanzkriterien:**
  - AK1: Kernlogik, Adapter, Entwicklungsserver und Anwendungshülle sind Rust-Pakete eines gemeinsamen Arbeitsbereichs.
- **Quelle:** Spec §2.1 · CLAUDE.md („präferiert Rust oder Go")

### DIST-005 — Lokal und ohne Datenabfluss
- **Priorität:** MUSS  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS alle Daten lokal halten und DARF Verbindungen ins Netz nur für den Bezug und die Aktualisierung einer Engine auf ausdrückliche Aktion des Benutzers sowie für die Suche nach neuen Engine-Versionen nach dessen Zustimmung veranlassen und in der ausgelieferten Anwendung keinen Netzwerkport öffnen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Netzwerkverkehr des Produkts (ohne den der Engine und ohne den Smoke-Test gegen den lokalen Server) über eine Sitzung ohne Engine-Bezug mitgeschnitten wird, DANN enthält er keine Verbindung zu externen Hosts.
  - AK2: Es gibt keine Nutzungsdatenerhebung. Für das Produkt selbst gibt es keine selbsttätige Prüfung auf Aktualisierungen; für Engines nur nach Zustimmung des Benutzers (ENG-019), in der Vorgabe nicht.
  - AK3: GEGEBEN die ausgelieferte Anwendung in der Vorgabe, DANN lauschen weder Oberfläche noch Hintergrunddienst auf einem TCP-Port. Ausnahmen, beide nur an der Loopback-Adresse: der vom Benutzer eingeschaltete Modell-Endpunkt (GW-001) und der Server-Modus des Container-Wegs (DIST-012).
  - AK4: GEGEBEN ein Rechner ohne Netzverbindung mit installierter Engine und Modellen im lokalen Cache, DANN sind alle Funktionen außer ENG-014 und ENG-008 nutzbar.
  - AK5: Vor einem Bezug oder einer Aktualisierung nennt die Oberfläche die Quelle, von der geladen wird.
- **Details:** Bezug zur Referenz: NFR-002, NFR-003, APP-025. Nachweis (05.12.2026): Die Ende-zu-Ende-Prüfung der gebauten App läuft in einem Container ohne Netz (AK4); eine Sitzung mit Start, Registrieren, Serverstart, Smoke-Test und Leerlauf wird mit `strace` über alle Prozesse mitgeschnitten, erlaubt sind nur Loopback und lokale Sockets (AK1, AK2). Jede Variante eines Rezepts nennt ihre Quelle (`source`), die vor dem Bezug angezeigt wird (AK5).
- **Quelle:** CLAUDE.md · Spec NFR-03, FR-01

### DIST-006 — Leistungsziele
- **Priorität:** SOLL  ·  **Phase:** 3  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die in den Einzelanforderungen genannten Grenzwerte bei jedem Release automatisiert nachweisen.
- **Akzeptanzkriterien:**
  - AK1: Gemessen werden mindestens: Speicherbedarf (RES-001), Suchzeit (FLAG-003), Schema aus dem Zwischenspeicher (ENG-011), Bündelung der Ausgabe (TERM-001).
  - AK2: Ein Überschreiten lässt den Build fehlschlagen.
  - AK3: Nach einem Kaltstart (einschließlich Start des Hintergrunddienstes) ist die Oberfläche in höchstens 3 s bedienbar.
- **Details:** Umsetzung (05.12.2026, abgeleitet): `tools/leistung.ps1` misst Suche, Schema-Zwischenspeicher und Bündelung; `tools/package.ps1` misst zusätzlich Speicher und Startzeit an der gebauten App und schreibt alle Werte nach `dist/leistung.txt`. Jeder Messtest scheitert bei Überschreitung und bricht damit die Kette ab. Der Grenzwert in AK3 ist abgeleitet: gemessen 0,8 s unter Xvfb ohne GPU, mit Reserve für langsamere Rechner; vom Auftraggeber zu bestätigen.
- **Abhängigkeiten:** RES-001, FLAG-003, ENG-011, TERM-001
- **Quelle:** CLAUDE.md („performant") · abgeleitet

### DIST-007 — macOS und Windows
- **Priorität:** SOLL  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS als installierbare, native Anwendung auch für macOS und Windows ausgeliefert werden.
- **Akzeptanzkriterien:**
  - AK1: Je Betriebssystem existiert ein Installationspaket (macOS: `.dmg`, Windows: `.msi`).
  - AK2: Engines, die auf dem jeweiligen System nicht nativ laufen, sind über eine Laufzeitumgebung nach ENG-010 steuerbar.
- **Details:** Von MUSS auf SOLL gesetzt: Der Auftraggeber nutzt Linux; die anderen Betriebssysteme sind nur für die Open-Source-Gemeinschaft von Belang und vorerst nachrangig. Im MVP gilt lediglich, dass die Kernlogik keine Abhängigkeit auf das Betriebssystem hat (DEV-003 AK5).
- **Abhängigkeiten:** ENG-010
- **Quelle:** CLAUDE.md · Spec §7 Phase 4 · Präzisierung

## Installationswege

Drei Wege führen zur laufenden Anwendung: `.deb`, AppImage und Container. Aufbau und Begründung stehen in [`spec/infvr-v1.4-installationswege.md`](../spec/infvr-v1.4-installationswege.md).

### DIST-008 — Veröffentlichung einer Version
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Version markiert wird, MUSS ein automatischer Ablauf aus demselben Quellstand `.deb`, AppImage, Compose-Datei, Prüfsummen und Container-Image bauen, prüfen und unter gleichbleibenden Namen veröffentlichen.
- **Akzeptanzkriterien:**
  - AK1: Jede Veröffentlichung enthält `infvr_amd64.deb`, `InfVR-x86_64.AppImage`, `compose.yaml` und `SHA256SUMS` sowie dieselben Pakete mit Versionsnummer im Namen; das Image trägt die Versionsnummer und `latest`.
  - AK2: Die Adressen der Form `…/releases/latest/download/<Name>` führen immer zur neuesten Veröffentlichung.
  - AK3: Veröffentlicht wird nur, wenn Gesamtprüfung und Ende-zu-Ende-Prüfung der Pakete bestanden sind.
  - AK4: FALLS die Versionsmarke nicht zur Version des Quellstands passt, DANN bricht der Ablauf ab, bevor etwas veröffentlicht ist.
  - AK5: Der Ablauf ist lokal als Trockenlauf ausführbar, der alle Ergebnisse baut und benennt, ohne etwas hochzuladen; der Trockenlauf prüft Namen und Prüfsummen.
  - AK6: Die Prüfsummen in `SHA256SUMS` stimmen mit den veröffentlichten Dateien überein.
- **Details:** Der Ablauf nutzt die vorhandenen Skripte für Prüfung und Paketbau. Veröffentlichen selbst (Hochladen) ist ohne Rechte am Repository nicht testbar; dafür gilt der Trockenlauf.
- **Abhängigkeiten:** DIST-002
- **Quelle:** Präzisierung (q) · Spec v1.4

### DIST-009 — Installation als `.deb`
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das veröffentlichte `.deb` MUSS sich mit dem Paketwerkzeug des Systems in einem Schritt installieren, aktualisieren und entfernen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN `apt install ./infvr_amd64.deb` auf einer frischen unterstützten Distribution ausgeführt wird, DANN sind alle Abhängigkeiten aufgelöst und die Anwendung startet aus dem Anwendungsmenü und als `infvr`.
  - AK2: WENN eine neuere Version darüber installiert wird, DANN bleiben Presets, Katalog, Einstellungen und bezogene Engines erhalten.
  - AK3: WENN das Paket entfernt wird, DANN bleiben die Daten des Benutzers bestehen; die Installationsanleitung nennt ihre Orte.
- **Abhängigkeiten:** DIST-002, DIST-008
- **Quelle:** Präzisierung (q) · Spec v1.4

### DIST-010 — AppImage ohne Installation
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das veröffentlichte AppImage MUSS ohne Installation und ohne Administratorrechte starten.
- **Akzeptanzkriterien:**
  - AK1: WENN die Datei ausführbar gemacht und gestartet wird, DANN läuft die Anwendung; weitere Schritte sind nicht nötig.
  - AK2: FALLS FUSE fehlt, DANN startet die Anwendung mit `--appimage-extract-and-run`; die Fehlersuche nennt das in einem Satz.
  - AK3: WENN die Datei durch eine neuere ersetzt wird, DANN bleiben Presets, Katalog, Einstellungen und bezogene Engines erhalten.
  - AK4: WO der Benutzer es wählt, trägt sich die Anwendung in das Anwendungsmenü ein und auf Wunsch wieder aus; ohne diese Wahl schreibt sie nichts außerhalb ihrer eigenen Verzeichnisse.
- **Abhängigkeiten:** DIST-002, DIST-008
- **Quelle:** Präzisierung (q) · Spec v1.4

### DIST-011 — Container-Image der Anwendung
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das Projekt MUSS ein Container-Image veröffentlichen, das die Anwendung im Server-Modus enthält, aber keine Engine, und mit dem Engines über die Anwendung in ein Datenvolumen bezogen werden.
- **Akzeptanzkriterien:**
  - AK1: Das Image enthält keine Engine und kein Python-Paket einer Engine; es enthält die Werkzeuge, die die mitgelieferten Rezepte zum Bezug brauchen. Ausgenommen sind Varianten, die aus dem Quellcode mit der Werkzeugkette einer GPU bauen (Radiance aus dem Quellcode, Spec v1.5 §4); im Image ist für sie die vorgebaute Variante vorgesehen.
  - AK2: Dienst und Engine laufen im Container nicht als root.
  - AK3: Der Container startet ohne Netz und ohne GPU und meldet über seine Zustandsprüfung, wenn er bereit ist.
  - AK4: WENN eine Engine über die Anwendung bezogen wurde und das Image durch ein neueres ersetzt wird, DANN ist die Engine weiter registriert und startbar.
  - AK5: Die Größe des Image ist gemessen und liegt unter 400 MB.
- **Details:** Gemeint ist die Anwendung im Container. Die Engine in einem eigenen Container zu steuern, bleibt ENG-010. Der Wert in AK5 ist ein Ziel und zu messen.
- **Abhängigkeiten:** DIST-012, ENG-014
- **Quelle:** Präzisierung (q) · Spec v1.4

### DIST-012 — Server-Modus
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS sich als ein einzelnes Programm ohne Fenster starten lassen, das Hintergrunddienst und Oberfläche über einen Port bereitstellt.
- **Akzeptanzkriterien:**
  - AK1: WENN das Programm gestartet ist, DANN liefert ein Port die Oberfläche und deren Schnittstelle zum Dienst; ein zweiter Prozess für die Oberfläche ist nicht nötig.
  - AK2: Die Oberfläche ist in das Programm eingebaut; zum Start sind weder Quellcode noch ein Build noch Node nötig.
  - AK3: Alle Funktionen der Oberfläche sind im Browser nutzbar wie im Fenster der Desktop-Pakete.
  - AK4: WENN der Browser-Tab geschlossen wird, DANN läuft ein gestarteter Server der Engine weiter; das Wiederöffnen zeigt dieselbe Instanz mit ihrem Ausgabeverlauf (PROC-012).
  - AK5: Ohne ausdrückliche Angabe bindet das Programm nur an die Loopback-Adresse.
  - AK6: Server-Modus, Entwicklungsmodus und Desktop-Pakete verwenden dieselbe Oberfläche und dieselbe Logik.
- **Details:** Fortführung des Entwicklungsservers (DEV-001). Ausnahme zu DIST-005 AK3, dort vermerkt. Im Container muss das Programm an die Adresse des Containers binden; die Beschränkung auf den eigenen Rechner leistet dann die Compose-Datei (DIST-013 AK3).
- **Abhängigkeiten:** DEV-001, PROC-012, DIST-015
- **Quelle:** Spec v1.4

### DIST-013 — Compose-Datei mit Profilen
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das Projekt MUSS eine Compose-Datei veröffentlichen, die ohne Änderung startbar ist und in der der GPU-Hersteller als Profil gewählt wird.
- **Akzeptanzkriterien:**
  - AK1: WENN `docker compose --profile <amd|nvidia|cpu> up -d` mit der unveränderten Datei ausgeführt wird, DANN ist die Oberfläche unter `http://127.0.0.1:8787` erreichbar.
  - AK2: Modellordner, Hugging-Face-Cache, Ports und Ort der Daten sind über Variablen einstellbar (`INFVR_MODELLE`, `INFVR_HF_CACHE`, `INFVR_PORT`, `INFVR_MODELL_PORT`, `INFVR_DATEN`); jede hat eine Vorgabe, mit der der Start gelingt.
  - AK3: Alle veröffentlichten Ports sind an `127.0.0.1` gebunden.
  - AK4: Modellordner des Rechners sind nur lesend eingehängt.
  - AK5: Jedes Profil ist formal gültig (`docker compose config`); das Profil `cpu` ist in der Gesamtprüfung gestartet.
  - AK6: WENN der Container mit durchgereichten GPU-Geräten startet, DANN hat der Benutzer des Dienstes Zugriff auf sie, ohne dass der Anwender Gruppennummern ermittelt oder einträgt.
  - AK7: Der GPU-Zugriff der Profile `amd` und `nvidia` ist auf Zielhardware nachgewiesen (DEV-004).
- **Details:** AK6 wird gegen nachgebildete Gerätedateien mit fremden Gruppennummern geprüft. Die Schalter je Profil sind an der Dokumentation der Engines zu belegen (Spec v1.4 §5.2, §9).
- **Abhängigkeiten:** DIST-011, DEV-004
- **Quelle:** Präzisierung (q) · Spec v1.4

### DIST-014 — Daten und Geheimnisse im Container
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Im Container MUSS das System alle Daten unter einem einzigen Verzeichnis halten und Geheimnisse nur von außen entgegennehmen, ohne sie zu speichern.
- **Akzeptanzkriterien:**
  - AK1: Konfiguration, Engines, Zwischenspeicher und Protokolle liegen unter `/daten`; außerhalb davon und der eingehängten Ordner schreibt die Anwendung nichts Bleibendes.
  - AK2: Das Layout unter `/daten` entspricht dem der Desktop-Pakete; Presets und Katalog aus einem Desktop-Verzeichnis sind im Container lesbar.
  - AK3: Ein Geheimnis aus einer Umgebungsvariable oder einer eingehängten Geheimnis-Datei erreicht die Umgebung des Engine-Prozesses.
  - AK4: Kein Geheimnis steht in Presets, Katalog, Einstellungen oder Protokollen (MDL-002 AK1, AK3).
  - AK5: Ein in der Oberfläche eingegebenes Geheimnis gilt nur, solange der Container läuft; die Oberfläche sagt das bei der Eingabe.
- **Details:** Im Container gibt es keinen Schlüsselbund; MDL-002 AK4 gilt, das Geheimnis wird nicht ersatzweise im Klartext gespeichert.
- **Abhängigkeiten:** MDL-002
- **Quelle:** Spec v1.4

### DIST-015 — Schutz des Server-Modus
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server-Modus MUSS Anfragen abweisen, die nicht vom eigenen Rechner und der eigenen Oberfläche stammen, und für jede weitere Freigabe einen Zugangsschlüssel verlangen.
- **Akzeptanzkriterien:**
  - AK1: FALLS `Host` oder `Origin` einer Anfrage nicht zu den erlaubten Namen gehört (Vorgabe: `127.0.0.1` und `localhost` mit dem eigenen Port), DANN wird sie abgewiesen; das gilt auch für den Kanal der Terminalausgabe.
  - AK2: GEGEBEN ein gesetzter Zugangsschlüssel (`INFVR_ZUGANG`), DANN erhält eine Anfrage ohne ihn keine Daten und löst keine Aktion aus.
  - AK3: FALLS das Programm an eine andere als die Loopback-Adresse bindet und kein Zugangsschlüssel gesetzt ist, DANN gibt es beim Start eine deutliche Warnung aus.
  - AK4: Der Zugangsschlüssel steht weder in Protokollen noch in der Oberfläche im Klartext.
  - AK5: Programme, die das Produkt startet (Engines, Befehle eines Rezepts, Hilfsprozesse), erhalten den Zugangsschlüssel nicht in ihrer Umgebung.
- **Details:** Wer die Oberfläche erreicht, kann Programme starten. AK3 trifft im Container immer zu, weil das Programm dort an die Adresse des Containers bindet; die Warnung entfällt dort, wenn die Compose-Datei unverändert an `127.0.0.1` veröffentlicht, was das Programm nicht erkennen kann. Die Umsetzung legt fest, wie der Container das mitteilt, und dokumentiert es.
- **Abhängigkeiten:** DIST-012
- **Quelle:** Spec v1.4 (abgeleitet)

### DIST-016 — Einheitliche Konfiguration aller Wege
- **Priorität:** SOLL  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Alle Programme des Produkts MÜSSEN dieselben Namen für Verzeichnisse und Schalter verwenden und sie selbst auskunftsfähig machen.
- **Akzeptanzkriterien:**
  - AK1: `INFVR_CONFIG_DIR`, `INFVR_DATA_DIR`, `INFVR_CACHE_DIR` und `INFVR_STATE_DIR` wirken in jedem Programm und auf jedem Installationsweg gleich.
  - AK2: Jedes Programm nennt mit `--help` seine Schalter samt zugehöriger Variable und mit `--version` seine Version.
  - AK3: Die Installationsanleitung enthält die Tabelle der Variablen genau einmal; ein Prüfskript stellt fest, dass jede dort genannte Variable im Programm vorkommt und umgekehrt.
- **Quelle:** Spec v1.4 (abgeleitet)

### DIST-017 — Dienst einer älteren Version ersetzen
- **Priorität:** SOLL  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS nach einer Aktualisierung noch der Hintergrunddienst der vorherigen Version läuft, MUSS die Oberfläche anbieten, ihn durch den der neuen Version zu ersetzen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN kein laufender Server, WENN das Angebot angenommen wird, DANN endet der alte Dienst, der neue startet und die Oberfläche ist mit ihm verbunden.
  - AK2: GEGEBEN ein laufender Server, DANN weist die Oberfläche vor dem Ersetzen darauf hin, dass der Server dabei endet, und ersetzt erst nach Bestätigung.
  - AK3: Ohne Annahme des Angebots bleibt der alte Dienst unberührt; die Oberfläche arbeitet nicht gegen ihn (PROC-012 AK6).
- **Abhängigkeiten:** PROC-012
- **Quelle:** Spec v1.4 (abgeleitet)
