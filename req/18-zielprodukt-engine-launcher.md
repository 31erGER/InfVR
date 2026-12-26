# 18 — Zielprodukt: Steuerzentrale für vLLM und Radiance (InfVR)

Diese Datei beschreibt das **zu bauende Produkt**. Die Dateien 01–17 beschreiben den Referenzumfang von LM Studio; welche Teile davon für das Ziel gelten, steht in `19-zielabgleich.md`.

Präfixe: `ENG` (Engine-Anbindung), `PROC` (Prozesssteuerung), `FLAG` (Parameter-Oberfläche), `CMD` (Presets), `TERM` (Terminalausgabe), `RES` (Ressourcen, Telemetrie, Fehlertoleranz), `MDL` (Modelle und Zugangsdaten), `SMK` (Smoke-Test), `GW` (Modell-Endpunkt und Modellwechsel auf Anfrage), `START` (Inbetriebnahme), `UI` (Gestaltung der Oberfläche), `DEV` (Entwicklungsmodus und Vorgehen), `DIST` (Auslieferung, Installationswege und Technologie), `DL` (Empfehlungsliste und Downloads), `CTL` (Steuerschnittstelle über HTTP).

## Quellen und ihr Rang

| Kürzel | Quelle | Rang |
|---|---|---|
| **Spec** | [`spec/infvr-v1.0.md`](../spec/infvr-v1.0.md) — Requirements- und Architekturspezifikation, Draft v1.0 | maßgeblich; bei Widerspruch geht sie den übrigen Quellen vor |
| **CLAUDE.md** | Zielvorstellung im Projektstamm | Ausgangspunkt; von der Spec präzisiert und teils eingeschränkt |
| **REQUEST** | `REQUEST_TO_SPEC.md` — alle Einstellungen der Engine sollen sichtbar sein; die Oberfläche darf von LM Studio abweichen | ergänzend |
| **Präzisierung** | Aussagen des Auftraggebers vom 04.12.2026: (a) lose Kopplung heißt auch, nach neuen Parametern zu suchen und sich an Engine-Updates anzupassen; (b) Radiance läuft als kompiliertes Programm bzw. Container; (c) es besteht keine Bindung an eine Radiance-Version, bisher wird LM Studio genutzt; (d) die lokale Ausführung erfolgt unter Linux, andere Betriebssysteme sind vorerst nachrangig und nur für die Open-Source-Gemeinschaft von Belang; (e) die App darf Engines zum Download anbieten, ähnlich wie LM Studio seine Backends; (f) es soll eine Prüfung der Voraussetzungen (z. B. Python) mit Installationshinweisen geben, falls etwas fehlt oder veraltet ist; (g) Radiance soll kompiliert und performant laufen; (h) mehrere Server sind vorerst nicht vorgesehen; (i) das Schließen der App wird mit einer Warnung quittiert, der Server darf weiterlaufen, das Schließen der Oberfläche spart Ressourcen, und beim Wiederöffnen zeigt die Oberfläche dieselbe Instanz; (j) echtes vLLM läuft im Entwicklungsprojekt höchstens im Container, für Tests genügt das; (k) Rezeptdateien als Vorlagen sind gewünscht, sollen aber über die Oberfläche verwaltet werden; (l) Grenzen für Protokolle und Verlauf sollen im Einstellungsbereich bearbeitbar sein, in greifbaren Größen wie einer Zeilenzahl; (m) holt ein zweites Öffnen das bestehende Fenster nach vorn, ist das in Ordnung; (n) das Änderungsdokument v1.1 ist abgenommen. Vom 07.12.2026: (o) die Anwendung soll einen Modellkatalog führen, in dem der Benutzer auf Modelle auf dem Datenträger zeigen kann. Vom 09.12.2026: (p) die Inbetriebnahme ist zu kompliziert erklärt und soll einfacher und verständlicher werden; (q) die Installationswege sind `.deb`, AppImage und Container, möglichst einfach und flexibel; das Container-Image bleibt schlank, vLLM und Radiance werden aus der App heraus bezogen; (r) Updates für Engines sollen in der App gesucht und eingespielt werden können; nach einmaliger Zustimmung darf die App selbsttätig danach suchen; (s) es soll immer nur ein Modell geladen sein; eine Anfrage mit einem anderen Modellnamen soll das laufende Modell entladen und das angefragte laden, etwa über ein als Standard markiertes Preset; der Client läuft auf demselben Rechner; zunächst wird vollständig entladen; (t) die Oberfläche bekommt den Stil des Entwurfs E (Kacheln im Raster, flache Anzeigen, leicht plastische Bedienelemente) mit hellem und dunklem Modus. Vom 13.12.2026: (u) die Arbeit konzentriert sich auf die Weboberfläche, eine native Anwendung folgt später; langfristig bleibt sie aus Leistungsgründen gefordert; (v) ab jetzt wird ein Ordner `decisions` geführt, in dem alle Entscheidungen dokumentiert sind; (w) der Steering-Brief vom selben Tag gilt als Nachsteuerung, aus der Anforderungen und Specs abzuleiten sind; (x) die daraus abgeleiteten Entscheidungen E-001 bis E-015 sind bestätigt und die Specs v1.8 bis v1.11 zur Umsetzung freigegeben; (y) am Zielrechner hängen die Monitore an der R9700, die Kernelversion wird nachgereicht | jünger als die Spec und geht ihr vor, wo beide sich widersprechen |
| **Steering-Brief** | „Project Steering Brief" vom 13.12.2026, vom Auftraggeber mit Gemini erarbeitet und als Nachsteuerung übergeben (Präzisierung (w)); ausgewertet in [Spec v1.8](../spec/infvr-v1.8-nachsteuerung.md) | Richtung und Umfang gelten wie eine Präzisierung. Seine Angaben zu Engines, Modellen und Kernel sind keine Tatsachen, bis sie an Dokumentation oder Installation belegt sind (E-015); wo er bestehenden Grundsätzen widerspricht, gilt die Auflösung in `decisions/` |
| **Entscheidungen** | [`decisions/`](../decisions/index.md), geführt seit dem 13.12.2026 (DEV-008) | halten fest, was entschieden ist und was als Vorschlag noch bestätigt werden muss; wirksam wird eine Entscheidung erst mit dem geänderten Requirement |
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
| 9 | Steuerungsebene ohne Oberfläche: fester Modellname, Leitplanken, Freigabe des GPU-Speichers, Stillstandswächter; Server-Modus ohne Container; Regeln des Vorgehens ([Spec v1.8](../spec/infvr-v1.8-nachsteuerung.md), [Spec v1.9](../spec/infvr-v1.9-steuerungsebene.md)) | Nachsteuerung |
| 10 | Engines im Container, Prüfungen des Rechners, Preset-Vorlagen, Empfehlungsliste und Downloads, ohne Oberfläche ([Spec v1.10](../spec/infvr-v1.10-container-engines-und-downloads.md)) | Nachsteuerung |
| 11 | Steuerschnittstelle über HTTP und Ansichten für die Phasen 9 und 10; erst nach der Freigabe nach DEV-006 ([Spec v1.11](../spec/infvr-v1.11-steuerschnittstelle-und-oberflaeche.md)) | Nachsteuerung |
| 12 | Desktop-Pakete nachziehen (Spec v1.11 §4) | Nachsteuerung |
| 13 | Umbau auf den Hauptzweck: jedes Preset per Modellname erreichbar, Startseite, Einrichtungsassistent, Radiance im Container, llama.cpp für GGUF-Modelle ([Spec v1.12](../spec/infvr-v1.12-umbau-auf-den-hauptzweck.md)), neue Oberfläche mit Umschalter ([Spec v1.13](../spec/infvr-v1.13-neue-oberflaeche.md)) | Umbau |
| 14 | Weitere Laufzeitumgebungen (SSH, WSL2), macOS und Windows; llama.cpp seit dem 17.12.2026 in Phase 13 (E-040) — in Spec v1.0 §7 als „Phase 4", in Spec v1.2 als „Phase 5", bis zum 09.12.2026 hier als Phase 8, bis zum 13.12.2026 als Phase 9, bis zum 17.12.2026 als Phase 13 geführt | nach dem MVP |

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
| §7 Phase 4 (hier Phase 14) | ENG-010, DIST-007; der Container als Laufzeit ist nach Phase 10 vorgezogen (ENG-025) |
| Spec v1.2 Modellkatalog | MDL-003 bis MDL-017 |
| Spec v1.3 Inbetriebnahme | START-001 bis START-006 |
| Spec v1.4 Installationswege | DIST-008 bis DIST-017 |
| Spec v1.5 Engines verwalten | ENG-018 bis ENG-024; geändert: ENG-008, DIST-005 |
| Spec v1.6 Modellwechsel | GW-001 bis GW-014, CMD-008; geändert: PROC-009, PROC-012, ENG-016, DIST-005 |
| Spec v1.7 Oberflächenstil | UI-001 bis UI-005 |
| Spec v1.8 Nachsteuerung | DEV-006 bis DEV-008, DIST-018, DIST-019; geändert: DIST-005, Phase von ENG-010, DIST-007, PROC-004, TERM-004 |
| Spec v1.9 Steuerungsebene | GW-016 bis GW-022, PROC-014; geändert: GW-007, RES-003 |
| Spec v1.10 Container-Engines und Downloads | ENG-025 bis ENG-030, START-007, CMD-009, DL-001 bis DL-010; geändert: ENG-010, PROC-010 |
| Spec v1.11 Steuerschnittstelle und Oberfläche | CTL-001 bis CTL-003, UI-006 bis UI-008, DIST-020 |
| Spec v1.12 Umbau auf den Hauptzweck | GW-002 bis GW-004, CMD-008, CMD-009, START-003, UI-006, UI-007, UI-009, UI-010, ENG-031, ENG-032 |
| Spec v1.13 Neue Oberfläche | UI-011 bis UI-013; eingeschränkt: UI-002, UI-003, UI-010 |
| nicht in Spec v1.0 | ENG-008, ENG-012 bis ENG-017, PROC-006, PROC-007, PROC-011 bis PROC-013, RES-006, CMD-007, DEV-005 (Folgen der Präzisierungen, siehe Spec v1.1); PROC-004, TERM-004 (zurückgestellt) |

## Abweichungen, Lücken und Risiken

Punkte, an denen die Spec von anderen Quellen oder von recherchierten Fakten abweicht oder etwas offen lässt. Die Anforderungen unten sind so formuliert, dass sie unter jeder Auflösung gelten; die Spec sollte die Punkte vor Phase 2 klären.

1. **Radiance ist kein Python-Paket** — vom Auftraggeber am 04.12.2026 bestätigt: Radiance läuft als kompiliertes Programm bzw. Container. Die Spec behandelt Radiance dagegen als „vLLM-Derivat" mit Python-Interpreter und `argparse`-Introspektion. Die daraus nötigen Änderungen an der Spec stehen im nächsten Abschnitt. Das README eines Forks von `StillDeadcode/radiance` (Stand 1.6.0, 14.10.2026) beschreibt dagegen einen eigenständigen, kompilierten Server in C++ und HIP: Start `radiance --model <.rad | HF-Repo-ID | Checkpoint-Ordner> --port <n> [flags]`, Installation per Container-Image oder Quellcode-Build, eigenes Containerformat `.rad` mit Konverter. Viele Flags heißen wie bei vLLM (`--max-model-len`, `--max-num-seqs`, `--kv-cache-dtype`), andere sind eigen (`--tp`, `--gpu-headroom-mib`). Folgen, falls das für die eingesetzte Radiance-Version zutrifft:
   - `python_executable` und Python-Introspektion (Spec §3.1, FR-02, FR-03) greifen für Radiance nicht; der Weg über die Hilfeausgabe ist dort der einzige. Laut Anleitung liefert `radiance --help` „das vollständige Schema"; dessen Format ist nicht dokumentiert.
   - Das Container-Image ist der erstgenannte Installationsweg, der Container-Treiber war zunächst nach dem MVP eingeplant (ENG-010) und ist seit dem 13.12.2026 Phase 10 (ENG-025).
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
23. **Web zuerst (13.12.2026).** Die Spec nennt die native Anwendung als Auslieferungsform (DIST-001, DIST-002). **Entschieden** (Präzisierung (u), E-001): Neue Funktionen werden zuerst im Server-Modus mit der Oberfläche im Browser abgenommen (DIST-018); die Desktop-Pakete bleiben erhalten, werden bis Phase 12 nicht erweitert und dann nachgezogen (DIST-020). Weil Engine-Container vom Rechner aus gestartet werden, wird der Server-Modus auch ohne Container ausgeliefert (DIST-019).
24. **Leitplanken gegen die unveränderte Durchleitung (13.12.2026).** Der Steering-Brief verlangt, Anfragen zu korrigieren und Schleifen abzubrechen; GW-007 und CLAUDE.md verlangen die unveränderte Durchleitung. **Aufgelöst (E-007, vom Auftraggeber am 13.12.2026 bestätigt):** Die unveränderte Durchleitung bleibt die Vorgabe; ein Regelsatz wirkt nur an Presets, an denen der Benutzer ihn anwendet, nur in benannten Feldern, und jede Wirkung ist als Ereignis und Kopfzeile sichtbar (GW-018 bis GW-021). GW-007 AK1 nennt die Ausnahme.
25. **Empfohlene Downloads heben ein Nicht-Ziel teilweise auf (13.12.2026).** Bisher lud das Produkt nie Modelle (PROC-010, Spec §1.3). **Entschieden** (Steering-Brief §4, E-010): Einträge einer gepflegten Empfehlungsliste werden auf ausdrückliche Aktion geladen (DL-001 bis DL-009); eine Modellsuche gibt es weiterhin nicht. DIST-005 nennt die neue Ausnahme.
26. **Wissen über Engines und Modelle im Steering-Brief gegen „keine Engine-Kenntnis im Programm" (13.12.2026).** Der Brief nennt Container-Optionen, Parameterwerte, Sampling-Vorgaben und Prüfungen des Rechners für bestimmte Engines und ein bestimmtes Modell. **Aufgelöst (E-008, vom Auftraggeber am 13.12.2026 bestätigt):** Das Programm setzt nur allgemeine Mechanismen um; das Wissen steht in Rezepten, Vorlagen, Regelsätzen und der Empfehlungsliste, jeweils mit Quelle und Prüfvermerk (ENG-026, ENG-030, CMD-009, GW-018, DL-001).
27. **Ungeprüfte und abweichende Angaben des Steering-Briefs (13.12.2026).** Eine Stichprobe an den Anleitungen ergab: Paiton wird über ein eigenes Startprogramm im Image gestartet, nicht über `vllm serve`, und seine Vorgabe für die Gewichte ist 3 Bit; der Wert `fp16` für den KV-Zwischenspeicher von Radiance kommt in der Hilfeausgabe 2.7.0 nicht vor; `cwsr_enable` und Hänger auf Kernel 7.0.x sind in keiner der beiden Anleitungen belegt; die Sampling-Werte und die Denkstufen für Qwen4 ebenfalls nicht. Vollständige Liste: Spec v1.8 §6. Ungeprüfte Angaben werden gekennzeichnet und blockieren nie (E-015, ENG-030 AK3).
28. **Engines im Container verlangen den Dienst auf dem Rechner (13.12.2026).** Das Container-Image des Produkts (DIST-011) kann keine weiteren Container starten, ohne ihm die Rechte des Rechners zu geben. **Aufgelöst (E-009, vom Auftraggeber am 13.12.2026 bestätigt):** Container-Engines startet nur der Server-Modus ohne Container (DIST-019); die Systemprüfung sagt das, wenn der Dienst selbst im Container läuft (START-007 AK7). Docker Desktop unter Linux reicht die Gerätedateien der GPU nicht durch (beobachtet am 10.12.2026); auch das meldet die Systemprüfung.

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
  - AK4: Engines kommen nur auf ausdrückliche Aktion des Benutzers hinzu (ENG-006, ENG-014); Systempakete, Treiber und GPU-Laufzeiten installiert das Produkt nie selbst (ENG-015); auf ausdrücklichen Klick öffnet es höchstens ein Terminal mit dem im Rezept hinterlegten Befehl, den der Benutzer dort selbst bestätigt (START-008, E-033).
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
- **Anforderung:** Das System MUSS alle engine-spezifischen Einzelheiten hinter einer einheitlichen Adapter-Schnittstelle kapseln und Adapter für vLLM und Radiance mitliefern (weitere: ENG-029, ENG-031).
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
- **Details:** Das Backend ergibt sich aus der installierten Variante der Engine (z. B. ROCm- oder CUDA-Build). Vulkan war im MVP ausdrücklich nicht vorgesehen (Spec §1.3); seit dem 17.12.2026 gibt es dafür llama.cpp (ENG-031, E-040).
- **Quelle:** CLAUDE.md · Spec FR-02, §1.3

### ENG-006 — Engine-Installation registrieren
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS das Registrieren einer vorhandenen Engine-Installation über die Angabe ihres Programms bzw. Interpreters erlauben und die Angabe prüfen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Pfad angegeben wird, DANN erkennt der passende Adapter Engine-Typ, Version und Startbefehl innerhalb von 3 s.
  - AK2: FALLS die Erkennung scheitert, DANN wird die Installation nicht gespeichert und eine Diagnose mit konkreter Ursache angezeigt (z. B. Modul fehlt, falsche Umgebung, Programm nicht ausführbar).
  - AK3: Installationen in virtuellen Umgebungen, in Umgebungen von Paketmanagern und im Systempfad werden gleich behandelt.
  - AK4: Eine kompilierte Engine wird über den Pfad zu ihrem Programm registriert; ein Python-Interpreter ist dafür nicht erforderlich.
  - AK5: Ist der Name einer neuen Installation schon vergeben, bekommt sie eine Nummer dazu; jede Installation ist in der Oberfläche am Namen zu unterscheiden.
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
- **Priorität:** SOLL  ·  **Phase:** 14  ·  **Engine-Bezug:** neutral  ·  **Status:** zurückgestellt
- **Anforderung:** Das System MUSS Engines außer lokal auch in einem Container, über SSH auf einem entfernten Rechner und in einem Linux-Subsystem starten können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Installation mit anderer Laufzeitumgebung, DANN verhalten sich Start, Stopp, Zustand und Terminalausgabe wie bei lokalem Start.
  - AK2: WENN ein Server in einem Container gestoppt wird, DANN ist auch der Container beendet.
  - AK3: Im Container sind die GPU-Geräte der gewählten Plattform verfügbar.
  - AK4: Im MVP ist die Laufzeitumgebung so gekapselt, dass eine weitere ohne Änderung der Kernlogik hinzukommt.
- **Details:** Seit dem 13.12.2026 ist der Container als Laufzeit nach Phase 10 vorgezogen und in ENG-025 bis ENG-029 ausgeführt; AK2 und AK3 werden dort nachgewiesen. Für SSH und Linux-Subsystem bleibt die Anforderung nach dem MVP (Phase 13; in Spec v1.0 als Phase 4 geführt). Gemeint ist die Engine in einem eigenen Container, gesteuert von der App; dass die App selbst als Container läuft, regelt DIST-011. Für das MVP wird Radiance als lokal gebautes Programm betrieben (Quellcode-Build unter Linux laut Anleitung möglich); das Container-Image ist damit keine Voraussetzung (ENG-016). Tests gegen echtes vLLM im Container brauchen diese Anforderung nicht (DEV-005). SSH und Linux-Subsystem dienen Clients unter anderen Betriebssystemen und sind entsprechend nachrangig (DIST-007).
- **Quelle:** Spec §7 Phase 4, §2.2 · Präzisierung · E-029 (Backlog)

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
  - AK2: WENN ein Bezug gestartet werden soll, DANN läuft zuvor die Voraussetzungsprüfung (ENG-015) — bei Container-Varianten einschließlich der Prüfung der Container-Laufzeit (etwa Docker Desktop oder fehlende Rechte, mit Abhilfe in der Vorschau); bei fehlenden Voraussetzungen oder unbrauchbarer Laufzeit startet der Bezug nicht.
  - AK3: SOLANGE der Bezug läuft, erscheint die Ausgabe des Vorgangs wie in TERM-001 und der Vorgang ist abbrechbar; ein Abbruch hinterlässt keine als nutzbar geführte Installation.
  - AK4: WENN der Bezug abgeschlossen ist, DANN ist die Installation geprüft und registriert (ENG-006), ohne dass der Benutzer einen Pfad angeben muss.
  - AK5: Jede so entstandene Installation liegt in einem eigenen Unterverzeichnis und lässt sich vollständig entfernen, ohne andere Installationen oder das System zu berühren.
  - AK6: Die Schritte des Bezugs stehen je Engine in einer lokalen Rezeptdatei, die als Vorlage mitgeliefert wird, der Installationsanleitung der Engine folgt und über die Oberfläche verwaltet wird (ENG-017); das Produkt enthält die Engine nicht.
  - AK7: FALLS ein Rezept scheitert, DANN zeigt das Produkt die Ausgabe des fehlgeschlagenen Schritts, und die Meldung nennt deren letzte Zeile; das manuelle Registrieren einer selbst installierten Engine (ENG-006) bleibt immer möglich.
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
  - AK4: Das Produkt installiert oder ändert keine Voraussetzung selbst und verlangt keine Administratorrechte. Auf ausdrücklichen Klick öffnet es ein Terminal mit dem hinterlegten Installationsbefehl; Passwort und Ausführung liegen dort beim Benutzer (START-008, E-033).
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
  - AK6: Die vorgebaute Variante lädt Versionen, die als Verzeichnis je Architektur veröffentlicht sind, ebenso wie einzeln veröffentlichte Images; sie nennt jeden Abschnitt und zeigt den Fortschritt des Ladens.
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

### ENG-025 — Engine im Container ausführen
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS eine Engine in einem eigenen Container starten, überwachen und beenden können, mit demselben Verhalten wie bei einer lokal installierten Engine.
- **Akzeptanzkriterien:**
  - AK1: Eine Installation trägt die Laufzeit „lokal" oder „Container"; bei „Container" nennt sie das Image und das Kommandozeilenprogramm der Container-Laufzeit (Vorgabe `docker`, wählbar).
  - AK2: Start, Zustände (PROC-003), Bereitschaft, Terminalausgabe (TERM-001) und Stopp verhalten sich wie bei lokalem Start; die Ausgabe des Containers ist die Terminalausgabe.
  - AK3: WENN der Server gestoppt wird, DANN ist der Container beendet und entfernt; es gilt die Frist nach PROC-002, danach wird er hart beendet.
  - AK4: FALLS der Dienst unerwartet endet, DANN endet der Container innerhalb der Frist nach PROC-008; einen dennoch verbliebenen Container mit der Marke des Dienstes entfernt der Dienst bei seinem nächsten Start, bevor er Befehle annimmt.
  - AK5: Der Port der Engine ist nur an der Adresse des Presets erreichbar, in der Vorgabe 127.0.0.1 (PROC-009).
  - AK6: Zu keinem Zeitpunkt laufen zwei Engine-Container des Dienstes; ein Container gleichen Namens aus einem früheren Lauf wird vor dem Start entfernt.
  - AK7: Die Kernlogik kennt die Container-Laufzeit nur über eine Schnittstelle; alle Tests laufen gegen ein simuliertes Laufzeitprogramm ohne Docker.
  - AK8: Das Produkt installiert und ändert die Container-Laufzeit nie; fehlt sie oder ist sie für den Benutzer nicht erreichbar, nennt die Prüfung vor dem Start das mit einem Hinweis.
- **Details:** Gesteuert wird über das Kommandozeilenprogramm der Laufzeit, nicht über deren Socket (E-009). Damit sind ENG-010 AK2 und AK3 für den Container nachgewiesen. Der Dienst läuft dafür auf dem Rechner (DIST-019); aus dem Container-Image des Produkts heraus werden keine Engine-Container gestartet. Ablauf und Aufrufe: Spec v1.10 §2.
- **Abhängigkeiten:** ENG-010, PROC-001, PROC-002, PROC-003, PROC-008, DIST-019
- **Quelle:** Steering-Brief vom 13.12.2026, §2 und §3 · Spec v1.10 · E-009

### ENG-026 — Startoptionen des Containers aus dem Rezept
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Optionen des Containerstarts (Geräte, Gruppen, Einhängepunkte, Netz, Umgebung) aus dem Rezept der Engine und dem Preset bilden und DARF keine davon fest im Programm tragen.
- **Akzeptanzkriterien:**
  - AK1: Das Rezept nennt je Variante Image, Geräte, zusätzliche Gruppen, weitere Optionen, beschreibbare Einhängepunkte und den Port im Container, mit Platzhaltern für Werte des Rechners (Gruppennummer einer Gerätedatei, Render-Gerät der gewählten GPU) und des Presets (Adresse, Port, Verzeichnisse).
  - AK2: Pfade, die ein Preset als Modell oder Datei nennt, werden nur lesend unter demselben Pfad im Container eingehängt, sodass die Werte des Presets unverändert gelten; dasselbe gilt für eine erzeugte Konfigurationsdatei (ENG-012).
  - AK3: Beschreibbar ist im Container nur, was das Rezept ausdrücklich nennt.
  - AK4: Die Vorschau (FLAG-006) zeigt den vollständigen Befehl der Container-Laufzeit, wie er ausgeführt wird; ein Geheimnis erscheint darin nur mit seinem Namen (FLAG-011).
  - AK5: Für jedes mitgelieferte Rezept mit Container-Variante vergleicht ein Test den erzeugten Befehl und die erzeugte Konfigurationsdatei mit hinterlegten Solldateien.
  - AK6: Jedes Argument wird einzeln übergeben, ohne Shell; ein Wert eines Platzhalters kann keine weitere Option einschleusen (wie ENG-014).
  - AK7: FALLS eine im Rezept genannte Gerätedatei fehlt oder für den Benutzer nicht zugänglich ist, DANN nennt die Prüfung vor dem Start (PROC-007) sie mit Abhilfe und startet nicht.
  - AK8: Optionen, die den Container weit öffnen (privilegierter Betrieb, Einhängen des Sockets der Laufzeit), kennzeichnet die Prüfung des Rezepts (ENG-017) als Warnung; die mitgelieferten Rezepte enthalten keine davon.
  - AK9: WO das Preset die GPU über eine Variable der Geräteauswahl wählt (`HIP_VISIBLE_DEVICES`, `ROCR_VISIBLE_DEVICES`, `CUDA_VISIBLE_DEVICES`) und das Rezept das Render-Gerät der gewählten GPU in den Container reicht, zählt die Variable im Container ab 0: Dort ist nur die gereichte GPU sichtbar, und die Vorschau zeigt den Wert, wie er im Container gilt.
- **Details:** Form des Rezepts, Platzhalter und Reihenfolge der Optionen: Spec v1.10 §2.4. AK9 (14.12.2026, abgeleitet): Mit `HIP_VISIBLE_DEVICES=1` reichte das System das zweite Render-Gerät in den Container und setzte dort ebenfalls `1`; im Container gibt es aber nur eine GPU, die Engine fände keine.
- **Abhängigkeiten:** ENG-025, ENG-014, ENG-017, PROC-007
- **Quelle:** Steering-Brief vom 13.12.2026, §3 und §6 · Spec v1.10 · E-008

### ENG-027 — Schema und Version aus dem Image
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Parameter-Schema und Version einer Engine im Container aus dem Image ermitteln, ohne den Server zu starten.
- **Akzeptanzkriterien:**
  - AK1: Die Ermittlung führt den Schema-Befehl des Adapters in einem kurzlebigen Container des Images aus, ohne GPU-Geräte und ohne Netz.
  - AK2: Das Schema wird unter der Kennung des Image-Inhalts zwischengespeichert (ENG-011); ein anderes Image unter derselben Marke führt zu einer neuen Ermittlung.
  - AK3: FALLS das Image bei der Laufzeit fehlt, DANN nennt die Meldung den Bezug; geladen wird nichts von selbst.
  - AK4: Die Adapter für vLLM und Radiance liefern Befehl und Auswertung unverändert für beide Laufzeiten; nur die Ausführung unterscheidet sich.
- **Abhängigkeiten:** ENG-025, ENG-003, ENG-011
- **Quelle:** abgeleitet (ENG-003, lose Kopplung) · Spec v1.10

### ENG-028 — Image beziehen, aktualisieren und zurückgehen
- **Priorität:** SOLL  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS das Image einer Container-Installation auf ausdrückliche Aktion laden und aktualisieren und die vorherige Fassung behalten können.
- **Akzeptanzkriterien:**
  - AK1: Der Bezug einer Container-Variante lädt das Image als Auftrag der Download-Verwaltung (DL-003) und trägt danach die Installation ein.
  - AK2: Die Suche nach einer neueren Fassung folgt ENG-018 und ENG-019; aktualisiert wird nie selbsttätig.
  - AK3: Nach einer Aktualisierung bleibt das vorherige Image erhalten und ist nach ENG-021 wählbar; das Entfernen ist eine eigene Aktion, die den frei werdenden Platz nennt.
  - AK4: Zu jeder Installation ist die Kennung des Image-Inhalts festgehalten; ein Start verwendet dieses Image, bis der Benutzer aktualisiert, auch bei einer beweglichen Marke wie `latest`.
- **Abhängigkeiten:** ENG-014, ENG-018, ENG-019, ENG-021, DL-003
- **Quelle:** abgeleitet · Steering-Brief vom 13.12.2026, §4 · Spec v1.10

### ENG-029 — Engine mit eigenem Startprogramm im Image (Paiton)
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** Paiton  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS eine Engine betreiben können, deren Image ein eigenes Startprogramm mit eigenen Argumenten hat, und diese Argumente als Parameter anbieten.
- **Akzeptanzkriterien:**
  - AK1: Für Paiton gibt es ein mitgeliefertes Rezept mit Container-Variante; nach dem Bezug des Images ist die Installation ohne weitere Angaben startbar.
  - AK2: Die Argumente des Startprogramms erscheinen als Parameter mit Typ, Vorgabe und Beschreibung (FLAG-001 bis FLAG-004); Quelle ist die Hilfeausgabe des Startprogramms im Image.
  - AK3: FALLS das Startprogramm keine auswertbare Hilfe ausgibt, DANN verwendet das System die Parameterliste aus dem Rezept und kennzeichnet diese Parameter als „aus dem Rezept, nicht aus der Engine ermittelt" mit dem Stand der Liste.
  - AK4: Freitext-Argumente (FLAG-008) sind immer möglich; ein Argument, das in keiner Liste steht, verhindert den Start nicht.
  - AK5: Der erzeugte Befehl stimmt mit dem des Startskripts des Anbieters (Aufruf mit `--dry-run`) in Image, Geräten, Gruppen, Optionen, Einhängepunkten und Argumenten überein; abweichen dürfen Name, Marke des Dienstes, Terminal-Option, `--pull never`, die Reihenfolge der Optionen vor dem Image und die Marke des Images, das über seine Kennung festgehalten ist (E-020). Geprüft gegen eine hinterlegte Ausgabe.
  - AK6: Lädt die Engine beim ersten Start Gewichte, gilt PROC-010; die Prüfung vor dem Start nennt Platzbedarf laut Rezept und freien Platz des Zielverzeichnisses.
- **Details:** Geprüft am 13.12.2026 an Anleitung und Startskript (`models/Qwen4-35B-A3B/run-qwen4-35b.sh`): Das Image wird nicht mit `vllm serve` gestartet; sein Startprogramm kennt `--weights 3bit|4bit|3bit-lowrefusal|4bit-lowrefusal` (Vorgabe `3bit`), `--kv`, `--max-model-len`, `--max-num-seqs`, `--thinking`, `--api-key`, `--fast-prefill`, `--prefix-cache`, `--vision`, `--low-ram`, `--vision-max-pixels`. Ungeprüft: ob das Startprogramm `--help` kennt und in welcher Form. Die hinterlegte Ausgabe für AK5 wird am Zielrechner erzeugt (DEV-007). Abweichungen vom Brief: Spec v1.8 §6.
- **Abhängigkeiten:** ENG-025, ENG-026, ENG-027, PROC-010
- **Quelle:** Steering-Brief vom 13.12.2026, §3 A · https://github.com/Eliovp-BV/paiton-vllm-plugin · Spec v1.10 §3

### ENG-030 — Prüfungen des Rechners als Rezeptdaten
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Voraussetzungen, die den Rechner betreffen (Kernel, Modulparameter, Gerätedateien, Gruppen), als Daten im Rezept führen und wie die übrigen Voraussetzungen prüfen.
- **Akzeptanzkriterien:**
  - AK1: Eine Voraussetzung kann außer einem Prüfbefehl (ENG-015) sein: Inhalt einer Datei gegen erlaubte Werte, Kernelversion gegen erlaubte und zu meidende Bereiche, Vorhandensein und Zugriff auf eine Gerätedatei, Mitgliedschaft in einer Gruppe.
  - AK2: Jede Voraussetzung trägt eine Schwere: „blockiert" (Start oder Bezug wird mit Meldung verweigert) oder „Hinweis" (Meldung, nichts wird verweigert).
  - AK3: Jede Voraussetzung nennt ihre Quelle und ob die Angabe geprüft ist; eine ungeprüfte Angabe wirkt höchstens als Hinweis.
  - AK4: GEGEBEN die Voraussetzung „Datei `/sys/module/amdgpu/parameters/cwsr_enable` enthält `1` oder `Y`", WENN die hinterlegte Datei `0` enthält, DANN meldet die Prüfung den Mangel mit dem Abhilfetext des Rezepts.
  - AK5: GEGEBEN die Voraussetzung „Kernel 7.0.x meiden", DANN führt `7.0.3-12-generic` zur Meldung und `7.3.1` und `6.17.0-14-generic` nicht.
  - AK6: Voraussetzungen können für den Start gelten; dann prüft sie auch die Prüfung vor dem Start (PROC-007).
  - AK7: Das Produkt ändert keinen Kernelparameter und keine Gruppenmitgliedschaft; es gibt nur kopierbare Hinweise (ENG-015 AK4).
  - AK8: Jede Prüfart ist gegen hinterlegte Dateien und Ausgaben testbar (ENG-015 AK7).
- **Details:** Die Angaben des Briefs zu `cwsr_enable` (Radiance) und zu Hängern auf Kernel 7.0.x (Paiton) sind in den Anleitungen beider Engines nicht belegt (gelesen 13.12.2026) und werden deshalb als Hinweis ausgeliefert (E-015). Form: Spec v1.10 §5.
- **Abhängigkeiten:** ENG-015, PROC-007
- **Quelle:** Steering-Brief vom 13.12.2026, §0, §3 B und §6 · Spec v1.10 · E-008, E-015

### ENG-031 — llama.cpp als weitere Engine
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS `llama-server` aus llama.cpp als weitere Engine hinter der Adapter-Schnittstelle betreiben können, damit GGUF-Modelle nutzbar sind.
- **Akzeptanzkriterien:**
  - AK1: Der Adapter ermittelt das Parameter-Schema aus der Hilfeausgabe der installierten Version, lokal und im Image; Start, Stopp, Zustand und Terminalausgabe verhalten sich wie bei den übrigen Engines. Argumente, die nur etwas ausgeben oder die die Hilfe als entfernt nennt, erscheinen nicht als Parameter.
  - AK2: Vulkan und ROCm sind eigene Installationen (ENG-005). Das mitgelieferte Rezept bietet beide als veröffentlichtes Image an und empfiehlt unter ihnen Vulkan; jeder erzeugte Befehl ist gegen eine Solldatei geprüft (ENG-026 AK5).
  - AK3: Eine mitgelieferte Vorlage (CMD-009) lagert das Modell vollständig auf die GPU aus. WENN die Einstellungen zulassen, dass ein Teil des Modells auf der CPU rechnet, DANN sagt das die Prüfung vor dem Start als Hinweis und nennt die Einstellung; sie verhindert den Start nicht.
  - AK4: GGUF-Modelle aus dem Modellordner sind mit dieser Engine verwendbar und im Einrichtungsassistenten wählbar; jedes zählt genau einmal, obwohl das Format auch unter den verbreiteten Modelldateien steht (MDL-018 AK5).
  - AK5: Für ein geteiltes Modell genügt die Angabe der ersten Teildatei; im Container sind alle vorhandenen Teile nur lesend eingehängt.
  - AK6: Werte, die mit `-` beginnen, übergibt der Befehl als eigenes Argument (`--threads -1`), weil `llama-server` die Form `--threads=-1` ablehnt; das Einlesen einer Befehlszeile (FLAG-010) versteht beide.
  - AK7: Die Engine bekommt die Modellnamen des Presets als Liste mit Komma (`--alias`, GW-003 AK3), ohne den Pfad des Modells. Ein vorgeschlagener Modellname enthält weder die Endung `.gguf` noch die Nummer der Teildatei.
- **Details:** Geprüft am 17.12.2026 an der Anleitung und am Image `ghcr.io/ggml-org/llama.cpp:server-vulkan-v1.2.0` ohne GPU: Hilfeausgabe, Version (auf der Fehlerausgabe), Start, `/health`, `/v1/models`, Antwort unter beliebigem Modellnamen, Stopp. Veröffentlicht sind Images für Vulkan (322 MB) und ROCm (7,8 GB, gebaut auch für `gfx1201`). Ohne nutzbare GPU rechnet `llama-server` ohne Fehler auf der CPU und sagt es nur in seiner Ausgabe. GGUF-Repositories im Hugging-Face-Cache sind nicht wählbar, nur Dateien. Ungeprüft bis zum Test auf dem Zielrechner: Betrieb beider Images mit echter GPU und die Geräte, die sie dafür brauchen. Form: Spec v1.12 §8.
- **Abhängigkeiten:** ENG-004, ENG-005, ENG-025, ENG-026, ENG-027, MDL-018, CMD-009, GW-003
- **Quelle:** Steering-Brief vom 13.12.2026, §3 C · https://github.com/ggml-org/llama.cpp (`docs/docker.md`, `docs/build.md`, `tools/server/README.md`) · Spec v1.12 §8 · E-040

### ENG-032 — Radiance im Container
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** Radiance  ·  **Status:** Entwurf
- **Anforderung:** Das mitgelieferte Rezept für Radiance MUSS eine Variante mit Laufzeit „Container" enthalten, deren Startoptionen der Anleitung von Radiance entsprechen.
- **Akzeptanzkriterien:**
  - AK1: Der erzeugte Befehl enthält die Optionen der Anleitung: `--init`, `--ulimit memlock=-1`, `--security-opt seccomp=unconfined`, `/dev/kfd`, das Render-Gerät und die Gruppen beider Gerätedateien. Geprüft gegen eine Solldatei (ENG-026 AK5).
  - AK2: Abweichend von der Anleitung veröffentlicht der Start nur den Port an der Adresse des Presets, statt das Netz des Rechners zu öffnen (ENG-025 AK5), und reicht nur die gewählte GPU hinein (ENG-026 AK9).
  - AK3: Die Variante ist die empfohlene, wenn die Container-Laufzeit erreichbar ist und die GPU-Geräte des Rechners durchreicht; sonst ist es die Variante ohne Docker.
  - AK4: Die Variante ohne Docker nennt als Voraussetzung, dass der Dienst genug Speicher sperren darf (Grenze `memlock`), als Hinweis mit Abhilfe.
  - AK5: Ein Preset für Radiance gilt unverändert für beide Varianten.
  - AK6: Bezug und Aktualisierung laden ohne Angabe die neueste veröffentlichte Version; die Installation nennt die Version aus der Marke des Images.
- **Details:** Quellen, gelesen am 17.12.2026: `docs/DOCKER.md` und `deploy/compose/tp1.yaml` des Repositories (Stand 2.10.1). `memlock` braucht laut Anleitung `ngram-placement: ram`; ohne gelockertes `seccomp` fällt Radiance auf langsameres Lesen zurück. Docker Desktop startet Container in einer virtuellen Maschine ohne die GPU des Rechners (START-007). Damit ist E-021 erledigt. Ungeprüft bis zum Test auf dem Zielrechner: Betrieb mit nur einem Render-Gerät statt `/dev/dri`.
- **Abhängigkeiten:** ENG-023, ENG-025, ENG-026, ENG-027, ENG-028, START-007
- **Quelle:** Auftraggeber am 16.12.2026 (`docs/Radiance-auf-Kubuntu-26-einrichten.md`) · https://codeberg.org/StillDeadcode/radiance · Spec v1.12 §6 · E-036

### ENG-033 — Selbstheilung des Endpunkts der Container-Laufzeit
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Image einer Container-Installation im Endpunkt der Laufzeit nicht vorhanden ist, den das Kommandozeilenprogramm der Laufzeit gerade verwendet, DANN MUSS das System nach ihm in den übrigen lokalen Endpunkten derselben Laufzeit suchen und es bei gefundenem Image dort starten, ohne die Konfiguration des Benutzers zu verändern (kein anderer Endpunkt wird aktiv, keine Konfigurationsdatei wird geschrieben). Gilt für den Start, das Registrieren eines Images (ENG-025/AK1) und das Entfernen verbliebener Container (ENG-025/AK4).
- **Akzeptanzkriterien:**
  - AK1: Nur bei `docker` gelten Endpunkte als Kontexte: der Endpunkt `default` (Engine der Distribution) und die unter `~/.docker/contexts/meta` gespeicherten Kontexte (Name und Endpunkt aus der Meta-Datei); der gerade aktive Kontext ist kein Kandidat. Andere Laufzeitprogramme haben keine Kandidaten und werden wie bisher aufgerufen.
  - AK2: Ist das Engine-Image im aktiven Endpunkt nicht vorhanden, fragt das System die Kandidatenendpunkte nacheinander ab (nur lokale Abfragen, ohne Netz) und wählt den ersten, auf dem das Image vorhanden ist; die Meldung des Starts (bzw. der Registrierung) nennt den verwendeten Endpunkt.
  - AK3: Ist das Image auf keinem Endpunkt vorhanden, verweigert der Start wie bisher mit der Meldung, das Image sei nicht vorhanden (ENG-027/AK3); es wird nichts von selbst geladen.
  - AK4: Ist das Image im aktiven Endpunkt vorhanden, werden keine weiteren Endpunkte abgefragt und es erscheint kein Endpunkt in der Befehlszeile (Verhalten wie bisher).
  - AK5: Der Engine-Prozess und alle Steuerungen für ihn (Stopp, Entfernen, Reste beim Dienststart) verwenden denselben Endpunkt, den der Start gewählt hat; er wird nur als Parameter an das Laufzeitprogramm übergeben, nie in die Konfiguration des Benutzers geschrieben.
  - AK6: Das Entfernen verbliebener Container beim Dienststart (ENG-025/AK4) fragt alle Endpunkte ab, damit auch Container, die auf einem anderen Endpunkt verblieben sind, entfernt werden.
- **Details:** Anlass: Ein Rechner mit Docker Desktop wechselte nach dem Neustart den aktiven Kontext zurück auf die virtuelle Maschine, während das Engine-Image in der Engine der Distribution lag; der Start scheiterte, obwohl das Image auf dem Rechner vorhanden war. Die Systemprüfung kennt den Mangel seit E-044 und bietet die Umstellung an; dieser Punkt heilt den Betrieb zusätzlich aus, ohne etwas zu verändern. Die Kontext-Meta-Dateien werden nur gelesen. `podman` hat keine solchen Kontexte und bleibt unverändert. Ungeprüft bis zum Test auf dem Zielrechner: Verhalten von `docker context show` und der Meta-Dateien in den dort eingesetzten Versionen.
- **Abhängigkeiten:** ENG-025, ENG-027
- **Quelle:** Auftraggeber am 22.12.2026 (Fehlanzeige beim Start nach Neustart) · E-047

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
- **Priorität:** KANN  ·  **Phase:** 14  ·  **Engine-Bezug:** neutral  ·  **Status:** zurückgestellt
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
  - AK1: WENN der Prozess unerwartet endet, DANN zeigt der Zustand Exit-Code bzw. Signal und die letzte aussagekräftige Fehlermeldung aus der Ausgabe (auch Zeilen mit Fehlerpräfix wie `E …`; allgemeine Schlusszeilen wie `E no model started` oder Verweise auf das Protokoll verdecken keine vorherige konkrete Fehlermeldung).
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
- **Details:** Diese Anforderung betrifft das Laden durch die Engine. Das Produkt selbst lädt Modelle nur als Eintrag der Empfehlungsliste auf ausdrückliche Aktion (DL-003, seit 13.12.2026); bis dahin galt: nie.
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

### PROC-014 — GPU-Speicher frei vor dem nächsten Start
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Server gestartet werden soll, nachdem ein anderer beendet wurde, MUSS das System warten, bis der GPU-Speicher des beendeten Servers freigegeben ist, bevor es den neuen startet.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Wechsel von A nach B, WENN der Prozess von A beendet ist, die Belegung des GPU-Speichers aber noch über der Schwelle liegt, DANN startet B nicht; sobald sie darunter liegt, startet B.
  - AK2: Die Schwelle ist je GPU die Belegung unmittelbar vor dem Start von A zuzüglich einer einstellbaren Toleranz (Vorgabe 512 MiB).
  - AK3: FALLS die Schwelle innerhalb der Wartefrist (Vorgabe 30 s) nicht erreicht wird, DANN schlägt der Start mit einer Meldung fehl, die Belegung, Schwelle und die zuständige Einstellung nennt; mit der Einstellung „trotzdem starten" wird stattdessen mit einer Warnung gestartet.
  - AK4: Die Prüfung gilt für den Wechsel über den Modell-Endpunkt, den Neustart (PROC-006) und den Start von Hand, sobald in derselben Laufzeit des Dienstes zuvor ein Server beendet wurde; beim ersten Start entfällt sie.
  - AK5: FALLS die Belegung nicht ermittelbar ist, DANN entfällt die Prüfung mit einem Vermerk in der Terminalausgabe; nichts wird blockiert.
  - AK6: Während des Wartens bleibt der Server im Zustand „prüft" (vor dem Prozess, PROC-007), die Terminalausgabe trägt den Vermerk „wartet auf GPU-Speicher"; Dauer und Werte stehen danach ebenda (E-016).
  - AK7: Ein Test mit simulierter Telemetrie führt viele Wechsel aus und prüft, dass nie gestartet wird, solange die Belegung über der Schwelle liegt.
- **Details:** Bisher galt ein Wechsel als sicher, sobald der alte Prozess beendet war (GW-004 AK2); wie schnell der Speicher danach frei ist, war als ungeprüft geführt (Abweichung 20). Quelle der Werte ist die Telemetrie nach RES-003; die Abfrage läuft dafür auch ohne verbundene Oberfläche. Die Vorgaben sind am Zielrechner zu messen (E-011). Ablauf: Spec v1.9 §6.
- **Abhängigkeiten:** PROC-002, PROC-006, RES-003, GW-004
- **Quelle:** Steering-Brief vom 13.12.2026, §2 · Spec v1.9 · E-011

### PROC-015 — Prozessname und Übersicht geladener Dateien und Speicher
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Vorgebaute Engines, die über einen eigenen dynamischen Lader gestartet werden (etwa Radiance ohne Docker), MÜSSEN im Prozessverzeichnis unter dem Namen `InfVR` statt `ld-linux-x86-64.so.2` erscheinen; zudem MUSS die Ansicht „Server“ den Arbeitsspeicherverbrauch (InfVR-Dienst getrennt vom Engine-Prozess mit Aufschlüsselung nach Puffer-, Datei- und gemeinsamem Speicher) sowie die aktuell geladenen und verwalteten Dateien anzeigen.
- **Akzeptanzkriterien:**
  - AK1: Das Startskript der vorgebauten Radiance-Variante startet den Lader über einen sprechenden Link `InfVR` mit `--argv0 InfVR`, sodass `/proc/<pid>/comm` den Namen `InfVR` trägt; bereits früher angelegte Startskripte werden beim nächsten Start selbsttätig angepasst.
  - AK2: Der Befehl `server.inspect` liefert den aktuellen Arbeitsspeicherverbrauch des InfVR-Dienstes und (bei laufendem Server) der Engine-Prozessgruppe (RSS, anonym/Puffer, eingeblendete Dateien, geteilt, gesperrt, Threads) sowie alle erkannten geladenen Modell-, Konfigurations-, Vorlagen-, Protokoll-, Engine- und Statistikdateien samt Größe auf dem Datenträger.
  - AK3: Die Ansicht „Server“ zeigt den aktuellen RAM-Verbrauch im Kopf sowie im Reiter „Dateien“ die nachvollziehbare Speicher-Aufteilung (InfVR vs. Engine) und die Liste aller geladenen und verwalteten Dateien.
- **Abhängigkeiten:** PROC-001, PROC-002, UI-012
- **Quelle:** Auftraggeber vom 21.12.2026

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
  - AK1: WENN ein Suchbegriff eingegeben wird, DANN bleiben nur Flags sichtbar, deren Name, Alias oder Beschreibung ihn enthält – auch in wiederholbaren Abschnitten (ENG-013).
  - AK2: GEGEBEN ein Schema mit mehr als 100 Flags, DANN ist das Ergebnis jeder Eingabeänderung in unter 16 ms berechnet.
  - AK3: WENN „nur geänderte Werte" aktiv ist, DANN sind ausschließlich Flags sichtbar, deren Wert vom Standard der Engine abweicht – einschließlich gesetzter Parameter in wiederholbaren Abschnitten.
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
- **Details:** Kategorien nach dem Gebrauchsfall und der Wirkung (E-048, 23.12.2026): Starten & Erreichen; Kontext & Gedächtnis; Passt es auf die GPU?; Schnelligkeit & Parallelität; Antwortstil & Kreativität; Chat, Werkzeuge & Format; Schneller mit kleinem Entwurfsmodell; Bilder & Ton; Beobachten & Fehler finden; Nicht zugeordnet. Jede Kategorie nennt in der Zuordnungsdatei einen `hint` in einem Satz zur Wirkung ihrer Flags; ohne `hint` bleibt die Kategorie gültig. Siehe „Abweichungen" Nr. 2.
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
- **Anforderung:** Die Oberfläche MUSS Presets anlegen, umbenennen, überschreiben, unter neuem Namen speichern und nach Bestätigung löschen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein gewähltes Preset geändert, aber nicht gespeichert ist, DANN ist es als ungespeichert markiert und die Änderung lässt sich speichern oder verwerfen.
  - AK2: WENN „Speichern unter …" gewählt wird, DANN fragt die Oberfläche nach Name und Modellnamen und legt ein neues Preset mit den angezeigten Werten an; das Original bleibt, wie es zuletzt gespeichert war, und eine Änderung am neuen wirkt nicht darauf.
- **Details:** Bis zum 17.12.2026 hieß die Aktion „Duplizieren" (E-041).
- **Quelle:** Spec §7 Phase 2 (Preset-CRUD) · E-041

### CMD-005 — Presets als lokale Textdateien
- **Priorität:** MUSS  ·  **Phase:** 2  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS jedes Preset als eigene, menschenlesbare Datei im Konfigurationsverzeichnis des Benutzers speichern.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Preset gespeichert wird, DANN liegt eine Textdatei vor, deren Inhalt ohne das Produkt verständlich ist.
  - AK2: Unverändertes erneutes Speichern ändert die Datei nicht (stabile Reihenfolge der Schlüssel), sodass die Dateien unter Versionskontrolle sinnvoll vergleichbar sind.
  - AK3: WENN eine Preset-Datei außerhalb des Produkts geändert oder hinzugefügt wird, DANN übernimmt das Produkt sie beim nächsten Laden.
  - AK4: Die Datei enthält keine geheimen Werte.
  - AK5: Der Ordner der Presets ist einstellbar. WENN er geändert wird, DANN ziehen die vorhandenen Presets dorthin um und dort schon liegende werden übernommen; FALLS dort ein anderes Preset mit derselben Kennung oder demselben Dateinamen liegt, DANN wird die Änderung abgelehnt und nichts verschoben.
  - AK6: FALLS der eingestellte Ordner nicht erreichbar ist, DANN nennt die Oberfläche das, und das System legt ihn nicht von selbst neu an.
- **Details:** Ort in der Vorgabe: `presets/` im Konfigurationsverzeichnis, Format TOML oder JSON. Bezug zur Referenz: APP-024, PRE-004.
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
- **Anforderung:** Die Oberfläche MUSS je Katalogeintrag ein Preset als Standard markieren lassen, mit dem das Modell gestartet wird, wenn kein Preset ausdrücklich gewählt ist. Für die Erreichbarkeit am Modell-Endpunkt ist die Markierung nicht nötig (GW-003).
- **Akzeptanzkriterien:**
  - AK1: Je Katalogeintrag ist höchstens ein Preset als Standard markiert; das Markieren eines anderen hebt die bisherige Markierung auf.
  - AK2: Das Standard-Preset ist in Presetliste und Katalog gekennzeichnet.
  - AK3: WENN im Katalog „Starten" gewählt wird, DANN startet das Standard-Preset des Eintrags; hat der Eintrag nur ein Preset, startet dieses, hat er mehrere ohne Standard, wird eines verlangt.
  - AK4: WENN das Standard-Preset gelöscht wird, DANN hat der Eintrag keines mehr und der Benutzer wird vorher darauf hingewiesen.
  - AK5: Die Markierung steht in der Preset-Datei und bleibt beim Kopieren der Datei erhalten.
- **Abhängigkeiten:** CMD-002, MDL-012
- **Quelle:** Präzisierung (s) · Spec v1.6

### CMD-009 — Preset-Vorlagen
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Vorlagen anbieten, aus denen für ein Modell und eine Installation mit einem Handgriff ein Preset entsteht.
- **Akzeptanzkriterien:**
  - AK1: Vorlagen sind Textdateien außerhalb des Programms, mitgeliefert und vom Benutzer kopier- und änderbar; sie nennen Art der Engine, Parameterwerte, wahlweise einen Regelsatz der Leitplanken (GW-018) und den Eintrag der Empfehlungsliste, zu dem sie gehören.
  - AK2: WENN ein Preset aus einer Vorlage angelegt wird, DANN prüft das System die Werte gegen das Schema der gewählten Installation (FLAG-009); unbekannte Parameter und unzulässige Werte sind am Preset gekennzeichnet und nicht stillschweigend verworfen.
  - AK3: Eine Vorlage kann Werte von einer Tatsache des Rechners abhängig machen (Bildschirm an der gewählten GPU oder nicht); das System wählt die passende Fassung und nennt die Tatsache, die den Ausschlag gab. FALLS sie nicht ermittelbar ist, bleiben die betroffenen Werte ungesetzt.
  - AK4: Werte, die die Vorlage als vorläufig kennzeichnet, trägt das Preset mit diesem Vermerk, bis der Benutzer sie bestätigt oder ändert (DEV-007).
  - AK5: Ein in der Vorlage genannter Regelsatz wird am Preset eingetragen, aber nicht angewandt (GW-018 AK1).
  - AK6: Das entstandene Preset ist ein gewöhnliches Preset (CMD-001); spätere Änderungen der Vorlage wirken nicht darauf.
  - AK7: Für jede mitgelieferte Vorlage vergleicht ein Test die erzeugte Konfigurationsdatei oder den erzeugten Befehl mit einer hinterlegten Solldatei.
  - AK8: Jede Vorlage nennt ihre Quelle und ob ihre Werte geprüft sind; die Abfrage liefert den Vermerk mit.
  - AK9: Eine Vorlage kann sich als Standard-Ziel kennzeichnen (`default_target`). WENN aus ihr ein Preset entsteht und der feste Modellname (GW-016) noch kein Ziel hat, DANN wird das neue Preset sein Ziel, und das Ergebnis nennt das; ein gewähltes Ziel bleibt unverändert.
  - AK10: Ein Preset aus einer Vorlage bekommt den Modellnamen der Vorlage (`model_name`) als Namen am Modell-Endpunkt, sofern er frei ist, sonst einen nach GW-003 AK6.
  - AK11: Eine Vorlage ohne Eintrag der Empfehlungsliste gilt für jedes Modell, das ihre Engine lesen kann; nennt sie keinen Modellnamen, gilt der aus der Modellangabe.
  - AK12: Eine Vorlage kann weitere Fassungen für dasselbe Modell enthalten (`alternatives`), je mit Kennung, Titel, Zweck und abweichenden Werten; jede zählt als eigene Vorlage. Jede mitgelieferte Vorlage nennt ihren Zweck in einem Satz (`purpose`).
- **Details:** AK3 bei mehreren GPUs (14.12.2026, abgeleitet aus E-004): Ohne gewählte Karte gilt die Karte der GPU mit dem ersten Render-Gerät, also der GPU, die auch `{render}` meint; zugeordnet über dieselbe PCI-Adresse in `/dev/dri/by-path`. Der Zielrechner hat zwei Grafikgeräte, deren Nummern von `card*` und `renderD*` gegenläufig sind. AK9 (14.12.2026, E-030): Die mitgelieferten Vorlagen für Radiance tragen die Kennzeichnung, die für Paiton nicht, bis Paiton auf dem Zielrechner stabil läuft. Die Schlüssel der Vorlagen für Radiance sind an der Hilfeausgabe 2.7.0 belegt; ihre Werte stammen seit dem 17.12.2026 aus den Modellkarten und der Anleitung des Auftraggebers (E-037) und gelten bis zu einem Lauf auf dem Zielrechner als ungeprüft. Form: Spec v1.10 §6.
- **Abhängigkeiten:** CMD-001, FLAG-009, DL-001, DEV-007
- **Quelle:** Steering-Brief vom 13.12.2026, §3 und §6 · Spec v1.10 · E-008 · E-030

### CMD-010 — Standard-Templates je Modell
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS zu jedem Modell eine feste Sammlung startbarer Presets aus den Vorlagen (CMD-009) anbieten, die sich nicht überschreiben, sondern nur über „Speichern unter …" abwandeln lassen.
- **Akzeptanzkriterien:**
  - AK1: Zu jedem auffindbaren Modell des Katalogs und jeder Installation, die es lesen kann, gibt es ein Standard-Preset je passender Vorlage: aus den Vorlagen, deren Eintrag der Empfehlungsliste dieses Modell ist (von dort geladen oder gleicher Dateiname), und nur wenn es keine solche gibt, aus denen ohne Eintrag. Bei einer Engine ohne Modellangabe gelten ihre Vorlagen je Installation.
  - AK2: WENN ein Preset unter der Kennung eines Standard-Presets gespeichert oder gelöscht werden soll, DANN lehnt der Dienst ab und nennt „Speichern unter …". Standard-Presets liegen nicht im Ordner der Presets; ihre Kennung ist nach einem Neustart dieselbe, ihre Werte folgen der Vorlage.
  - AK3: Im Editor lassen sich die Werte eines Standard-Presets ändern und so starten; behalten lassen sie sich nur über „Speichern unter …" (CMD-004 AK2). „Speichern" und „Löschen" gibt es dort nicht.
  - AK4: Ein Standard-Preset ist startbar, als Ziel des festen Modellnamens wählbar (GW-016) und unter seinem Modellnamen am Modell-Endpunkt erreichbar, solange kein eigenes Preset diesen Namen trägt; ein eigenes geht immer vor. Tragen mehrere Standard-Presets denselben, gilt er für das erste. Namen, die nur die Engine vorgibt (GW-003 AK7), führen nie zu einem Standard-Preset.
  - AK5: Die Liste wartet nicht auf die Engine: Ist deren Schema noch nicht ermittelt, geschieht das im Hintergrund, und die Standard-Presets erscheinen danach von selbst. Nach einem Neustart des Dienstes sind sie am Modell-Endpunkt erreichbar, ohne dass jemand die Oberfläche öffnet.
  - AK6: Die Ansicht „Templates" zeigt eigene und Standard-Templates getrennt, die Standard-Templates nach Modell gruppiert und als unveränderlich gekennzeichnet; der Editor nennt Zweck, Prüfstand und, eingeklappt, die Quelle.
- **Details:** Ein Standard-Preset entsteht bei jeder Abfrage aus Vorlage, Installation und Modell; es gibt keine Datei, die veralten oder überschrieben werden könnte. Sein Modellname ist der der Vorlage, sonst der aus der Modellangabe.
- **Abhängigkeiten:** CMD-004, CMD-009, GW-003, GW-016, MDL-001
- **Quelle:** Auftraggeber am 17.12.2026 · E-041

### CMD-011 — Templates vergleichen
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche SOLL zwei beliebige Templates (eigene, Standard-Templates oder den aktuellen ungespeicherten Entwurf) direkt nebeneinander vergleichen und ihre Unterschiede hervorheben.
- **Akzeptanzkriterien:**
  - AK1: In der Ansicht „Templates" lässt sich der Vergleich öffnen, sobald mindestens zwei Templates vorhanden sind; links ist das geöffnete Template (einschließlich ungespeicherter Änderungen) vorausgewählt, rechts ein passender Vergleichspartner (bevorzugt ein weiteres Template desselben Modells).
  - AK2: Der Vergleich zeigt Grundlagen (Engine, Modell, Modellnamen, Leitplanke, Schalter), Parameter, Umgebungsvariablen (Geheimnisse nur als Verweis, nie als Wert) und Freitext-Argumente nebeneinander und kennzeichnet abweichende sowie nur einseitig gesetzte Zeilen sichtbar und textlich.
  - AK3: Bei wiederholbaren Abschnitten (z. B. `models[…]`) mit je genau einem Eintrag je Template werden die Parameter über denselben Schlüsselnamen abgeglichen, damit abweichende Abschnittsnamen keine Scheindifferenzen bei gleichen Parameterwerten erzeugen; die Abschnittsnamen selbst stehen im Vergleich.
  - AK4: Der Vergleich lässt sich auf Unterschiede filtern (Vorgabe: nur Unterschiede), nach Parameter- oder Feldnamen durchsuchen, zwischen links und rechts tauschen sowie per Tastatur (`Escape`) schließen.
- **Abhängigkeiten:** CMD-004, CMD-010, ENG-013, UI-012
- **Quelle:** Auftraggeber am 19.12.2026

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
- **Priorität:** KANN  ·  **Phase:** 14  ·  **Engine-Bezug:** neutral  ·  **Status:** zurückgestellt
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
  - AK3: Die Werte werden höchstens einmal pro Sekunde abgefragt. Ausnahme seit Phase 9: Während des Wartens auf die Freigabe des GPU-Speichers (PROC-014) fragt der Dienst alle 250 ms ab (E-016).
  - AK4: Die Abfrage benötigt keine Administratorrechte.
  - AK5: FALLS ein Wert nicht ermittelbar ist, DANN wird er als „nicht verfügbar" angezeigt und nicht als Null.
  - AK6: Die Logik ist gegen eine simulierte Telemetriequelle ohne GPU testbar.
  - AK7: SOLANGE keine Oberfläche verbunden ist, werden keine Telemetriewerte abgefragt. Ausnahmen seit Phase 9: das Warten auf die Freigabe des GPU-Speichers (PROC-014) und der Stillstandswächter, solange eine Anfrage schweigt (GW-022 AK7).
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
- **Details:** Suchtiefe einstellbar, Vorgabe 4 Ebenen. Ein als Modell erkannter Ordner wird nicht weiter durchsucht. AK4: Die Liste des Katalogs nennt die ausgeblendeten Funde mit Ort, die Ansicht „Modelle“ bietet sie unter den Quellen zum Einblenden an (14.12.2026; bis dahin war das Einblenden nur mit bekannter Kennung möglich).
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
  - AK8: Ein direkter Schalter grenzt die Liste auf Modelle ein, für die mindestens eine eingerichtete Engine passend ist; „Filter zurücksetzen" hebt ihn wieder auf.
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

### MDL-018 — Ein Modellordner für alle Engines
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS einen Modellordner führen, der für alle Engines gilt: Es durchsucht ihn und legt Downloads dort ab.
- **Akzeptanzkriterien:**
  - AK1: Der Modellordner ist im Einrichtungsassistenten und in den Einstellungen wählbar; ein Ordner, den es nicht gibt, der nicht lesbar ist oder der selbst ein Modell ist, wird nicht übernommen und der Grund genannt. Einen fehlenden Ordner legt das System auf ausdrücklichen Klick an.
  - AK2: WENN ein Ordner angegeben wird, DANN nennt die Oberfläche sofort die Zahl der gefundenen Modelle je Format und wie viele davon die gewählte Engine lesen kann; ohne Schreibrechte sagt sie, dass Downloads dort nicht gehen.
  - AK3: Je Engine-Art lässt sich ein abweichender Ordner festlegen: Downloads für sie landen dort, und er wird zusätzlich durchsucht. Ohne Angabe gilt der Modellordner.
  - AK4: WENN der Modellordner geändert wird, DANN bleiben vom System geladene Modelle am alten Ort bekannt und verwendbar; verschoben wird nichts.
  - AK5: Verbreitete Modelldateien, die keine eingerichtete Engine liest (etwa GGUF), werden gezählt und geführt, aber keiner Engine zugeordnet. Begleitdateien und weitere Teile eines geteilten Modells zählen nicht als eigene Modelle. Welche Dateien das sind, steht in einer Datendatei mit Quelle.
  - AK6: Ein einzeln eingegebener Pfad wird nur übernommen, wenn dort ein Modell liegt, das die Engine lesen kann, eine Kennung nur in der Form „Anbieter/Modell".
- **Details:** Suchtiefe wie MDL-004. Die Prüfung endet nach 10 Sekunden und nennt dann, dass sie nicht fertig wurde. Anlass: Im Assistenten galt der eingegebene Modellordner ungeprüft als Modell, und der Schritt „Template" übernahm den Pfad als Namen.
- **Abhängigkeiten:** MDL-004, MDL-006, DL-007, START-003
- **Quelle:** Auftraggeber am 17.12.2026 · E-038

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
  - AK1: Die Liste enthält für jedes Preset seinen Modellnamen und alle weiteren Namen, unter denen es erreichbar ist (GW-003). Dateipfade, unter denen eine Engine ihr Modell kennt, führen zwar ebenfalls zum Preset, stehen aber nicht in der Liste. Ist die Kontextlänge eines Presets bekannt (aus `max-model-len` / `ctx-size` oder den Katalogangaben), nennt der Eintrag sie als `max_model_len`, `context_length`, `context_window` und `contextWindow` sowie die maximale Ausgabelänge (aus `max-tokens-cap` / `default-max-tokens` / `n-predict`, sonst konservativ aus der Kontextlänge abgeleitet) als `max_output_tokens`, `max_completion_tokens`, `max_tokens` und `maxTokens`.
  - AK2: Jeder Name der Liste führt als `model` einer Anfrage zum Start bzw. zur Verwendung des zugehörigen Presets.
  - AK4: Für das gerade laufende Preset nennt der Eintrag die effektive Kontextlänge, die die Engine nach dem Laden tatsächlich verwendet (z. B. bei llama.cpp die kleinste `n_ctx` je Slot aus `GET /slots`, auch wenn `--ctx-size` ungesetzt ist und `--fit` sie bestimmt hat), unter allen seinen Namen (Alias, fester Name, `active`); die maximale Ausgabelänge wird daraus abgeleitet, sofern sie nicht ausdrücklich begrenzt ist. Solange kein Server bereit ist (beendet, ladend oder umschaltend), nennt der Eintrag für das zuletzt gestartete Preset und das Ziel des festen Namens die zuletzt gemeldete effektive Länge, statt nichts zu nennen; neue Sitzungen sehen so die echte Grenze und fallen nicht auf einen Standardwert zurück. Nicht laufende Presets nennen weiterhin die aus Preset oder Katalog bekannte Länge; meldet die Engine keine effektive Länge, gilt ebenfalls die bekannte Länge.
  - AK3: Das Abfragen der Liste startet und beendet keinen Server.
- **Abhängigkeiten:** GW-003
- **Quelle:** Spec v1.6 · Spec v1.12 §2 · Bezug zur Referenz: OAI-002

### GW-003 — Modellnamen
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS jedem Preset einen eindeutigen Modellnamen zuordnen, unter dem es am Modell-Endpunkt ohne weitere Einstellung erreichbar ist, und dafür sorgen, dass die Engine eine Anfrage mit diesem Namen annimmt.
- **Akzeptanzkriterien:**
  - AK1: Jedes gespeicherte Preset ist unter seinem Modellnamen erreichbar, auch wenn es mehrere Presets für dasselbe Modell gibt. Der Modellname steht am Preset, ist dort änderbar, und weitere Namen sind eintragbar.
  - AK2: FALLS ein eingetragener Name schon an einem anderen Preset eingetragen ist, DANN verhindert das System das Speichern und nennt beide.
  - AK3: WENN ein Preset über den Modell-Endpunkt gestartet wird, DANN nimmt die Engine Anfragen unter jedem seiner Namen an.
  - AK4: WO die Engine keine zusätzlichen Namen annimmt, ersetzt der Modell-Endpunkt in der Anfrage ausschließlich das Feld `model` durch den Namen, den die Engine kennt.
  - AK5: Der Vergleich der Namen ist genau; es gibt kein Raten ähnlicher Namen.
  - AK6: WENN ein Preset ohne Modellnamen gespeichert wird, DANN vergibt das System einen: aus dem Namen, den die Engine dem Modell gibt (bei einem Pfad aus dessen letztem Teil), sofern er frei ist, sonst aus dem Namen des Presets. Er besteht aus Kleinbuchstaben, Ziffern, Punkt und Bindestrich, ist unter allen Presets und festen Namen eindeutig und ändert sich nicht, wenn das Preset umbenannt wird. Eine Preset-Datei ohne Modellnamen ist unter dem Namen erreichbar, den sie beim Speichern bekäme.
  - AK7: Namen, die nur die Engine vorgibt (Modellangabe, Namen in ihrer Konfiguration), führen ebenfalls zum Preset; ein am Preset eingetragener Name geht vor. Tragen mehrere Presets denselben, gilt das Standard-Preset (CMD-008). Ist keines oder sind mehrere als Standard markiert, antwortet der Endpunkt mit 404 (GW-008 AK1) und nennt die Modellnamen der Presets, die gemeint sein können.
- **Details:** Bei vLLM geschieht AK3 über den Parameter für Modellnamen (`--served-model-name`); ob er mehrere Werte annimmt, ist am Schema zu belegen. Welcher Parameter es ist, liefert der Adapter. Bis zum 17.12.2026 waren nur Standard-Presets erreichbar, je Modell also eines; ein Benutzer konnte damit zwei Einstellungen desselben Modells nicht per Anfrage wechseln (E-034).
- **Abhängigkeiten:** CMD-008, ENG-004
- **Quelle:** Spec v1.6 · Spec v1.12 §2 · E-034

### GW-004 — Wechsel des Modells bei Bedarf
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Anfrage einen Modellnamen nennt, dessen Preset nicht läuft, MUSS das System den laufenden Server beenden, das Preset dieses Namens starten und die Anfrage beantworten, sobald die Engine bereit ist.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN Modell A läuft, WENN eine Anfrage für Modell B eintrifft, DANN erhält der Client die Antwort von B, ohne etwas anderes zu tun, als die Anfrage zu senden.
  - AK2: Zu keinem Zeitpunkt leben zwei Engine-Prozesse; der neue startet erst, wenn der alte gemäß PROC-002 vollständig beendet ist.
  - AK3: GEGEBEN kein Server läuft, WENN eine Anfrage für ein erreichbares Modell eintrifft, DANN wird dessen Preset gestartet.
  - AK4: GEGEBEN das angefragte Modell läuft bereits, DANN wird nichts beendet oder gestartet.
  - AK5: Ein Wechsel durchläuft die Zustände nach PROC-003; die Oberfläche zeigt ihn wie einen von Hand ausgelösten Neustart.
  - AK6: Ein Test führt viele Wechsel zwischen mehreren Modellen aus und prüft AK2 fortlaufend.
  - AK7: Der Wechsel gilt ebenso zwischen zwei Presets desselben Modells und zwischen Presets verschiedener Engines und Laufzeiten (ENG-025).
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
- **Anforderung:** WENN ein Wechsel ansteht, MUSS das System laufende Anfragen zu Ende antworten lassen, bevor es den Server beendet; eine Abarbeitungsfrist gibt es nicht.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine laufende Anfrage, DANN erhält ihr Client die vollständige Antwort und der Wechsel beginnt danach.
  - AK2: SOLANGE eine Anfrage läuft, DANN wartet der Wechsel, bis sie beendet ist; sie wird nicht abgebrochen und ihr Client erhält keinen Fehler (E-061).
  - AK3: Die frühere Abarbeitungsfrist `gateway_drain_s` wird weiterhin gelesen und gespeichert, aber in der Oberfläche nicht mehr angeboten und vom Vermittler nicht beachtet (veraltet, E-061).
  - AK4: Anfragen ohne Modellangabe, die während eines Wechsels eintreffen, erhalten sofort 503 mit `Retry-After`; sie verlängern die Abarbeitung nicht, sodass ein Client, der laufend etwa `/health` abfragt, keinen Wechsel aufhält.
- **Quelle:** Spec v1.6 · E-061

### GW-007 — Unveränderte Durchleitung
- **Priorität:** MUSS  ·  **Phase:** 7  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modell-Endpunkt MUSS aus einer Anfrage nur den Modellnamen lesen und Anfrage wie Antwort im Übrigen unverändert zwischen Client und Engine weiterreichen.
- **Akzeptanzkriterien:**
  - AK1: Der Körper einer Anfrage kommt Byte für Byte gleich bei der Engine an, außer im Feld `model` in den Fällen GW-003 AK4, GW-016 AK3 und GW-017 AK2 und, wo der Benutzer am Preset einen Regelsatz anwendet, in den dort genannten Feldern (GW-018).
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
  - AK3: Einstellbar sind Port, Ladefrist, Mindesthaltezeit, Leerlaufzeit, Verhalten während des Wechsels, der Start mit der Anmeldung und die erlaubten Herkünfte (GW-015); jede Einstellung ist einzeln zurücksetzbar.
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

Die folgenden Anforderungen (Phase 9, ohne Oberfläche) stehen in [`spec/infvr-v1.9-steuerungsebene.md`](../spec/infvr-v1.9-steuerungsebene.md): fester Modellname, Leitplanken, Wächter.

### GW-016 — Fester Modellname
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modell-Endpunkt MUSS einen festen, einstellbaren Modellnamen anbieten, der auf ein vom Benutzer gewähltes Ziel-Preset zeigt, damit Clients weder Engine noch Modell kennen müssen.
- **Akzeptanzkriterien:**
  - AK1: Die Vorgabe des Namens ist `local-default`; Name und Ziel sind über die Befehle des Dienstes les- und setzbar, ohne dass eine Oberfläche verbunden ist.
  - AK2: GEGEBEN ein Ziel, WENN eine Anfrage den festen Namen nennt, DANN wird sie behandelt wie eine Anfrage mit einem Modellnamen des Ziel-Presets (GW-004 bis GW-006, GW-011).
  - AK3: Der Endpunkt ersetzt in der Anfrage ausschließlich das Feld `model` durch den Namen, den die Engine kennt; die Antwort bleibt unverändert.
  - AK4: WENN das Ziel geändert wird, DANN gehen danach eintreffende Anfragen mit dem festen Namen an das neue Ziel; laufende enden nach GW-006.
  - AK5: `GET /v1/models` nennt den festen Namen, sobald ein Ziel gesetzt ist.
  - AK6: FALLS kein Ziel gesetzt ist oder das Ziel-Preset nicht mehr besteht, DANN antwortet der Endpunkt mit 404 in der Form nach GW-008 und nennt die Einstellung; es wird nichts gestartet oder beendet.
  - AK7: FALLS der feste Name mit einem Modellnamen eines Presets zusammenfiele, DANN verhindert das System das Speichern der Einstellung wie des Presets und nennt beide Seiten.
  - AK8: Als Ziel ist jedes startbare Preset wählbar, auch eines, das kein Standard-Preset ist.
  - AK9: Ein Test sendet über den festen Namen je eine Anfrage mit Streaming, mit Bildanteil (`image_url`) und mit Werkzeugschemata an die simulierte Engine und stellt fest, dass der Körper außer im Feld `model` Byte für Byte gleich ankommt und die gestreamte Antwort unverändert zurückkommt.
- **Details:** Der Port bleibt in der Vorgabe 8788 und einstellbar; der Brief nennt 8000 als Beispiel, das ist aber die Vorgabe von Radiance und des Paiton-Starters (geprüft 13.12.2026). Wer ein anderes Preset von Hand startet, ändert das Ziel nicht (E-005).
- **Abhängigkeiten:** GW-001, GW-002, GW-003, GW-004, GW-006, GW-008, GW-011
- **Quelle:** Steering-Brief vom 13.12.2026, §1 · Spec v1.9 §2 · E-005

### GW-017 — Name für den laufenden Server
- **Priorität:** SOLL  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modell-Endpunkt MUSS einen zweiten festen Namen anbieten, der immer den gerade laufenden Server meint und nie einen Wechsel auslöst.
- **Akzeptanzkriterien:**
  - AK1: Die Vorgabe des Namens ist `active`; er ist einstellbar, ein leerer Wert schaltet ihn ab.
  - AK2: GEGEBEN ein laufender Server, WENN eine Anfrage diesen Namen nennt, DANN geht sie an ihn, mit dem Feld `model` ersetzt wie in GW-016 AK3; es wird nichts beendet oder gestartet.
  - AK3: Im Übrigen verhält sich eine solche Anfrage wie eine ohne Modellangabe (GW-007 AK5): FALLS kein Server läuft, DANN antwortet der Endpunkt mit 503.
  - AK4: `GET /v1/models` nennt den Namen, solange ein Server läuft; GW-016 AK7 gilt entsprechend.
- **Details:** Der Brief nennt `local-default` und `active` als Beispiele für einen Namen; die Trennung in zwei Bedeutungen hat der Auftraggeber am 13.12.2026 bestätigt (E-005).
- **Abhängigkeiten:** GW-016, GW-007
- **Quelle:** Steering-Brief vom 13.12.2026, §1 (abgeleitet) · Spec v1.9 §2 · E-005

### GW-018 — Leitplanken je Preset
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Preset einen Regelsatz zuschalten können, nach dem der Modell-Endpunkt Anfragen an dieses Preset prüft und in benannten Feldern ändert; ohne Regelsatz gilt die unveränderte Durchleitung.
- **Akzeptanzkriterien:**
  - AK1: In der Vorgabe wendet kein Preset einen Regelsatz an; dann gilt GW-007 AK1 unverändert.
  - AK2: Regelsätze sind Textdateien außerhalb des Programms, mitgeliefert und vom Benutzer kopier- und änderbar; das Programm kennt weder Parameter- noch Modellnamen.
  - AK3: Ein Regelsatz ändert ausschließlich die Felder, die er nennt; jedes andere Byte des Körpers kommt gleich an.
  - AK4: Regeln gelten nur für Anfragen mit einem JSON-Objekt als Körper an die im Regelsatz genannten Pfade (Vorgabe `/v1/chat/completions` und `/v1/completions`); alle anderen Anfragen bleiben unberührt.
  - AK5: Jede Änderung und jede Warnung erzeugt ein Ereignis mit Regel, Feld, altem und neuem Wert, und die Antwort trägt die Kopfzeile `X-InfVR-Leitplanken` mit den Kennungen der wirksam gewordenen Regeln. Ereignisse enthalten keine Inhalte von Nachrichten und liegen in einem begrenzten Speicher (GW-014).
  - AK6: FALLS ein angewandter Regelsatz fehlerhaft ist (unlesbar, unbekannte Regelart, falscher Typ), DANN nennt die Prüfung vor dem Start Datei, Regel und Grund, und das Preset startet nicht.
  - AK7: Ein Regelsatz lässt sich am Preset abschalten, ohne ihn zu entfernen.
- **Details:** Ausnahme von GW-007, nur auf ausdrückliche Wahl des Benutzers (E-007). Regelarten: GW-019 und GW-020; Wächter für Ströme: GW-021. Form der Datei und des Ereignisses: Spec v1.9 §3.
- **Abhängigkeiten:** GW-007, GW-014, CMD-001, PROC-007
- **Quelle:** Steering-Brief vom 13.12.2026, §5 · Spec v1.9 · E-007, E-008

### GW-019 — Vorgaben und Grenzen für Felder einer Anfrage
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO ein Regelsatz Vorgaben oder Grenzen für Felder einer Anfrage nennt, MUSS der Modell-Endpunkt fehlende Felder mit der Vorgabe ergänzen und Werte außerhalb der Grenzen je nach Regel melden, auf die Grenze setzen oder die Anfrage abweisen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Regel „Vorgabe für `temperature` ist 1.0", WENN eine Anfrage das Feld nicht enthält, DANN enthält die Anfrage an die Engine es mit diesem Wert; ein vom Client gesetzter Wert bleibt.
  - AK2: GEGEBEN die Regel „`repetition_penalty` höchstens 1.3, begrenzen", WENN eine Anfrage 1.5 nennt, DANN erhält die Engine 1.3; mit „warnen" bleibt 1.5 stehen und ein Ereignis entsteht; mit „abweisen" antwortet der Endpunkt mit 400 in der Form nach GW-008 und nennt Feld, Wert und Grenze.
  - AK3: Eine Regel kann ein Feld in einem verschachtelten Objekt nennen.
  - AK4: FALLS ein Feld nicht den Typ hat, den die Regel erwartet, DANN bleibt es unverändert und ein Ereignis nennt das.
  - AK5: Regeln wirken in der Reihenfolge der Datei.
- **Details:** Die Werte des Briefs für Qwen4 (`temperature` 1.0, `top_p` 0.95, `top_k` 20, `min_p` 0.0, `presence_penalty` 0.0, `repetition_penalty` 1.0; unsicher ab 1.3) sind ungeprüft; die Anleitung von Paiton nennt keine Empfehlung, ihr Leistungstest lief mit `temperature` 0.7. Der mitgelieferte Regelsatz ist deshalb als ungeprüft gekennzeichnet.
- **Abhängigkeiten:** GW-018, GW-008
- **Quelle:** Steering-Brief vom 13.12.2026, §5 Nr. 1 · Spec v1.9 §3

### GW-020 — Abbildung von Feldwerten
- **Priorität:** SOLL  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO ein Regelsatz für ein Feld eine Abbildung von Werten nennt, MUSS der Modell-Endpunkt einen genannten Wert durch den zugeordneten ersetzen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Regel „`reasoning_effort`: `medium` wird `high`", WENN eine Anfrage `medium` nennt, DANN erhält die Engine `high`; jeder andere Wert bleibt.
  - AK2: Eine Abbildung kann ein Feld auch streichen.
  - AK3: Jede Abbildung erzeugt ein Ereignis nach GW-018 AK5.
- **Details:** Die Angabe des Briefs, Qwen4 nehme `off`, `low`, `high` und `xhigh` an und `medium` nicht, ist ungeprüft; die Anleitung von Paiton nennt `--thinking off|on` und `enable_thinking`.
- **Abhängigkeiten:** GW-018
- **Quelle:** Steering-Brief vom 13.12.2026, §5 Nr. 2 · Spec v1.9 §3

### GW-021 — Abbruch bei Endlosschleifen in gestreamten Antworten
- **Priorität:** SOLL  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO ein Regelsatz es verlangt, MUSS der Modell-Endpunkt eine gestreamte Antwort beenden, wenn sie sich fortlaufend wiederholt oder ihr Denkanteil eine Höchstmenge überschreitet.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Regel für Wiederholungen, WENN der Schluss der Antwort aus der geforderten Zahl unmittelbar aufeinanderfolgender gleicher Abschnitte besteht, DANN schließt der Endpunkt die Anfrage an die Engine und beendet die Antwort an den Client wohlgeformt: ein letztes Ereignis mit `finish_reason` `length`, danach `[DONE]`.
  - AK2: GEGEBEN eine Höchstmenge für den Denkanteil in Zeichen, WENN sie überschritten wird, DANN gilt dasselbe.
  - AK3: Bis zum Auslösen erreicht der Strom den Client unverändert und ohne Verzögerung (GW-007 AK2).
  - AK4: Gezählt werden Zeichen, nicht Bytes; Wiederholungen aus chinesischen, japanischen oder koreanischen Zeichen werden genauso erkannt.
  - AK5: Hinterlegte Ströme ohne Schleife lösen nicht aus: langer Quelltext mit gleichen kurzen Zeilen, Tabelle mit Trennzeilen, Aufzählung mit gleichem Zeilenanfang, langer Text ohne Wiederholung.
  - AK6: Das Auslösen erzeugt ein Ereignis mit Grund und Zählwerten, ohne Text aus der Antwort; der Endpunkt hält Text nur im Arbeitsspeicher und nur bis zum Ende der Anfrage (GW-014).
  - AK7: Nicht gestreamte Antworten und Presets ohne diese Regel bleiben unberührt.
- **Details:** Welche Felder des Stroms Inhalt und Denkanteil tragen, nennt der Regelsatz; welche eine Engine verwendet, ist an ihr zu belegen. Ob die Engine beim Schließen der Verbindung die Erzeugung abbricht, ist für vLLM und Radiance ungeprüft. Verfahren und Vorgaben: Spec v1.9 §4.
- **Abhängigkeiten:** GW-018, GW-007, GW-014
- **Quelle:** Steering-Brief vom 13.12.2026, §5 Nr. 3 · Spec v1.9

### GW-022 — Stillstandswächter
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE Anfragen über den Modell-Endpunkt offen sind, MUSS das System erkennen, wenn die Engine länger als eine einstellbare Frist keine Daten liefert und die GPU dabei unbeschäftigt ist, und das als Stillstand melden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN offene Anfragen, WENN alle seit der Frist (Vorgabe 60 s) kein Byte von der Engine erhalten haben UND die Auslastung der GPU in dieser Zeit durchgehend höchstens die Schwelle (Vorgabe 5 %) betrug, DANN entsteht ein Ereignis „Stillstand" mit Preset, Zahl offener Anfragen, Dauer und Auslastung.
  - AK2: SOLANGE die GPU arbeitet, entsteht kein Ereignis, gleich wie lange die erste Antwort ausbleibt.
  - AK3: SOLANGE mindestens eine offene Anfrage Daten erhält, entsteht kein Ereignis, auch wenn eine andere wartet.
  - AK4: WO „bei Stillstand neu starten" eingeschaltet ist (Vorgabe aus), beendet das System den Server und startet dasselbe Preset neu; offene Anfragen enden mit einem Fehler nach GW-008, der den Stillstand nennt, und neu eintreffende warten wie bei einem Wechsel.
  - AK5: In einem einstellbaren Zeitraum (Vorgabe 10 min) gibt es höchstens einen selbsttätigen Neustart; danach wird nur gemeldet.
  - AK6: FALLS die Auslastung nicht ermittelbar ist, DANN entsteht das Ereignis mit dem Vermerk „Auslastung nicht verfügbar", und es wird nie selbsttätig neu gestartet.
  - AK7: Der Wächter fragt die Auslastung nur ab, solange eine offene Anfrage länger als die halbe Frist schweigt.
  - AK8: Die Erkennung ist mit einer schweigenden simulierten Engine und simulierter Telemetrie testbar.
- **Details:** Frist und Schwelle sind Einstellungen des Dienstes; ein Regelsatz kann sie für sein Preset überschreiben. Der Brief nennt als Anlass Hänger von Paiton auf Kernel 7.0.x („0 tok/s"); in dessen Anleitung nicht belegt. Verfahren: Spec v1.9 §5.
- **Abhängigkeiten:** RES-003, GW-008, PROC-006, PROC-014
- **Quelle:** Steering-Brief vom 13.12.2026, §3 A und §5 Nr. 4 · Spec v1.9 · E-011

## Inbetriebnahme

Aufbau der Dokumentation, Ersteinrichtung und Systemprüfung stehen in [`spec/infvr-v1.3-inbetriebnahme.md`](../spec/infvr-v1.3-inbetriebnahme.md).

### START-001 — Schnellstart in drei Befehlen
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die README MUSS für jeden Installationsweg einen Schnellstart enthalten, der mit höchstens drei kopierbaren Befehlen zur laufenden Anwendung führt.
- **Akzeptanzkriterien:**
  - AK1: Je Weg (eigenständiges Programm, `.deb`, AppImage, Container) besteht der Schnellstart aus einer Zeile Voraussetzung, höchstens drei Befehlen mit je höchstens 100 Zeichen und einem Satz, was danach zu tun ist.
  - AK2: Der Schnellstart steht in der README vor allen Angaben für Mitentwickler; Angaben für Mitentwickler stehen in einem eigenen Dokument.
  - AK3: Kein Befehl des Schnellstarts setzt PowerShell, Rust oder Node voraus.
  - AK4: Optionen und Sonderfälle stehen nicht im Schnellstart, sondern in der Installationsanleitung, auf die er verweist.
- **Abhängigkeiten:** DIST-008
- **Quelle:** Präzisierung (p) · Spec v1.3 · E-019

### START-002 — Geprüfte Anleitung
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Befehle des Schnellstarts MÜSSEN bei jeder Gesamtprüfung wörtlich aus der README gelesen und in einer frischen Umgebung ausgeführt werden.
- **Akzeptanzkriterien:**
  - AK1: Ein Prüfskript liest die Befehle je Weg aus der README, führt sie in einer frischen Umgebung aus und stellt fest, dass die Anwendung danach läuft.
  - AK2: FALLS ein Befehl der README scheitert oder die Form aus START-001 AK1 verletzt ist, DANN schlägt die Gesamtprüfung fehl.
  - AK3: Vor einer Veröffentlichung richtet die Prüfung die Download-Adressen auf lokal bereitgestellte Dateien; auf einem Rechner ohne GPU wählt sie beim Container-Weg das Profil `cpu`. Sie verändert die Befehle sonst nicht.
- **Abhängigkeiten:** START-001
- **Quelle:** Spec v1.3 (abgeleitet)

### START-003 — Einrichtungsassistent
- **Priorität:** MUSS  ·  **Phase:** 5  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS mit einem Assistenten durch Engine, Modell, Preset und Verbindung führen, bis ein Client über den Modell-Endpunkt eine Antwort des Modells erhält.
- **Akzeptanzkriterien:**
  - AK1: Die vier Schritte sind als Liste sichtbar; ein Schritt gilt als erledigt, sobald sein Ergebnis vorliegt (Engine registriert, Modell gewählt, Preset gespeichert, Antwort über den Endpunkt erhalten). Schon Vorhandenes lässt sich wählen, statt es neu anzulegen.
  - AK2: Jeder Schritt wird im Assistenten erledigt; keiner verlangt, eine andere Ansicht zu öffnen.
  - AK3: WENN die Oberfläche geöffnet wird und noch keine Engine registriert ist, DANN führt der Assistent. Er ist überspringbar und ausblendbar und von der Startseite und aus der Ansicht „Engines" jederzeit aufrufbar.
  - AK4: Ein Benutzer, der nur den Schritten folgt, erhält ohne weitere Anleitung eine Antwort der simulierten Engine über den Modell-Endpunkt. Ein Test geht diesen Weg in der Oberfläche eines frisch entpackten Archivs, richtet dann auf demselben Weg ein zweites Modell ein und wechselt per Anfrage zwischen beiden.
  - AK5: Im Container nennt der Schritt „Modell" die eingehängten Ordner und wie weitere eingehängt werden.
  - AK6: Der Schritt „Engine" zeigt zuerst, was zur erkannten GPU passt, und empfiehlt eine Variante mit Begründung; alles Übrige ist auf Wunsch sichtbar. Ohne erkannte GPU sagt er das und zeigt alles.
  - AK7: Fehlende Voraussetzungen stehen im Schritt „Engine" an der Variante, mit derselben Abhilfe per Knopf wie in der Systemprüfung (START-008); danach prüft der Assistent erneut. Die Ausgabe des Bezugs läuft sichtbar mit und bleibt nach einem Fehler an der Variante stehen; läuft beim Öffnen schon ein Bezug, zeigt der Schritt ihn. Befehle und Einzelheiten sind einsehbar, aber eingeklappt.
  - AK8: Der Schritt „Verbinden" schaltet den Modell-Endpunkt auf ausdrücklichen Klick ein (GW-001 AK1 bleibt), sendet eine Testanfrage unter dem Modellnamen und zeigt Antwort oder Fehler; danach nennt er die Angaben für Clients (UI-009 AK5) und bietet „Weiteres Modell einrichten" an.
  - AK9: Der Schritt „Modell" fragt zuerst nach dem Modellordner (MDL-018). Der Schritt „Template" sagt, was ein Preset ist und dass es nur zu prüfen und zu speichern ist; jedes Feld nennt seinen Zweck, und kein Name ist mit einem Pfad vorbelegt. Ist der Ordner der Presets noch nicht gewählt, schlägt er `templates` neben dem Modellordner vor, sofern dort geschrieben werden darf.
  - AK10: Auswahl und Eingaben bleiben erhalten, wenn der Benutzer einen anderen Schritt oder Reiter öffnet oder den Assistenten schließt, bevor ein Preset gespeichert ist. „Ändern" öffnet einen Schritt mit allem, was dort gewählt und eingegeben ist, und lässt sich ohne Änderung wieder verlassen; spätere Schritte sind nur dann wieder offen, wenn die Änderung ihr Ergebnis ungültig macht. Ein im selben Durchgang gespeichertes Preset wird dabei geändert, nicht ein zweites angelegt. „Weiteres Modell einrichten" beginnt leer.
- **Details:** Bis zum 17.12.2026 bestand die Ersteinrichtung aus drei Verweisen in die vorhandenen Ansichten und endete vor dem Modell-Endpunkt; der Auftraggeber nahm das als holprig wahr (E-034).
- **Abhängigkeiten:** ENG-006, ENG-014, MDL-003, CMD-001, CMD-009, GW-001, GW-003, START-008
- **Quelle:** Präzisierung (p) · Spec v1.3 · Spec v1.12 §4 · E-034 · E-038 · E-039 · Bezug zur Referenz: APP-020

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

### START-008 — Mängel der Voraussetzungen beheben
- **Priorität:** MUSS  ·  **Phase:** 12  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Systemprüfung MUSS erkennbar machen, welche fehlenden Voraussetzungen den Betrieb verhindern, und einfache Installationen mit einem Klick in einem Terminal anstoßen.
- **Akzeptanzkriterien:**
  - AK1: Eine fehlende oder unpassende Voraussetzung einer installierten Engine ist ein Mangel (rot), wenn jeder Weg zu ihr sie braucht: Sie gilt für den Start, oder ohne Angabe für Registrieren und Bezug zugleich, jeweils ohne Einschränkung auf Varianten. Gilt sie für eine genutzte Variante oder nur für den Bezug über InfVR einer installierten Engine, ist sie eine Warnung (gelb) und nennt die Varianten. Hinweise (`severity = "hint"`), ungeprüfte Angaben (`checked = false`) sowie Voraussetzungen nicht installierter Engines oder ungenutzter Installationsvarianten werden nie Mangel oder Warnung, sondern Hinweis (`Info`); Voraussetzungen nicht installierter Engines und ungenutzter Varianten stehen abgesetzt unter „Weitere Engines & Varianten“ (E-044).
  - AK2: Ist im Rezept für die Distribution des Rechners ein Installationsbefehl hinterlegt (Eintrag der Distribution unter `hints`, nicht `default`), steht neben dem Punkt ein Knopf „Installieren“ mit diesem Befehl.
  - AK3: Der Knopf öffnet auf dem Bildschirm des Rechners ein Terminal, das den Befehl zeigt und ausführt; ein Passwort gibt der Benutzer dort selbst ein. Danach nennt das Terminal Erfolg oder Exit-Code und schließt sich nach „Drücke eine beliebige Taste, um das Terminal zu schließen“.
  - AK4: Der Dienst führt nur Befehle aus, die die Systemprüfung in diesem Moment anbietet: aus dem Rezept oder aus der festen Abhilfe der Rechnerprüfung (AK9). Die Anfrage nennt nur Engine (für den Rechner `rechner`) und Kennung, nie den Befehl. Ist die Voraussetzung inzwischen erfüllt oder kein Befehl hinterlegt, lehnt er ab.
  - AK5: FALLS InfVR im Container läuft, kein Bildschirm erreichbar ist (`DISPLAY`, `WAYLAND_DISPLAY`) oder kein bekanntes Terminal gefunden wird, DANN ist der Knopf gesperrt und nennt den Grund; der Befehl bleibt kopierbar.
  - AK6: Nach dem Öffnen des Terminals prüft die Oberfläche erneut, sobald ihr Fenster wieder den Fokus bekommt.
  - AK7: Die bekannten Terminals und ihre Aufrufe stehen in einer Datendatei mit Quelle und Prüfstand; `INFVR_TERMINAL` wählt ein anderes Programm, das wie `x-terminal-emulator -e` aufgerufen wird.
  - AK8: Darstellung: Jeder Punkt zeigt sein Ergebnis als farbige Marke mit Text; Mängel und Warnungen sind farbig abgesetzt. Befehle stehen in Festbreitenschrift mit einem Knopf „Kopieren“, Aktionen am rechten Rand des Punkts. Über der Liste steht die Zahl der Mängel, Warnungen und Punkte in Ordnung; ein Schalter zeigt nur Mängel und Warnungen. Auf schmalen Fenstern stehen die Teile untereinander.
  - AK9: Weitere Aktionen: Für Docker Desktop — als Hinweis, solange keine Container-Engine installiert ist, sonst als Warnung, und bei der Installation einer Container-Engine immer als blockierender Mangel (E-044) — prüft InfVR den Kontext `default` und bietet bei Erreichbarkeit „Zur Docker Engine wechseln“ (`docker --context default version && docker context use default`), bei fehlenden Rechten das Aufnehmen in die Gruppe `docker` bzw. AK10, sonst den Start oder die Einrichtung der Docker Engine der Distribution; fehlen Docker die Rechte, ein Knopf „Zur Gruppe docker hinzufügen“ (`sudo usermod -aG docker "$USER"`, danach AK10); läuft der Dienst Docker der Distribution nicht, ein Knopf „Docker starten“ (`sudo systemctl start docker`); ohne registrierte Engine „Engine beziehen“ und bei fehlendem Programm einer Engine „Zu den Engines“, die zur Ansicht Engines führen; Adressen in einer Abhilfe sind Links.
  - AK10: GEGEBEN der Benutzer ist in die nötige Gruppe eingetragen (Docker oder Gerätedatei der GPU), der laufende Dienst hat sie aber noch nicht, DANN sagt die Prüfung genau das und nennt statt des Eintragens den nächsten Schritt: Neustart des Rechners oder, beim eigenständigen Programm, dessen sofortigen Start mit der neuen Gruppe.
- **Details:** AK8 und AK9 (14.12.2026, Wunsch des Auftraggebers): Die Knöpfe sollen ordentlich eingebettet sein, und weitere Abhilfen sollen per Knopf gehen. Anlass (14.12.2026): In der Systemprüfung auf dem Zielrechner standen CMake, Ninja und ROCm gelb, obwohl sie nur für den Bau aus dem Quellcode gelten, und die Befehle mussten von Hand abgetippt werden. Der Knopf erscheint auch bei Warnungen.
- **Abhängigkeiten:** START-005, ENG-015, ENG-030
- **Quelle:** Wunsch des Auftraggebers vom 14.12.2026 · E-033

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

### START-007 — Rechnerprüfung für Engines im Container
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Systemprüfung (START-005) MUSS zusätzlich Kernelversion, Container-Laufzeit, GPU-Gerätedateien und Gruppen, angeschlossene Bildschirme je GPU und den freien Speicherplatz der Zielverzeichnisse zeigen.
- **Akzeptanzkriterien:**
  - AK1: Das Ergebnis nennt die Kernelversion.
  - AK2: Es nennt, ob eine Container-Laufzeit gefunden wurde, ihre Version und ob der Benutzer des Dienstes sie ohne Administratorrechte erreicht; läuft sie in einer virtuellen Maschine ohne die Gerätedateien des Rechners (Docker Desktop unter Linux), steht das als Hinweis mit Abhilfe dabei.
  - AK3: Es nennt je GPU, ob ein Bildschirm angeschlossen ist.
  - AK4: Es nennt den freien Platz des Ablageorts der Downloads, des Datenverzeichnisses und, soweit ermittelbar, der Ablage der Container-Laufzeit.
  - AK5: Es enthält die Voraussetzungen nach ENG-030 aller registrierten und beziehbaren Engines mit Schwere, Quelle und dem Vermerk, ob die Angabe geprüft ist.
  - AK6: Kernelversion, Modulparameter und Bildschirme stehen im kopierbaren Text (START-005 AK3), sodass der Benutzer sie ohne weitere Befehle weitergeben kann.
  - AK7: FALLS der Dienst selbst in einem Container läuft, DANN nennt die Prüfung, dass Engine-Container dort nicht gestartet werden, und verweist auf den Server-Modus ohne Container (DIST-019).
  - AK8: Jede Tatsache ist gegen hinterlegte Dateien und Ausgaben testbar (START-005 AK5, DEV-007).
- **Details:** Woran die Bildschirme erkannt werden (Einträge der Anschlüsse im sysfs), ist am Zielrechner zu belegen. Quellen der Tatsachen: Spec v1.10 §5.2.
- **Abhängigkeiten:** START-005, ENG-030, ENG-025, DEV-007, DIST-019
- **Quelle:** Steering-Brief vom 13.12.2026, §0 und §6 · Spec v1.10 · E-004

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
  - AK1: Die Startseite zeigt unter der Karte des Modell-Endpunkts (UI-009) je eine Kachel für Server, GPU-Speicher, Auslastung, Temperatur und Leistung, Terminal, Testanfrage, aktive Parameter und letzte Wechsel, soweit die jeweilige Funktion im Produkt vorhanden ist; der Einrichtungsassistent (START-003) steht als eigene Karte an ihrer Stelle, solange er offen ist.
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

Die folgenden Ansichten (Phase 11) entstehen erst nach der Freigabe nach DEV-006; was sie leisten, steht in [`spec/infvr-v1.11-steuerschnittstelle-und-oberflaeche.md`](../spec/infvr-v1.11-steuerschnittstelle-und-oberflaeche.md), ihr Aufbau wird vorher gezeichnet.

### UI-006 — Umschalter für das Ziel des festen Modellnamens
- **Priorität:** MUSS  ·  **Phase:** 11  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS das Ziel des festen Modellnamens auf der Startseite zeigen und mit einem Handgriff umschalten lassen.
- **Akzeptanzkriterien:**
  - AK1: Die Startseite zeigt den festen Namen und sein Ziel; der Rahmen zeigt in jeder Ansicht, welches Preset läuft, und seinen Zustand.
  - AK2: WENN der Benutzer ein anderes startbares Preset wählt, DANN wird es Ziel und gestartet; FALLS dafür ein laufender Server endet, fragt die Oberfläche vorher.
  - AK3: Läuft ein anderes Preset als das Ziel, zeigt die Oberfläche das und bietet an, es als Ziel zu setzen.
  - AK4: Adresse des Modell-Endpunkts und fester Name sind kopierbar.
- **Details:** Bis zum 17.12.2026 stand der Umschalter als Karte „Ziel" im Rahmen jeder Ansicht. Seit jedes Preset unter eigenem Namen erreichbar ist (GW-003), ist der feste Name ein Zusatz (E-034).
- **Abhängigkeiten:** GW-016, GW-012, DEV-006
- **Quelle:** Steering-Brief vom 13.12.2026, §6 Phase 3 · Spec v1.11 §3 · E-034

### UI-007 — Ansicht „Empfehlungen"
- **Priorität:** MUSS  ·  **Phase:** 11  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS die Empfehlungsliste mit Zustand zeigen und den Bezug mit Fortschritt und Abbruch anbieten.
- **Akzeptanzkriterien:**
  - AK1: Die Einträge erscheinen als Karten, gruppiert wie in der Liste, mit Titel, Engine, Einstufung, geschätztem GPU-Speicher, Größe, Begründung und Zustand.
  - AK2: „Laden" zeigt vor dem Beginn Quelle, Größe, Ziel und freien Platz; danach laufend Fortschritt, Geschwindigkeit und Restzeit; „Abbrechen" beendet den Auftrag.
  - AK3: „Quelle öffnen" öffnet die Adresse des Eintrags in einem neuen Tab ohne Bezug zur öffnenden Seite (`rel="noopener noreferrer"`); die Oberfläche lädt selbst nichts von dort.
  - AK4: Angaben, die nicht an der Quelle geprüft sind, sind als solche erkennbar; die Karte sagt es einmal und nicht an jedem Wert.
  - AK5: Nach dem Bezug eines Modells bietet die Ansicht an, aus der zugehörigen Vorlage ein Preset anzulegen.
  - AK6: Die Ansicht folgt UI-001 bis UI-005.
  - AK7: Für einen unvollständigen oder gescheiterten Eintrag bietet die Ansicht „Teile entfernen“ an und nennt danach den frei gewordenen Platz (DL-006/AK3); einen von InfVR geladenen Eintrag bietet sie zum Löschen an, mit Rückfrage, die Pfad und Größe nennt (DL-007/AK4). Für Fremdes gibt es kein „Löschen“.
  - AK8: Die Empfehlungsliste lässt sich in der Ansicht als Text bearbeiten und speichern; eine fehlerhafte Fassung wird mit dem Grund abgewiesen, und die mitgelieferte Vorlage ist wiederherstellbar (DL-009).
- **Details:** AK4: Die Einstufung ist eine Empfehlung und keine Angabe der Quelle; sie gilt nicht als ungeprüft. AK7 und AK8 (14.12.2026, abgeleitet aus E-029): Der Dienst bot diese Aktionen seit Phase 10 an, die Weboberfläche nicht.
- **Abhängigkeiten:** DL-001, DL-002, DL-003, DL-005, DL-006, DL-007, DL-009, CMD-009, DEV-006
- **Quelle:** Steering-Brief vom 13.12.2026, §4 und §6 Phase 3 · Spec v1.11 §3

### UI-008 — Steuerungsebene in der Oberfläche
- **Priorität:** SOLL  ·  **Phase:** 11  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS Leitplanken, Ereignisse der Wächter und die Tatsachen des Rechners zeigen.
- **Akzeptanzkriterien:**
  - AK1: Am Preset lässt sich ein Regelsatz wählen, anwenden und abschalten; seine Regeln sind lesbar.
  - AK2: Die Ereignisse der Leitplanken und Wächter erscheinen als begrenzte Liste, ohne Inhalte von Anfragen.
  - AK3: Die Systemprüfung zeigt die Tatsachen nach START-007.
  - AK4: Die Oberfläche zeigt den Durchsatz in Token je Sekunde, soweit die Engine ihn meldet; sonst „nicht verfügbar".
  - AK5: Ein Regelsatz lässt sich am Preset als Text bearbeiten und speichern; eine fehlerhafte Fassung wird mit dem Grund abgewiesen, und für einen mitgelieferten Regelsatz ist die mitgelieferte Fassung wiederherstellbar (GW-018/AK2; 14.12.2026, abgeleitet aus E-029).
  - AK6: Die Serveransicht zeigt die vom laufenden Server tatsächlich verwendete Kontextlänge in Token, soweit die Engine sie meldet (z. B. bei llama.cpp je Slot, auch wenn `--ctx-size` ungesetzt ist und `--fit` sie bestimmt hat); sonst „nicht verfügbar“. Die angezeigte Länge ist die gemeldete, nicht die im Preset eingetragene.
- **Details:** Welche Kennzahl den Durchsatz liefert, nennt der Adapter; an den Engines zu belegen. Belegt: vLLM, Zähler `vllm:generation_tokens_total` unter `/metrics` (an vLLM 0.34.0 im Test-Image, 13.12.2026); Radiance, Zähler `radiance:decode_tokens_total` unter `/metrics` (je Schritt gezählt, Codeberg-Issue #376 vom 03.11.2026; Zähler im Image 2.10.0 enthalten). Für Paiton ist keine Kennzahl belegt; dort zeigt die Oberfläche „nicht verfügbar“. Der Dienst bildet die Rate aus zwei Ständen des Zählers im Abstand von mindestens einer Sekunde, nur auf Anfrage (`server.throughput`). Die effektive Kontextlänge nennt der Adapter als Endpunkt, an dem sie steht; belegt: llama.cpp, `n_ctx` je Slot unter `GET /slots` (tools/server/README.md, gelesen 21.12.2026). Auch sie wird nur auf Anfrage gelesen (`server.context`), nie selbsttätig.
- **Abhängigkeiten:** GW-018, GW-022, START-007, DEV-006
- **Quelle:** Steering-Brief vom 13.12.2026, §6 Phase 3 · Spec v1.11 §3

### UI-009 — Startseite mit Adresse und Modellnamen
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Startseite MUSS den Hauptzweck zeigen: eine Adresse und die Modellnamen, die dort je ein Preset starten.
- **Akzeptanzkriterien:**
  - AK1: Als Erstes stehen dort Adresse und Schalter des Modell-Endpunkts; die Adresse ist kopierbar.
  - AK2: Darunter steht je Preset eine Zeile mit Modellname (kopierbar), Name des Presets, Engine und Zustand: läuft, lädt, startet bei Anfrage.
  - AK3: FALLS der Endpunkt aus ist, DANN sagt die Seite an dieser Stelle, dass Anfragen niemanden erreichen, und bietet das Einschalten an.
  - AK4: Aus jeder Zeile lässt sich das Preset starten oder beenden und bearbeiten; endet dafür ein laufender Server, fragt die Oberfläche vorher.
  - AK5: „Client verbinden" zeigt fertige Angaben zum Kopieren: Adresse und Modellnamen für jeden OpenAI-kompatiblen Client, dazu die Konfiguration für Pi und für Paperclip mit allen Modellnamen. Jede Form nennt ihre Quelle und ob sie geprüft ist.
  - AK6: Ein laufender Wechsel steht mit Ziel und Stufe an der betroffenen Zeile.
  - AK7: Ein gewöhnlicher Wechsel erscheint nicht als Warnung; seine Schritte stehen in der Terminalausgabe und unter „Letzte Wechsel". Dieselbe Warnung steht höchstens einmal da.
- **Abhängigkeiten:** GW-001, GW-003, GW-012
- **Quelle:** Auftraggeber am 17.12.2026 · Spec v1.12 §3 · E-034

### UI-010 — Verständliche Sprache der Oberfläche
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Oberfläche MUSS mit wenigen, gleichbleibenden Begriffen auskommen und DARF keine internen Kennungen zeigen.
- **Akzeptanzkriterien:**
  - AK1: Ein Preset heißt in Oberfläche und Meldungen des Dienstes überall „Template"; die Sammlung je Modell (CMD-010) heißt „Standard-Templates". Das vorgezogene Template eines Modells (CMD-008) heißt „bevorzugt".
  - AK2: Kein sichtbarer Text enthält die Kennung eines Requirements, einer Entscheidung oder eines Abschnitts der Spec; das gilt auch für Titel, Beschreibungen und Hinweise aus den mitgelieferten Datendateien.
  - AK3: Es gibt höchstens fünf Reiter: Start, Templates, Modelle, Engines, Einstellungen. Die Empfehlungsliste ist Teil der Ansicht „Modelle" und heißt dort „Marketplace".
  - AK4: Ausgeführte Befehle, Rezepttexte und Angaben zur Herkunft sind eingeklappt erreichbar und stehen nicht vor der Aktion, zu der sie gehören.
  - AK5: Solange die Verbindung zum Dienst erst aufgebaut wird, zeigt die Oberfläche „verbindet …" und keinen Fehler.
  - AK6: Die Ansicht „Templates" sagt in einem Satz, was ein Template ist und wie es gestartet wird, und nennt den Ordner, in dem die Templates liegen; Modelle stehen dort mit ihrem Namen, der volle Pfad ist nachrangig sichtbar.
- **Details:** In Requirements, Specs, Dateien und Befehlen bleibt der Begriff „Preset".
- **Abhängigkeiten:** CMD-009, UI-007
- **Quelle:** Auftraggeber am 17.12.2026 · Spec v1.12 §5 · E-035

### UI-011 — Umschalter zwischen bisheriger und neuer Oberfläche
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Einstellungen MÜSSEN zwischen der neuen und der bisherigen Oberfläche umschalten lassen.
- **Akzeptanzkriterien:**
  - AK1: Die Einstellungen beider Oberflächen bieten „Oberfläche" mit den Werten Neu und Bisherig; die Vorgabe ist Neu.
  - AK2: WENN der Benutzer umschaltet, DANN wechselt die Oberfläche sofort und ohne Neuladen; Server, Verbindung zum Dienst, Terminalausgabe und gewähltes Preset bleiben erhalten. FALLS ein Preset ungespeicherte Änderungen hat, DANN fragt die Oberfläche vorher.
  - AK3: Die Wahl liegt beim Dienst, bleibt über Neustarts erhalten und gilt für Desktop-App und Browser gleichermaßen; eine Einstellungsdatei ohne diesen Wert ergibt die Vorgabe.
  - AK4: GEGEBEN eine gespeicherte Wahl, DANN steht sie fest, bevor die Oberfläche zum ersten Mal zeichnet; die andere blitzt beim Öffnen nicht auf.
- **Details:** UI-002, UI-003 und UI-010 AK3 beschreiben Form und Aufbau der bisherigen Oberfläche; für die neue gelten an ihrer Stelle UI-012 und UI-013. Alle übrigen Anforderungen gelten für beide. Die bisherige Oberfläche fällt nach der Abnahme der neuen weg (E-042).
- **Abhängigkeiten:** UI-001
- **Quelle:** Auftraggeber am 17.12.2026 · Spec v1.13 §6 · E-042

### UI-012 — Aufbau und Wege der neuen Oberfläche
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die neue Oberfläche MUSS jede Funktion an genau einem erwartbaren Ort anbieten und den Zustand des geladenen Modells in jeder Ansicht an derselben Stelle zeigen.
- **Akzeptanzkriterien:**
  - AK1: Eine Leiste führt zu Start, Server, Templates, Modelle und Engines und abgesetzt davon zu den Einstellungen, je mit Symbol und Beschriftung; die aktuelle Ansicht ist markiert, auch für Hilfstechnik.
  - AK2: Die Leiste zeigt in jeder Ansicht den Steckplatz: Name des geladenen Presets und Zustand (leer, lädt, bereit, abgestürzt); ein Klick öffnet „Server".
  - AK3: Die Kopfzeile zeigt in jeder Ansicht die Adresse des Modell-Endpunkts, kopierbar, und sagt, ob er eingeschaltet ist.
  - AK4: Eine Suche (Strg+K) findet Ansichten, Presets, Modelle, Engines und Abschnitte der Einstellungen und ist vollständig mit der Tastatur bedienbar; ein Preset lässt sich von dort starten.
  - AK5: Meldungen des Dienstes und verfügbare Engine-Updates stehen an einer Stelle mit Zähler; ein Fehler einer Aktion erscheint als Einblendung und lässt sich schließen.
  - AK6: Jede Listenzeile zeigt höchstens eine Aktion mit Beschriftung; weitere stehen in einem Menü, das sich mit Tastatur bedienen und mit Escape schließen lässt.
  - AK7: Ungespeicherte Änderungen an einem Preset bleiben beim Wechsel der Ansicht erhalten und stehen als Leiste mit „Verwerfen" und „Speichern" am unteren Rand. WENN der Benutzer dabei ein anderes Preset wählt, DANN fragt die Oberfläche vorher.
  - AK8: Die Parameter eines Presets haben eine Gliederung nach Gruppen mit der Zahl geänderter Werte, eine Suche und den Filter „nur geänderte".
  - AK9: Die Einstellungen sind nach Themen gegliedert und enthalten auch den festen Modellnamen, den Stillstandswächter, die Freigabe des GPU-Speichers und die Reserve für Downloads.
  - AK10: Jede Funktion der bisherigen Oberfläche ist in der neuen erreichbar; die Spec führt auf, wo.
- **Abhängigkeiten:** UI-009, UI-010, UI-011, GW-012, START-003
- **Quelle:** Auftraggeber am 17.12.2026 · Spec v1.13 §2 bis §4 · E-043

### UI-013 — Gestaltung der neuen Oberfläche
- **Priorität:** MUSS  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die neue Oberfläche MUSS in hellem und dunklem Farbschema nach Spec v1.13 §5 gestaltet sein.
- **Akzeptanzkriterien:**
  - AK1: Farbwerte der neuen Oberfläche stehen nur in ihrer Farbdefinition; sie erfüllt in beiden Schemata die Kontraste aus UI-004 AK1 und AK2, auch auf dem Verlauf.
  - AK2: Der Verlauf erscheint nur an Elementen, die das geladene Modell zeigen; ist keines geladen, kommt er nicht vor.
  - AK3: Bei keiner Breite ab 360 px wird Inhalt abgeschnitten oder die Seite waagerecht verschoben.
  - AK4: Schaubilder zeigen nur gemessene Werte, nennen ihren Wert auch als Text und sagen „nicht verfügbar", wenn es keinen gibt.
  - AK5: Bedienelemente sind mindestens 40 px hoch und zeigen Ruhe, Zeiger darüber, Fokus und deaktiviert sichtbar verschieden.
  - AK6: Der Auftraggeber hat Bildschirmfotos jeder Ansicht in beiden Farbschemata abgenommen.
  - AK7: Läuft ein Server, zerlegt der GPU-Speicher-Ring der Startseite das gemessene Belegte in Modell, Drafter und Vision (aus den Dateigrößen der geladenen Dateien) und den Rest als Kontext-Anteil, solange die gemessene Kontextlänge vorliegt; meldet die Engine die Höchstbelegung ihres KV-Caches (Radiance: `radiance:kv_cache_max_bytes` unter `/metrics`), zerlegt der Ring den Rest zusätzlich in KV-Cache (die gemeldete Höchstbelegung) und „Puffer & Treiber“; ohne KV-Meldung und ohne gemessene Länge heißt der Rest „Sonstiges belegt“. Der Modellanteil erkennt auch Radiance-Instanzpfade (`models[<id>].model`). Der Kontext-Anteil ist der Rest nach Abzug der Modelldateien und wird als solcher benannt (KV-Cache, Puffer, Treiber), nie als exakte KV-Cache-Größe; die Preset-Angaben ersetzen nie eine gemessene Länge oder Belegung. Passt die Summe der Dateien nicht ins Belegte, bleibt es bei Belegt/Frei; jeder Anteil steht auch als Text mit Größe und Prozent.
- **Details:** AK6 ist nicht automatisch prüfbar und wird als begründete Lücke geführt. UI-001, UI-004 (Höhen nach AK5 hier) und UI-005 gelten weiter.
- **Abhängigkeiten:** UI-001, UI-004, UI-005, UI-011
- **Quelle:** Auftraggeber am 17.12.2026 (Beispielbild) · Spec v1.13 §5 · E-043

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

### DEV-006 — Dienst zuerst
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Funktionen der Phasen 9 und 10 MÜSSEN vollständig im Hintergrunddienst umgesetzt, ohne Oberfläche bedienbar und geprüft sein, bevor Ansichten für sie entstehen.
- **Akzeptanzkriterien:**
  - AK1: Jede Funktion der Phasen 9 und 10 ist über die Befehle des Dienstes und über `infvr-ctl` auslösbar und abfragbar.
  - AK2: Ein Skript stellt fest, dass seit Beginn der Phase 9 unter `frontend/src` nichts geändert wurde außer den erzeugten Schnittstellentypen und ihrem Re-Export; es endet sonst mit einem Exit-Code ungleich 0.
  - AK3: Bedingung für Phase 11: Alle Tests der Phasen 9 und 10 bestehen gegen simulierte Engine, simulierte Container-Laufzeit, simulierte Download-Werkzeuge und hinterlegte Dateien des Rechners, und `tools/check-ak.ps1 -Phase 10` meldet keine unbegründete Lücke.
  - AK4: Bedingung für Phase 11: Ein echter Pi-Client führt über den Modell-Endpunkt und den festen Modellnamen eine Schleife mit Werkzeugaufruf und gestreamter Antwort vollständig aus; als Engine genügt die simulierte Engine mit hinterlegtem Gesprächsverlauf.
  - AK5: Die Freigabe ist mit Datum und Nachweis als Entscheidung in `decisions/` festgehalten, bevor Phase 11 beginnt.
- **Details:** Fehlerbehebungen an der bestehenden Oberfläche der Phasen 1 bis 8 bleiben erlaubt. Dass die simulierte Engine für AK4 genügt, hat der Auftraggeber am 13.12.2026 bestätigt (E-003); Einrichtung und Aufruf von Pi sind an dessen Dokumentation zu belegen. Ablauf: Spec v1.8 §4.1.
- **Abhängigkeiten:** DEV-003, GW-016
- **Quelle:** Steering-Brief vom 13.12.2026, §0 Gate 1 · Spec v1.8 · E-003

### DEV-007 — Rechnerabhängige Vorgaben erst nach Erhebung
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System DARF Vorgaben, die vom Zielrechner abhängen, nicht fest im Programm tragen und MUSS die Tatsachen des Rechners über austauschbare Schnittstellen ermitteln.
- **Akzeptanzkriterien:**
  - AK1: Kernelversion, Modulparameter, Belegung des GPU-Speichers, angeschlossene Bildschirme, freier Speicherplatz und Erreichbarkeit der Container-Laufzeit werden über Schnittstellen gelesen, für die Tests hinterlegte Dateien und Ausgaben einsetzen.
  - AK2: Vorgaben, die vom Rechner abhängen (gleichzeitige Anfragen, Speicherreserve, bevorzugte Engine), stehen in Vorlagen und Rezepten und sind dort als vorläufig gekennzeichnet, bis sie am Zielrechner belegt sind.
  - AK3: Die offenen Vorgaben und die dafür nötigen Tatsachen sind in einer Entscheidung aufgeführt; vor einem Test mit echter GPU werden die Tatsachen beim Auftraggeber erhoben.
- **Details:** Liste: E-004. Stand 13.12.2026: Die Bildschirme hängen an der R9700 (Präzisierung (y)); Kernelversion und Modulparameter sind offen. Ab Phase 10 gibt die Systemprüfung die Tatsachen selbst aus (START-007 AK6).
- **Abhängigkeiten:** DEV-003, DEV-004
- **Quelle:** Steering-Brief vom 13.12.2026, §0 Gate 2 · Spec v1.8 §4.2 · E-004

### DEV-008 — Entscheidungen festhalten
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Jede Entscheidung zu Umfang, Architektur, Technik oder Vorgehen MUSS im Ordner `decisions` als eigene Datei festgehalten werden.
- **Akzeptanzkriterien:**
  - AK1: Jede Datei nennt Nummer, Titel, Datum, Status, wer entschieden hat, was sie betrifft, Anlass, Entscheidung, Begründung, verworfene Alternativen und Folgen.
  - AK2: `bash decisions/_tools/build-index.sh` prüft Dateinamen, Pflichtfelder, Status und Verweise, erzeugt `decisions/index.md` und endet bei Verstößen mit einem Exit-Code ungleich 0.
  - AK3: Eine überholte Entscheidung bleibt stehen und verweist auf ihre Nachfolgerin.
  - AK4: Ein Vorschlag, den der Auftraggeber noch nicht bestätigt hat, ist als solcher gekennzeichnet; Requirements und Specs, die darauf beruhen, nennen ihn.
- **Details:** Regeln und Vorlage: `decisions/README.md`. Geführt seit dem 13.12.2026; ältere Entscheidungen stehen in den Abschnitten „Quellen und ihr Rang" und „Abweichungen, Lücken und Risiken" dieser Datei.
- **Quelle:** Präzisierung (v) · E-002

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
- **Anforderung:** Das System MUSS alle Daten lokal halten und DARF Verbindungen ins Netz nur für den Bezug und die Aktualisierung einer Engine und den Bezug eines Eintrags der Empfehlungsliste auf ausdrückliche Aktion des Benutzers sowie für die Suche nach neuen Engine-Versionen nach dessen Zustimmung veranlassen und in der ausgelieferten Anwendung keinen Netzwerkport öffnen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Netzwerkverkehr des Produkts (ohne den der Engine und ohne den Smoke-Test gegen den lokalen Server) über eine Sitzung ohne Engine-Bezug mitgeschnitten wird, DANN enthält er keine Verbindung zu externen Hosts; das gilt auch für die Programme, mit denen Assistent und Systemprüfung den Rechner prüfen.
  - AK2: Es gibt keine Nutzungsdatenerhebung. Für das Produkt selbst gibt es keine selbsttätige Prüfung auf Aktualisierungen; für Engines nur nach Zustimmung des Benutzers (ENG-019), in der Vorgabe nicht.
  - AK3: GEGEBEN die ausgelieferte Anwendung in der Vorgabe, DANN lauschen weder Oberfläche noch Hintergrunddienst auf einem TCP-Port. Ausnahmen, beide nur an der Loopback-Adresse: der vom Benutzer eingeschaltete Modell-Endpunkt (GW-001) und der Server-Modus des Container-Wegs (DIST-012).
  - AK4: GEGEBEN ein Rechner ohne Netzverbindung mit installierter Engine und Modellen im lokalen Cache, DANN sind alle Funktionen außer ENG-014, ENG-008 und dem Bezug nach DL-003 nutzbar.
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
- **Priorität:** SOLL  ·  **Phase:** 14  ·  **Engine-Bezug:** neutral  ·  **Status:** zurückgestellt
- **Anforderung:** Das System MUSS als installierbare, native Anwendung auch für macOS und Windows ausgeliefert werden.
- **Akzeptanzkriterien:**
  - AK1: Je Betriebssystem existiert ein Installationspaket (macOS: `.dmg`, Windows: `.msi`).
  - AK2: Engines, die auf dem jeweiligen System nicht nativ laufen, sind über eine Laufzeitumgebung nach ENG-010 steuerbar.
- **Details:** Von MUSS auf SOLL gesetzt: Der Auftraggeber nutzt Linux; die anderen Betriebssysteme sind nur für die Open-Source-Gemeinschaft von Belang und vorerst nachrangig. Im MVP gilt lediglich, dass die Kernlogik keine Abhängigkeit auf das Betriebssystem hat (DEV-003 AK5).
- **Abhängigkeiten:** ENG-010
- **Quelle:** CLAUDE.md · Spec §7 Phase 4 · Präzisierung · E-029 (Backlog)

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

Seit dem 13.12.2026 gilt „Web zuerst" ([Spec v1.8](../spec/infvr-v1.8-nachsteuerung.md) §3, E-001): Der Server-Modus mit der Oberfläche im Browser ist der Hauptweg, die Desktop-Pakete folgen in Phase 12.

### DIST-018 — Weboberfläche zuerst
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Neue Funktionen MÜSSEN zuerst für den Server-Modus mit der Oberfläche im Browser ausgeliefert und dort nachgewiesen werden; die Desktop-Pakete folgen in einer eigenen Phase.
- **Akzeptanzkriterien:**
  - AK1: Die Abnahme der Phasen 9 bis 11 erfolgt am Server-Modus; der Bau und die Prüfung der Desktop-Pakete (`tools/package.ps1`) sind dafür keine Bedingung.
  - AK2: Die Oberfläche bleibt eine Codebasis und spricht ausschließlich über die Transportschnittstelle mit dem Dienst (DEV-002 AK1).
  - AK3: Die Hülle der Desktop-Pakete baut in der Gesamtprüfung weiter mit, und ihre Tests ohne Fenster bestehen.
  - AK4: Bis Phase 12 erhält die Hülle keine neuen Funktionen.
- **Details:** DIST-001, DIST-002, DIST-009 und DIST-010 bleiben bestehen und umgesetzt; sie sind bis Phase 12 nachrangig. Das langfristige Ziel der nativen Anwendung bleibt (DIST-020).
- **Abhängigkeiten:** DIST-012, DEV-002
- **Quelle:** Präzisierung (u) · Spec v1.8 · E-001

### DIST-019 — Server-Modus ohne Container
- **Priorität:** MUSS  ·  **Phase:** 9  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS den Server-Modus (DIST-012) als eigenständiges Programm für den Rechner ausliefern, das ohne Container und ohne Desktop-Paket läuft.
- **Akzeptanzkriterien:**
  - AK1: Eine Version enthält ein Archiv für Linux auf x86_64 mit dem Programm des Server-Modus und dem Befehlsprogramm; nach dem Entpacken startet ein Befehl Dienst und Oberfläche an 127.0.0.1 und nennt die Adresse.
  - AK2: Das Programm startet auf frischem Debian 13 und Ubuntu 24.04 ohne weitere Pakete außer den Systembibliotheken der Distribution.
  - AK3: Auf ausdrücklichen Befehl richtet es einen Dienst des Benutzers ein, der mit der Anmeldung startet, und entfernt ihn auf Befehl wieder; beides ohne Administratorrechte.
  - AK4: Es gelten der Schutz nach DIST-015 und die Konfiguration nach DIST-016; Geheimnisse liegen im Schlüsselbund des Betriebssystems.
  - AK5: FALLS bereits eine Instanz mit demselben Datenverzeichnis läuft, DANN startet keine zweite; das Programm nennt die Adresse der laufenden.
  - AK6: Die Installationsanleitung beschreibt diesen Weg; die Prüfung der Dokumentation deckt ihn ab (START-002).
  - AK8: Das Archiv enthält neben den Programmen die leeren Ordner `konfiguration/`, `daten/`, `zwischenspeicher/` und `protokolle/`. Liegt `daten/` neben dem Programm, verwenden Programm und Befehlsprogramm diese Ordner für Konfiguration, Daten (Engines, Modelle), Zwischenspeicher und Zustand; Schalter und Variablen gehen vor, das Laufzeitverzeichnis bleibt unter `XDG_RUNTIME_DIR`. Ein neues Archiv über das alte entpackt lässt ihren Inhalt unberührt.
  - AK7: FALLS die Adresse der Oberfläche schon belegt ist (etwa durch einen Container des Container-Wegs), DANN endet das Programm mit einem Exit-Code ungleich 0 und nennt die Adresse, die wahrscheinlichen Ursachen und wie sie zu beheben sind; nicht nur den Fehler des Betriebssystems.
  - AK9: Der Bau (`tools/server-archiv.sh bauen`) erzeugt neben dem Archiv eine Freigabenotiz mit der Versionsnummer im Titel und im Namen: im Archiv als `infvr-server/RELEASE-<Version>.md` und als Begleitdatei `dist/infvr-server-<Version>-x86_64-linux.md`. Sie nennt Versions- und Bau-Metadaten (Bau-Revision, Erstellungszeit, Lizenz, Plattform, Inhalt, Start) und den Abschnitt der Version aus `CHANGELOG.md`; die Begleitdatei nennt zusätzlich Größe und SHA-256 des Archivs. Ältere Begleitdateien werden wie die Archive nach `dist-backup/` verschoben.
  - AK10: Der Bau erzeugt das Archiv ohne Versionsnummer als echte Datei `dist/infvr-server-x86_64-linux.tar.gz` (keine Verknüpfung) und dieselbe Datei zusätzlich mit Versionsnummer `dist/infvr-server-<Version>-x86_64-linux.tar.gz`; beide sind bytegleich. Ältere versionierte Archive werden wie bisher nach `dist-backup/` verschoben.
- **Details:** AK8 (14.12.2026, E-032): Der Auftraggeber will alles, was das Programm betrifft, bei seinem Ordner haben, wo immer er liegt. AK7 (14.12.2026): Beim ersten Test auf dem Zielrechner belegte ein Container des Container-Wegs, den `restart: unless-stopped` nach jedem Neustart wieder startet, den Port; das Programm meldete nur „Address already in use (os error 98)“. Nötig, weil Engines im Container vom Rechner aus gestartet werden (ENG-025, E-009). Das Container-Image des Produkts (DIST-011) bleibt für das Ausprobieren und für darin installierte Engines. Aufbau: Spec v1.8 §3.
- **Abhängigkeiten:** DIST-012, DIST-015, DIST-016, DIST-008, START-002
- **Quelle:** Spec v1.8 (abgeleitet) · E-001, E-009

### DIST-020 — Desktop-Pakete nachziehen
- **Priorität:** SOLL  ·  **Phase:** 12  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Desktop-Pakete MÜSSEN alle Funktionen der Phasen 9 bis 11 mit derselben Oberfläche anbieten, sobald diese im Server-Modus abgenommen sind.
- **Akzeptanzkriterien:**
  - AK1: Die Abnahmetests der Oberfläche laufen unverändert gegen die Hülle (DEV-002 AK2).
  - AK2: `tools/package.ps1` baut die Pakete und prüft sie Ende zu Ende.
  - AK3: Die Leistungsziele (DIST-006) sind für Server-Modus und Desktop-Paket gemessen und nebeneinander dokumentiert.
  - AK4: Was die Oberfläche im Browser in einem neuen Tab öffnet (etwa „Quelle öffnen“, UI-007/AK3), öffnet die Desktop-App im Standardbrowser des Systems; nur Adressen über HTTP(S), andere öffnet sie nicht.
- **Details:** Hält das langfristige Ziel der nativen Anwendung fest. Was sie über die Hülle hinaus braucht, entscheidet sich an der Messung nach AK3. AK4 (13.12.2026, abgeleitet): Die Web-Ansicht der Hülle öffnet keine weiteren Fenster; belegt an Tauri 2.11.6 und wry 0.55.1, die ohne eigenen Handler auf das Signal „create“ von WebKitGTK nicht reagieren, sodass ein Link mit `target="_blank"` dort ohne Wirkung bliebe. Vorgehen bis zur Abnahme der Ansichten der Phase 11: E-027 (Ansichten abgenommen und Phase 12 übernommen am 14.12.2026). Umsetzung (13.12.2026): AK1 – die Abnahmetests der Oberfläche laufen im vitest-Projekt „desktop“ gegen die nachgebildete Hülle, auch die der Phasen 9 bis 11; AK2 – `tools/package.ps1` ist Teil der Gesamtprüfung; AK3 – `tools/leistung-server.sh` misst den Server-Modus mit WebKitGTK als Browser, einmal eingestellt wie die Hülle und einmal mit den Vorgaben, und schreibt `docs/leistung.md`; AK4 – Befehl `open_url` der Hülle über `xdg-open`.
- **Abhängigkeiten:** DIST-018, DIST-002, DIST-006, DEV-002
- **Quelle:** Präzisierung (u) · Spec v1.11 §4 · E-001 · E-027

### DIST-021 — Protokoll des Server-Modus im Terminal
- **Priorität:** MUSS  ·  **Phase:** 12  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `infvr-server` MUSS im Terminal fortlaufend melden, was Dienst, Engine-Server, Modell-Endpunkt, Bezüge und Downloads tun, sodass sich ein Lauf ohne Oberfläche nachvollziehen lässt.
- **Akzeptanzkriterien:**
  - AK1: Jede Zeile des Protokolls steht auf der Standardfehlerausgabe und beginnt mit der Ortszeit `HH:MM:SS` und einem Bereich in eckigen Klammern (`server`, `engine`, `endpunkt`, `bezug`, `download`, `steuerung`); ein Ereignis ergibt eine Zeile.
  - AK2: Beim Start nennt es Version, Adresse und Datenverzeichnis; beim Beenden den Anlass und ob dabei ein Engine-Server beendet wurde.
  - AK3: Jeder Wechsel des Zustands des Engine-Servers ergibt eine Zeile: prüft, lädt herunter, startet (auch jeder neue Schritt), bereit mit Adresse, wird beendet, untätig, abgestürzt mit Exit-Code oder Signal und letzter Fehlermeldung. Beim Start nennt es Bezeichnung und Befehlszeile mit Platzhaltern statt geheimer Werte (FLAG-011/AK1). Fortschritt innerhalb eines Zustands ergibt keine weiteren Zeilen.
  - AK4: Modell-Endpunkt: Einschalten mit Adresse, Ausschalten und Fehler beim Lauschen je eine Zeile; jeder Modellwechsel beim Beginn mit Auslöser und Ziel, bei jedem neuen Abschnitt und am Ende mit Dauer und Ergebnis.
  - AK5: Bezüge von Engines und Downloads der Empfehlungsliste: Beginn, jeder neue Schritt und das Ende mit Ergebnis oder Grund des Fehlers je eine Zeile; der laufende Fortschritt ergibt keine Zeilen.
  - AK6: Hinweise des Dienstes und Ereignisse der Steuerungsebene (Wirkung einer Leitplanke, Stillstand) je eine Zeile, ohne Inhalte von Nachrichten (GW-014).
  - AK7: Mit `--ausgabe` oder `INFVR_AUSGABE=1` erscheint zusätzlich die Ausgabe der Engine und der Schritte eines Bezugs, zeilenweise, mit den Bereichen `engine-ausgabe` und `bezug-ausgabe`; ohne die Angabe nicht.
  - AK8: Ein langsames Terminal hält weder Engine noch Dienst auf; gehen dabei Ereignisse verloren, nennt eine Zeile ihre Anzahl.
- **Details:** Anlass (14.12.2026): Beim ersten Test auf dem Zielrechner zeigte das Terminal nach dem Start nichts mehr. Das Protokoll liest denselben Ereignisstrom wie die Oberfläche und ändert nichts am Ablauf. Einzelne Anfragen an den Modell-Endpunkt erscheinen nicht; das bleibt der Sitzungsaufzeichnung vorbehalten.
- **Abhängigkeiten:** DIST-019, PROC-011, GW-012, ENG-014, DL-005, GW-014
- **Quelle:** Wunsch des Auftraggebers vom 14.12.2026 · E-031

### DIST-022 — Versionsführung und Anzeige in der Oberfläche
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das Projekt SOLL seine semantische Version an allen Paketdateien einheitlich führen, Änderungen in einem Änderungsprotokoll festhalten und Version samt optionaler Bau-Revision in der Oberfläche anzeigen.
- **Akzeptanzkriterien:**
  - AK1: Ein Werkzeug (`tools/version.sh`) liest, prüft und erhöht die Version einheitlich in `Cargo.toml`, `crates/app-tauri/tauri.conf.json`, `frontend/package.json` und `frontend/package-lock.json`; Abweichungen lassen die Prüfung fehlschlagen.
  - AK2: `system.info` liefert neben `version` optional die beim Bau ermittelte Revisionskennung (`build`, etwa Kurz-Commit-Hash, im Container über `INFVR_BUILD_COMMIT` übergebbar); `CHANGELOG.md` führt die Versionen fort.
  - AK3: Neue und bisherige Oberfläche zeigen die laufende Version (mit optionaler Bau-Revision und Betriebsart) sichtbar in der Navigation bzw. Kopfzeile sowie kopierbar in den Einstellungen.
- **Abhängigkeiten:** DIST-008, DIST-016, UI-012
- **Quelle:** Auftraggeber am 19.12.2026

## Empfehlungen und Downloads

Eine gepflegte Liste empfohlener Images, Repositories und Modelldateien und ihr Bezug auf ausdrückliche Aktion; Aufbau in [`spec/infvr-v1.10-container-engines-und-downloads.md`](../spec/infvr-v1.10-container-engines-und-downloads.md) §7 und §8. Die Liste heißt **Empfehlungsliste**, um sie vom Modellkatalog (MDL-003 bis MDL-017) zu unterscheiden. Eine Suche nach Modellen gibt es weiterhin nicht (E-010).

### DL-001 — Empfehlungsliste
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS eine gepflegte Liste empfohlener Bestandteile (Engine-Images, Quellcode-Repositories, Modelldateien) führen und über den Dienst ausliefern.
- **Akzeptanzkriterien:**
  - AK1: Die Liste ist eine Textdatei außerhalb des Programms; mitgeliefert wird eine Vorlage.
  - AK2: Jeder Eintrag nennt Kennung, Gruppe, Titel, Art des Bezugs (`docker_pull`, `hf_download`, `git_clone`, `manual_only`), Adresse der Quelle, Engine, Einstufung, Begründung der Empfehlung und die Angaben seiner Art; außer bei `manual_only` auch die Größe auf dem Datenträger, bei Modellen den geschätzten GPU-Speicher.
  - AK3: FALLS die Liste fehlerhaft ist (Pflichtfeld fehlt, unbekannte Art, doppelte Kennung), DANN nennt die Meldung Datei, Eintrag und Grund; alle übrigen Funktionen bleiben nutzbar.
  - AK4: Einträge der Art `manual_only` haben keinen Bezug, nur die Quelle.
  - AK5: Je Eintrag ist vermerkt, welche Angaben an der Quelle geprüft sind; die Abfrage liefert den Vermerk mit.
  - AK6: Geladen wird nur, was in der gepflegten Empfehlungsliste steht (DL-003); neue Einträge gelangen über die gepflegte Fern-Aktualisierung (DL-011), eigene Bearbeitung (DL-009) oder ausdrückliche Übernahme aus der Radiance-Entdeckung (DL-012) hinein.
- **Details:** Mitgelieferte Einträge und ihr Prüfstand: Spec v1.10 §7; ab E-045 um Muse Glimmer 1.5 30B (Danielkgr IQ4R, Tangenius U5), Fern-Aktualisierung (DL-011) und Hugging-Face-Entdeckung für Radiance (DL-012) erweitert.
- **Quelle:** Steering-Brief vom 13.12.2026, §4 · Spec v1.10 · E-010

### DL-002 — Zustand je Eintrag
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Eintrag der Empfehlungsliste zeigen, ob er auf dem Rechner vorhanden ist.
- **Akzeptanzkriterien:**
  - AK1: Die Zustände sind „nicht vorhanden", „lädt", „unvollständig", „vorhanden" und „Fehler" (mit Grund).
  - AK2: „Vorhanden" heißt: Die Modelldatei liegt am Ablageort und kein unvollständiger Bezug ist vermerkt; das Image ist bei der Container-Laufzeit vorhanden; das Verzeichnis des Repositories existiert.
  - AK3: Die Abfrage nennt je Eintrag den lokalen Pfad, soweit vorhanden, und den freien Platz des Ziels.
  - AK4: Der Zustand wird ohne Verbindung ins Netz ermittelt.
  - AK5: Nach einem Neustart des Dienstes sind die Zustände dieselben wie davor; ein unterbrochener Bezug ist „unvollständig".
- **Abhängigkeiten:** DL-001
- **Quelle:** Steering-Brief vom 13.12.2026, §4 · Spec v1.10 §7

### DL-003 — Bezug auf ausdrückliche Aktion
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN der Benutzer den Bezug eines Eintrags auslöst, MUSS das System ihn als Auftrag im Hintergrund mit dem dafür vorgesehenen Werkzeug laden.
- **Akzeptanzkriterien:**
  - AK1: Je Art des Bezugs gibt es ein Werkzeug (Container-Laufzeit, Kommandozeile von Hugging Face, git); der Befehl je Art steht als Vorlage in der Liste, nicht im Programm, und jedes Argument wird einzeln übergeben, ohne Shell.
  - AK2: FALLS das Werkzeug fehlt, DANN nennt die Meldung es mit einem Installationshinweis (wie ENG-015); das Produkt installiert es nicht.
  - AK3: Ohne Aktion des Benutzers wird nichts geladen; vor dem Beginn nennt das System Quelle, Größe und Ziel und verlangt eine Bestätigung (DIST-005 AK5).
  - AK4: Der Auftrag gehört dem Dienst und läuft weiter, wenn keine Oberfläche verbunden ist; eine wieder verbundene zeigt ihn.
  - AK5: Höchstens ein Auftrag lädt gleichzeitig; weitere warten in der Reihenfolge ihres Eingangs.
  - AK6: Ein laufender Server der Engine wird durch einen Auftrag nicht beendet oder neu gestartet.
  - AK7: Die letzten Zeilen der Ausgabe des Werkzeugs sind einsehbar; ihr Speicher ist begrenzt (RES-001).
  - AK8: Aufträge sind gegen simulierte Werkzeuge ohne Netz testbar.
- **Details:** Die Form des Befehls der Kommandozeile von Hugging Face ist an der installierten Version zu belegen.
- **Abhängigkeiten:** DL-001, ENG-015, DIST-005, PROC-012
- **Quelle:** Steering-Brief vom 13.12.2026, §4 · Spec v1.10 §8

### DL-004 — Speicherplatz vor dem Bezug prüfen
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS der freie Speicherplatz des Ziels kleiner ist als die Größe des Eintrags zuzüglich einer Reserve, DARF das System den Bezug NICHT beginnen.
- **Akzeptanzkriterien:**
  - AK1: Die Reserve ist einstellbar (Vorgabe 10 GB); die Meldung nennt benötigten und freien Platz und das Ziel.
  - AK2: Bereits vorhandene Teile eines unterbrochenen Bezugs werden vom Bedarf abgezogen.
  - AK3: Für Images gilt die Ablage der Container-Laufzeit; FALLS sie nicht ermittelbar ist, DANN beginnt der Bezug mit einem Hinweis statt einer Sperre.
  - AK4: Geprüft wird beim Beginn des Auftrags, nicht beim Einreihen.
- **Abhängigkeiten:** DL-003
- **Quelle:** Steering-Brief vom 13.12.2026, §4 · Spec v1.10 §8

### DL-005 — Fortschritt eines Bezugs
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE ein Auftrag läuft, MUSS das System Fortschritt, Geschwindigkeit und voraussichtliche Restzeit als fortlaufende Ereignisse liefern.
- **Akzeptanzkriterien:**
  - AK1: Für Dateien und Repositories ergibt sich der Fortschritt aus der beobachteten Größe am Ziel gegen die erwartete Größe, unabhängig von der Ausgabe des Werkzeugs.
  - AK2: Für Images ergibt er sich aus der Zahl abgeschlossener gegen die Zahl aller Schichten; FALLS die Ausgabe der Laufzeit nicht lesbar ist, DANN ist der Fortschritt unbestimmt und nie ein falscher Wert.
  - AK3: Ereignisse entstehen höchstens einmal je Sekunde; Abschluss und Fehler sind eigene Ereignisse, ein Fehler mit Grund.
  - AK4: Die Geschwindigkeit ist ein gleitendes Mittel; die Restzeit ist „unbekannt", solange sie nicht bestimmbar ist.
  - AK5: Die Ereignisse erreichen jede verbundene Oberfläche über den Ereigniskanal des Dienstes.
- **Abhängigkeiten:** DL-003
- **Quelle:** Steering-Brief vom 13.12.2026, §4 · Spec v1.10 §8

### DL-006 — Bezug abbrechen und fortsetzen
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS einen laufenden oder wartenden Auftrag auf Wunsch abbrechen und einen unterbrochenen Bezug fortsetzen können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein laufender Auftrag abgebrochen wird, DANN sind das Werkzeug und seine Kindprozesse innerhalb von 10 s beendet, und der Eintrag ist „unvollständig".
  - AK2: Ein erneuter Bezug setzt fort, wo das Werkzeug das unterstützt; sonst beginnt er neu.
  - AK3: Unvollständige Teile entfernt nur eine eigene Aktion, die den frei werdenden Platz nennt.
  - AK4: FALLS der Dienst endet, DANN endet der laufende Auftrag mit ihm; es bleibt kein Werkzeug verwaist, und der Eintrag ist danach „unvollständig".
  - AK5: FALLS das Werkzeug scheitert (kein Netz, Zugriff verweigert), DANN ist der Eintrag im Zustand „Fehler" mit den letzten Zeilen der Ausgabe; es gibt keinen selbsttätigen Wiederholversuch.
- **Abhängigkeiten:** DL-003, PROC-008
- **Quelle:** Steering-Brief vom 13.12.2026, §4 · Spec v1.10 §8

### DL-007 — Ablage und Aufnahme in den Modellkatalog
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS geladene Modelle an einem einstellbaren Ort ablegen und im Modellkatalog führen.
- **Akzeptanzkriterien:**
  - AK1: Der Ablageort ist der Modellordner (MDL-018); in der Vorgabe liegt er im Datenverzeichnis. Modelle liegen dort nach Herausgeber und Repository geordnet.
  - AK2: Der Ablageort ist von selbst eine Quelle des Modellkatalogs (MDL-004); ein geladenes Modell erscheint dort ohne weiteres Zutun mit dem Verweis auf seinen Eintrag der Empfehlungsliste.
  - AK3: Innerhalb des Ablageorts schreibt und löscht das System nur, was es selbst geladen hat; für alle anderen Orte gilt MDL-015 unverändert.
  - AK4: Ein geladenes Modell löscht nur eine eigene Aktion mit Rückfrage; solange das laufende Preset es nutzt, wird sie verweigert.
  - AK5: Nach dem Bezug eines Modells bietet das System die zum Eintrag gehörende Vorlage an (CMD-009).
- **Abhängigkeiten:** DL-003, MDL-004, MDL-015, CMD-009
- **Quelle:** Steering-Brief vom 13.12.2026, §4 (abgeleitet) · Spec v1.10 §8.3

### DL-008 — Netz und Geheimnisse beim Bezug
- **Priorität:** MUSS  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System DARF beim Bezug nur die Quelle des Eintrags und nur während eines vom Benutzer ausgelösten Auftrags erreichen und MUSS Zugangsdaten dabei geheim halten.
- **Akzeptanzkriterien:**
  - AK1: Außerhalb eines laufenden Auftrags veranlasst die Empfehlungsliste keine Verbindung ins Netz (DIST-005 AK1).
  - AK2: Ein Zugangstoken kommt aus dem Schlüsselbund (MDL-002) und geht über die Umgebung an das Werkzeug; es erscheint weder im angezeigten Befehl noch in Ausgabe, Ereignissen oder Protokollen.
  - AK3: Ohne Netz bleiben Liste und Zustände nutzbar; ein Bezug endet mit einem Fehler, der das nennt.
  - AK4: Das Produkt lädt nur über die in der Liste genannten Werkzeuge und führt nichts Geladenes aus, außer einem Image als Engine nach ENG-025.
- **Abhängigkeiten:** DL-003, DIST-005, MDL-002, FLAG-011
- **Quelle:** CLAUDE.md („lokal und privat") · Steering-Brief vom 13.12.2026, §4 · E-010

### DL-009 — Empfehlungsliste pflegen
- **Priorität:** SOLL  ·  **Phase:** 10  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Benutzer MUSS die Empfehlungsliste ändern und um eigene Einträge ergänzen können.
- **Akzeptanzkriterien:**
  - AK1: Eine eigene Fassung geht der mitgelieferten Vorlage vor; die Vorlage ist wiederherstellbar.
  - AK2: Beim Speichern gilt die Prüfung nach DL-001 AK3; eine fehlerhafte Fassung wird nicht übernommen.
  - AK3: Eine neuere mitgelieferte Vorlage ersetzt eine eigene Fassung nicht; das System weist auf den Unterschied hin.
- **Details:** Gleiches Vorgehen wie bei den Rezepten (ENG-017).
- **Abhängigkeiten:** DL-001, ENG-017
- **Quelle:** abgeleitet (Abweichung 14)

### DL-010 — Zweite Teildatei eines geteilten Modells bereitstellen
- **Priorität:** KANN  ·  **Phase:** 14  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** zurückgestellt
- **Anforderung:** WO ein Eintrag der Empfehlungsliste die zweite Teildatei eines geteilten Modells nennt, MUSS das System sie unter dem Namen bereitstellen, den die erste Teildatei erwartet.
- **Akzeptanzkriterien:**
  - AK1: Nach dem Bezug beider Teile liegt neben der ersten Teildatei eine Verknüpfung mit dem erwarteten Namen (`<Präfix>-00002-of-00002.gguf`), die auf die zweite zeigt; kopiert wird nichts.
  - AK2: WENN einer der Teile gelöscht wird, DANN entfernt das System die Verknüpfung.
  - AK3: Das Verhalten ist in einem Verzeichnis für Tests ohne Engine prüfbar.
- **Details:** Bleibt zurückgestellt, obwohl ENG-031 umgesetzt ist (E-040): `llama-server` findet weitere Teile mit den üblichen Namen neben der ersten Datei selbst und nimmt abweichende Orte über `--shard`; die Empfehlungsliste nennt keine GGUF-Dateien.
- **Abhängigkeiten:** DL-007, ENG-031
- **Quelle:** Steering-Brief vom 13.12.2026, §3 C und §4 · E-029 (Backlog) · E-040

### DL-011 — Empfehlungsliste aus der Ferne aktualisieren und Begleitdateien laden
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die gepflegte Empfehlungsliste aus einer einstellbaren Quelle über HTTPS aktualisieren können (auf Klick und bei erlaubter Update-Suche höchstens einmal je 24 Stunden) sowie Einträge mit Begleitdateien (etwa angepassten Chat-Templates) vollständig laden und in Vorlagen über `{model_dir}` einbinden.
- **Akzeptanzkriterien:**
  - AK1: Die Adresse der gepflegten Liste ist einstellbar (`recommendations_url`, Vorgabe: `empfehlungen.toml` des Projekts auf GitHub; leer schaltet die Aktualisierung ab). Auf ausdrückliche Aktion (`recommendations.sync`) holt der Dienst die Liste, prüft sie nach DL-001 AK3 und legt sie getrennt neben der eigenen Fassung ab (`empfehlungen-remote.toml`); fehlerhafte Antworten werden verworfen.
  - AK2: Eine gültige entfernte Fassung gilt vor der mitgelieferten, sobald ihre Version mindestens so hoch ist (`origin = "remote"`), ersetzt aber nie eine eigene Fassung (`own`, DL-009 AK3). Liegen neuere kuratierte Einträge vor, meldet das System deren Zahl und übernimmt fehlende Einträge auf ausdrückliche Aktion (`recommendations.merge_curated`), ohne bestehende eigene Einträge zu überschreiben.
  - AK3: Selbsttätig aktualisiert das System nur beim Öffnen der Oberfläche, nur bei erteilter Zustimmung (`update_search = "allowed"`, ENG-019) und höchstens einmal in 24 Stunden (`recommendations.sync_auto`). Ohne Zustimmung erfolgt keine Netzverbindung (DL-008 AK1).
  - AK4: Einträge der Art `hf_download` dürfen zusätzliche Dateien im selben Repository nennen (`extra_files`, relativ und geprüft); sie werden im selben `hf`-Aufruf geladen, bei Zustand „vorhanden“ mitgeprüft und beim Entfernen/Löschen mitbereinigt. Vorlagen unterstützen neben `{model_path}` den Platzhalter `{model_dir}` für den Ordner der Modelldatei.
- **Abhängigkeiten:** DL-001, DL-008, DL-009, ENG-019, CMD-009
- **Quelle:** Auftraggeber vom 21.12.2026 · E-045

### DL-012 — Neue Radiance-Modelle auf Hugging Face entdecken und übernehmen
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** Radiance  ·  **Status:** Entwurf
- **Anforderung:** Der Marketplace MUSS auf ausdrückliche Aktion neu veröffentlichte Radiance-Modelle (`.rad`) über die Hugging-Face-Schnittstelle abrufen und einzelne Funde geprüft in die eigene Empfehlungsliste übernehmen können.
- **Akzeptanzkriterien:**
  - AK1: Erst auf ausdrückliche Aktion (`recommendations.discover`, optional mit Suchbegriff und Sortierung nach Aktualität, Beliebtheit oder Downloads) fragt der Dienst die Hugging-Face-Schnittstelle nach Radiance-Modellen ab, filtert auf Repositories mit `.rad`-Dateien, erkennt beiliegende `.jinja`-Vorlagen und kennzeichnet bereits im Marketplace enthaltene Einträge.
  - AK2: WENN der Benutzer einen Fund in den Marketplace übernimmt (`recommendations.import_hf`), DANN liest der Dienst die genaue Dateigröße über die Dateiliste des Repositories, erzeugt einen gültigen Eintrag (`repo`, `file`, `source_url`, `engine`, `disk_bytes` als geprüft markiert; geschätzter GPU-Speicher als ungeprüft) und speichert ihn in der eigenen Empfehlungsliste, sodass der reguläre Bezug (DL-003 bis DL-007) sofort nutzbar ist.
  - AK3: Abruf und Übernahme sind über einen umlenkbaren Endpunkt (`INFVR_HF_API_BASE`) vollständig ohne Netz gegen lokale Antworten testbar.
- **Abhängigkeiten:** DL-001, DL-003, DL-008, DL-009, DL-011
- **Quelle:** Auftraggeber vom 21.12.2026 · E-045

## Steuerschnittstelle

Benannte HTTP-Adressen für Skripte und andere Werkzeuge, als Abbildung auf die Befehle des Dienstes; Tabelle der Adressen in [`spec/infvr-v1.11-steuerschnittstelle-und-oberflaeche.md`](../spec/infvr-v1.11-steuerschnittstelle-und-oberflaeche.md) §2. Die Oberfläche spricht weiter über ihre Transportschnittstelle (E-013).

### CTL-001 — Steuerschnittstelle über HTTP
- **Priorität:** SOLL  ·  **Phase:** 11  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Dienst MUSS im Server-Modus Zustand, Umschalten des Ziels, Presets, Empfehlungsliste, Downloads und Kennzahlen über benannte HTTP-Adressen anbieten, die ohne Kenntnis seiner Befehlsschnittstelle nutzbar sind.
- **Akzeptanzkriterien:**
  - AK1: Es gibt die Adressen der Tabelle in Spec v1.11 §2 mit den dort genannten Methoden.
  - AK2: Jede Adresse ruft denselben Befehl des Dienstes auf wie die Oberfläche; ein Test je Adresse vergleicht Ergebnis und Wirkung.
  - AK3: Antworten sind JSON mit festen Feldnamen; ihre Typen entstehen aus derselben Quelle wie die übrigen Schnittstellentypen (DEV-002 AK3), und eine erzeugte Beschreibung liegt der Dokumentation bei.
  - AK4: Fehler tragen einen passenden Statuscode und die Form nach GW-008.
- **Abhängigkeiten:** DIST-012, DEV-002, GW-016, DL-001, DL-003, DEV-006
- **Quelle:** Steering-Brief vom 13.12.2026, §4 und §6 Phase 3 · Spec v1.11 · E-013

### CTL-002 — Fortlaufende Ströme
- **Priorität:** SOLL  ·  **Phase:** 11  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Dienst MUSS Fortschritt der Downloads, Terminalausgabe und Ereignisse der Wächter als fortlaufende Ströme über HTTP anbieten.
- **Akzeptanzkriterien:**
  - AK1: Die Ströme sind Server-Sent Events an den Adressen der Tabelle in Spec v1.11 §2.
  - AK2: WENN ein Client mit der Kennung des letzten erhaltenen Ereignisses wieder verbindet, DANN erhält er, was der begrenzte Speicher noch hält.
  - AK3: Ein langsamer Client hält den Dienst nicht auf; verlorene Ereignisse meldet der Strom als Lücke.
  - AK4: WENN ein Client die Verbindung schließt, DANN läuft für ihn nichts weiter.
- **Details:** Der Speicher je Strom ist nach Zahl (512 Ereignisse) und Größe (1 MiB) begrenzt, damit RES-001 auch mit gebündelter Ausgabe gilt. Gefunden am 13.12.2026 bei der Messung nach DIST-020/AK3: Solange nur die Zahl begrenzt war, wuchs `infvr-server` über sechs Fluten der simulierten Engine von 8 auf 68 MB; seither bleibt er nach der ersten Flut stehen.
- **Abhängigkeiten:** CTL-001, DL-005, TERM-001, RES-001
- **Quelle:** Steering-Brief vom 13.12.2026, §4 und §6 Phase 3 · Spec v1.11

### CTL-003 — Schutz der Steuerschnittstelle
- **Priorität:** MUSS  ·  **Phase:** 11  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Für jede Adresse der Steuerschnittstelle MUSS derselbe Schutz gelten wie für den Server-Modus.
- **Akzeptanzkriterien:**
  - AK1: Für alle Adressen einschließlich der Ströme gilt DIST-015 unverändert (Prüfung von `Host` und `Origin`, Zugangsschlüssel, Sitzung).
  - AK2: Ändernde Adressen nehmen nur einen Körper mit `Content-Type: application/json` an.
  - AK3: Ein Test geht die Tabelle der Adressen durch und stellt fest, dass keine ohne den Schutz antwortet.
- **Abhängigkeiten:** CTL-001, DIST-015
- **Quelle:** DIST-015 (abgeleitet) · Abweichung 19

## Statistik und Auswertung

Lokale, datenschutzfreundliche Erfassung von Nutzungs-, Leistungs-, Zuverlässigkeits- und Hardware-Kennzahlen ohne Inhalte von Anfragen oder Antworten (GW-014, DIST-005, E-046).

### STAT-001 — Lokale Nutzungs- und Leistungsstatistik
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Dienst MUSS für jede Anfrage über den Modell-Endpunkt, jeden Serverlauf, jeden Modellwechsel, jeden Wächter-Eingriff sowie während eines bereiten Servers für GPU-Last und Energieverbrauch reine Zahlen- und Strukturmetadaten erfassen, ohne Inhalte von Anfragen oder Antworten zu speichern.
- **Akzeptanzkriterien:**
  - AK1: Der Modell-Endpunkt erfasst für gestreamte (SSE) und nicht gestreamte (JSON) Antworten passiv Zeitstempel, angefragten Modellnamen, Template-Name, Engine-Art, Pfad, Status, Ergebnis (`ok`, `error`, `aborted`, `rejected`), Wartezeit, Zeit bis zum ersten Token (TTFT), Gesamtdauer sowie Eingabe-, Ausgabe-, Cache- und Denk-Tokens (`usage` bzw. `timings`) und die Reasoning-Stufe der Anfrage (`reasoning_effort` bzw. `reasoning.effort` oder `output_config.effort`, soweit angegeben; bei weitergereichten Anfragen die wirksame Stufe nach Leitplanken), den Absender (`X-InfVR-Client` bzw. `User-Agent`, nur geschlossene Kennungen, niemals der Roh-Header), die Anfrageart aus Pfad und Strukturfeldern (`tools`, `response_format`), darunter Fortsetzungen nach Werkzeug-Ergebnis und die Anzahl der Werkzeuge, und die Draft-Akzeptanz der Spekulation (MTP/DFlash) passiv aus der Antwort (`timings.draft_n`/`draft_n_accepted` bzw. `metrics.speculative_decoding`), soweit die Engine sie meldet, ohne Inhalte oder Zugangsdaten zu speichern (GW-014).
  - AK2: Serverläufe (Start, Bereit, Beenden/Absturz/Wechsel), Modellwechsel, Stillstände und Leitplanken-Eingriffe werden in derselben Zeitleiste festgehalten.
  - AK3: Solange ein Engine-Server im Zustand „bereit“ läuft (und nie im Leerlauf, RES-003/AK7), erfasst der Dienst GPU-Auslastung, VRAM, Temperatur und Leistungsaufnahme alle 10 s und verdichtet sie zu 60-Sekunden-Abschnitten mit geschätzter Energie (`Wh`).
  - AK4: Die optionale Einstellung `analytics_include_usage` (Vorgabe `false`) ergänzt bei gestreamten Vervollständigungs-Anfragen `stream_options.include_usage = true`, sofern der Client dieses Feld nicht selbst gesetzt hat; nicht gestreamte Anfragen und ausdrückliche Client-Angaben bleiben unverändert.
- **Abhängigkeiten:** GW-001, GW-014, GW-022, RES-003, DIST-005
- **Quelle:** Auftraggeber vom 21.12.2026 · E-046; Reasoning-Stufe vom 23.12.2026 · E-055; Absender und Anfrageart vom 23.12.2026 · E-056; Draft-Akzeptanz vom 23.12.2026 · E-058

### STAT-002 — Dauerhafte lokale Ablage, Aufbewahrung, Export und Zurücksetzen
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die erfassten Statistik-Datensätze lokal, dauerhaft und speicherbegrenzt ablegen, nach einstellbarer Frist bereinigen sowie als JSON oder CSV exportieren und nach Bestätigung zurücksetzen können.
- **Akzeptanzkriterien:**
  - AK1: Datensätze werden als zeilengetrenntes JSON (`analytics.jsonl`) mit Zugriffsrechten `0600` ausschließlich im Datenverzeichnis des Dienstes abgelegt und überdauern Neustarts; beschädigte Restzeilen werden beim Laden übersprungen, ohne den Start zu stören.
  - AK2: Die Aufbewahrungsfrist `analytics_retention_days` (Vorgabe `90`, Bereich `0` bis `3650`; `0` schaltet die Aufzeichnung ab) bereinigt abgelaufene Einträge beim Start und bei Verdichtung und begrenzt die Datei auf höchstens 50 MiB.
  - AK3: `analytics.export` erzeugt einen JSON- oder CSV-Export ohne Gesprächsinhalte; `analytics.reset` löscht den gespeicherten Verlauf erst nach ausdrücklicher Bestätigung (`confirm: true`).
- **Abhängigkeiten:** STAT-001, RES-001, DIST-005
- **Quelle:** Auftraggeber vom 21.12.2026 · E-046

### STAT-003 — Auswertung nach Zeitraum und Modell
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Dienst MUSS die gespeicherten Statistik-Datensätze nach wählbarem Zeitraum und optionalem Modellfilter zu Kennzahlen, Zeitreihen, Modell-Aufschlüsselung und Hardware-Bilanz zusammenfassen und über Befehls- und Steuerschnittstelle bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: `analytics.summary` wertet die Zeiträume `24h`, `7d`, `30d`, `90d` und `all` (optional nach Template/Modell gefiltert) aus und liefert Gesamtzahlen, Fehler-/Abbruchquoten, Cache-Trefferquote, TTFT- und Token/s-Perzentile (Mittel, p50, p95), Zeitreihen-Eimer (stündlich für `24h`, täglich sonst; mit `day` nur der gewählte Kalendertag in Stunden-Eimern), Modell-Aufschlüsselung, Zuverlässigkeitszähler sowie GPU-/Energie-Bilanz.
  - AK2: Dieselbe Auswertung ist über die HTTP-Steuerschnittstelle als `GET /api/analytics` unter denselben Schutzregeln (CTL-003) erreichbar.
- **Abhängigkeiten:** STAT-001, STAT-002, CTL-001, CTL-003
- **Quelle:** Auftraggeber vom 21.12.2026 · E-046

### STAT-004 — Statistik auf Start (neue Oberfläche) und Ansicht „Statistik“ (bisherige)
- **Priorität:** SOLL  ·  **Phase:** 13  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die neue Oberfläche MÜSSE die Statistik (Zeitraumwahl, Kennzahlen, SVG-Diagrammen, Modell-Tabelle, Export und Zurücksetzen) ohne eigenen Eintrag in der Navigation auf der Startseite anbieten; die bisherige Oberfläche behält ihre eigene Ansicht „Statistik“ in der Navigation bei. Die Startseite zeigt eine kompakte Tagesübersicht.
- **Akzeptanzkriterien:**
  - AK1: In der neuen Oberfläche bietet die Startseite unterhalb der laufenden Zone die Statistik an: Zeitraumwahl (`24 h`, `7 Tage`, `30 Tage`, `90 Tage`, `Gesamt`), Modellfilter, Kennzahl-Kacheln, interaktive SVG-Diagramme ohne feste Farbwerte (UI-013), Modell-Aufschlüsselung, Liste der letzten Anfragen (nur Metadaten) mit einzeln abschaltbaren Spalten über eine Auswahl mit Häkchen, JSON-/CSV-Export sowie Zurücksetzen mit Rückfrage; die Navigation (UI-012) führt keinen eigenen Eintrag „Statistik“. Die bisherige Oberfläche behält die eigene Ansicht „Statistik“ über die Navigation mit denselben Funktionen bei (E-060).
  - AK2: Die Startseite (`Start`) zeigt eine kompakte „Heute“-Karte (Anfragen, Tokens, mittleres Tempo, Energie); ihr Sprung führt in der neuen Oberfläche innerhalb derselben Seite zur Statistik (Anker) und in der bisherigen zur Ansicht „Statistik“. Beide neuen Einstellungen (`analytics_retention_days`, `analytics_include_usage`) sind in beiden Oberflächen unter „Einstellungen“ erreichbar.
  - AK3: Die Einstellungen zeigen direkt an der Aufbewahrungsfrist `analytics_retention_days` in beiden Oberflächen die aktuell von der Statistikdatei belegte Speichergröße an (0, wenn noch keine Statistikdatei vorhanden ist); die Angabe folgt jeder Änderung der Einstellung, ohne dass die Ansicht neu geladen werden muss.
- **Abhängigkeiten:** STAT-002, STAT-003, UI-012, UI-013
- **Quelle:** Auftraggeber vom 21.12.2026 · E-046; Speicherbelegung am 23.12.2026; Zusammenlegung auf Start (neue Oberfläche) am 24.12.2026 · E-060
