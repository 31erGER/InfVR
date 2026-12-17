# InfVR

## Ziel

Eine schlanke Desktop-Anwendung, die lokale Inferenz-Engines bedient – so wie LM Studio es für llama.cpp tut, aber ohne die Engine selbst zu enthalten. Die App startet, überwacht und beendet den Prozess einer installierten Engine und zeigt dessen Terminalausgabe.

Der Mehrwert liegt in der Parameter-Oberfläche: **Alle** Einstellungen der Engine sind sichtbar, gruppiert, durchsuchbar und über Bedienelemente setzbar, ohne sie auswendig zu kennen. Einstellungen werden je Modell als Preset gespeichert. Die Oberfläche darf anders aufgebaut sein als die von LM Studio, wenn das besser zur Engine passt.

## Verbindliche Dokumente

| Dokument | Rolle |
|---|---|
| `req/18-zielprodukt-engine-launcher.md` | **Maßgeblich.** Testbare Requirements mit IDs, Akzeptanzkriterien und Phase. |
| `spec/infvr-v1.0.md` + `spec/infvr-v1.1-aenderungen.md` | Architektur, Datenmodell, Phasenplan. v1.1 geht v1.0 vor. |
| `spec/infvr-v1.2-modellkatalog.md` | Modellkatalog (Phase 4): Verweise auf Modelle auf dem Datenträger. Entwurf, noch nicht abgenommen. |
| `spec/infvr-v1.3-inbetriebnahme.md` + `spec/infvr-v1.4-installationswege.md` | Phase 5: Schnellstart, Ersteinrichtung, veröffentlichte Pakete, Container-Image mit Server-Modus. Entwurf. |
| `spec/infvr-v1.5-engine-verwaltung.md` | Phase 6: Engine-Updates suchen und einspielen, Vorversion, Radiance beziehen. Entwurf. |
| `spec/infvr-v1.6-modellwechsel.md` | Phase 7: Modell-Endpunkt, Modellwechsel auf Anfrage. Entwurf. |
| `spec/infvr-v1.7-oberflaechenstil.md` | Phase 8: Oberflächenstil nach Entwurf E1, helles und dunkles Farbschema. Entwurf. |
| `spec/infvr-v1.8-nachsteuerung.md` | Nachsteuerung vom 13.12.2026: Web zuerst, Dienst zuerst, Phasen 9 bis 13, geprüfte und ungeprüfte Angaben des Steering-Briefs. Entwurf, am 13.12.2026 zur Umsetzung freigegeben. |
| `spec/infvr-v1.9-steuerungsebene.md` | Phase 9: fester Modellname, Leitplanken, Freigabe des GPU-Speichers, Stillstandswächter. Entwurf, am 13.12.2026 zur Umsetzung freigegeben. |
| `spec/infvr-v1.10-container-engines-und-downloads.md` | Phase 10: Engines im Container, Prüfungen des Rechners, Preset-Vorlagen, Empfehlungsliste und Downloads. Entwurf, am 13.12.2026 zur Umsetzung freigegeben. |
| `spec/infvr-v1.11-steuerschnittstelle-und-oberflaeche.md` | Phasen 11 und 12: Steuerschnittstelle über HTTP, Ansichten, Desktop-Pakete nachziehen. Entwurf, am 13.12.2026 zur Umsetzung freigegeben. |
| `spec/infvr-v1.12-umbau-auf-den-hauptzweck.md` | Phase 13: jedes Preset per Modellname erreichbar, Startseite, Einrichtungsassistent, Begriffe, Radiance im Container, llama.cpp für GGUF-Modelle. Entwurf, am 17.12.2026 beauftragt. |
| `spec/infvr-v1.13-neue-oberflaeche.md` | Phase 13: neue Oberfläche (Bedienkonzept, Gestaltung) neben der bisherigen, Umschalter in den Einstellungen. Entwurf, am 17.12.2026 beauftragt. |
| `backlog.md` | Zurückgestellte Einträge (native Desktop-Anwendung, macOS und Windows, entfernte Laufzeitumgebungen, mehrere Server). Gebaut wird daraus erst nach Freigabe. |
| `decisions/` | Alle Entscheidungen seit dem 13.12.2026, je eine Datei mit Status; `decisions/index.md` nennt, was der Auftraggeber noch bestätigen muss. |
| `req/19-zielabgleich.md`, `req/00`–`17` | LM-Studio-Referenz und ihre Zuordnung zum Ziel. Nachschlagewerk, kein Auftrag. |
| `REQUEST_TO_SPEC.md` | Ursprünglicher Wunsch: alle Einstellungen sichtbar. |
| `design/` | Oberflächenentwürfe (Aufbau: Reihe D; Stil: Entwurf E1). Vorlage für Aufbau und Gestaltung, nicht maßgeblich. |

Bei Widerspruch gilt `req/18`. Wer dort etwas ändert, führt danach `pwsh req/_tools/build-index.ps1` aus; das Skript prüft IDs, Pflichtfelder und Verweise und erzeugt `req/index.md`.

## Grundsätze

- **Lose Kopplung.** Die App implementiert keine Engine und enthält keinen Engine-Code, damit sie nicht auf jedes Engine-Update gepatcht werden muss. Parameter werden zur Laufzeit aus der installierten Engine ermittelt und nie fest im Programm hinterlegt. Die App sucht selbsttätig nach neuen oder geänderten Parametern und passt sich an Engine-Updates an.
- **Engines austauschbar** hinter einer Adapter-Schnittstelle: vLLM (Python, Kommandozeilen-Flags), Radiance ab 2.0 (kompiliertes Programm, YAML-Konfigurationsdatei) und seit Phase 13 llama.cpp (`llama-server`, Kommandozeilen-Flags, GGUF-Modelle; E-040). Radiance soll nativ kompiliert und performant laufen. Unterschiedliche Rechen-Backends (z. B. ROCm, CUDA, Vulkan) werden als getrennte Installationen geführt; Vulkan gibt es nur für llama.cpp und ist dort die empfohlene Variante. Ab Phase 10 kann eine Engine auch in einem eigenen Container laufen (etwa Paiton, Radiance, llama.cpp); die App steuert ihn über das Kommandozeilenprogramm der Container-Laufzeit.
- **Wissen über Engines, Modelle und den Rechner steht in Datendateien**, nicht im Programm: Rezepte (Bezug, Container-Optionen, Prüfungen des Rechners), Preset-Vorlagen, Regelsätze der Leitplanken, Empfehlungsliste. Jede Angabe darin nennt ihre Quelle und ob sie geprüft ist; Ungeprüftes blockiert nie.
- **Engines beziehen.** Die App darf Engines zum Download anbieten, ähnlich wie LM Studio seine Backends, und installiert sie auf ausdrückliche Aktion in ein eigenes Verzeichnis. Sie prüft Voraussetzungen wie Python und gibt Installationshinweise, wenn etwas fehlt oder veraltet ist. Sie sucht auf Knopfdruck nach neuen Engine-Versionen, nach einmaliger Zustimmung auch selbsttätig; installiert und aktualisiert wird nur auf ausdrückliche Aktion. Systempakete, Treiber und GPU-Laufzeiten installiert sie nie selbst; auf ausdrücklichen Klick öffnet sie höchstens ein Terminal mit dem im Rezept hinterlegten Befehl, den der Benutzer dort selbst bestätigt (E-033).
- **Server überlebt die Oberfläche.** Ein Hintergrunddienst besitzt den Engine-Prozess. Das Schließen der Oberfläche wird mit einer Warnung quittiert; der Server darf weiterlaufen, die Oberfläche gibt ihre Ressourcen frei. Beim Wiederöffnen zeigt sie dieselbe Instanz, sodass Oberfläche und Engine-Prozess immer verbunden bleiben. Vorerst höchstens ein Server gleichzeitig.
- **Ein Modell zur Zeit.** Es ist immer höchstens ein Modell geladen. Über einen festen, abschaltbaren Modell-Endpunkt löst eine Anfrage mit einem anderen Modellnamen den Wechsel aus: Die App beendet den laufenden Server, wartet, bis dessen GPU-Speicher frei ist, und startet das Standard-Preset des angefragten Modells. Clients können einen festen Modellnamen verwenden (Vorgabe `local-default`), der auf ein gewähltes Ziel-Preset zeigt, und müssen dann weder Engine noch Modell kennen. Die App leitet Anfragen unverändert durch und implementiert selbst keine Inferenz. Einzige Ausnahme: Leitplanken, die der Benutzer an einem Preset anwendet; sie ändern nur benannte Felder, und jede Wirkung ist sichtbar.
- **Lokal und privat.** Keine Telemetrie. In der Vorgabe keine selbsttätigen Netzwerkzugriffe und kein offener Netzwerkport in der ausgelieferten App. Verbindungen ins Netz nur für einen vom Benutzer ausgelösten Bezug einer Engine oder eines Eintrags der Empfehlungsliste und, nach einmaliger Zustimmung, für die Suche nach Engine-Updates. Ports nur an der Loopback-Adresse und nur für den vom Benutzer eingeschalteten Modell-Endpunkt und den Server-Modus des Container-Wegs. Geheimnisse nur im Schlüsselbund des Betriebssystems.
- **Sparsam und reaktionsfähig.** Begrenzter Speicher (Ringspeicher für die Ausgabe), nebenläufige Verarbeitung, die Oberfläche blockiert nie.

## Nicht-Ziele

Kein Chat (Ausnahme: Smoke-Test mit einem einzelnen Prompt), kein RAG, keine Agenten, keine Modellsuche, kein Modell-Download durch die App außer den Einträgen der Empfehlungsliste auf ausdrückliche Aktion, keine Cluster.

## Plattform und Technik

- **Linux zuerst** (x86_64). macOS und Windows sind nachrangig und folgen später für die Open-Source-Gemeinschaft; die Kernlogik bleibt frei von Betriebssystem-Abhängigkeiten.
- **Web zuerst** (seit 13.12.2026): Neue Funktionen entstehen für den Server-Modus (`infvr-server`, Oberfläche im Browser) und werden dort abgenommen; er wird als eigenständiges Programm für den Rechner und als Container-Image ausgeliefert. Die Desktop-Pakete (`.deb`, AppImage) bleiben erhalten, werden bis Phase 12 nicht erweitert und dann nachgezogen; die native Anwendung bleibt aus Leistungsgründen das langfristige Ziel.
- **Rust** für die gesamte Anwendungslogik; Tauri v2 mit der Web-Ansicht des Systems als Hülle. Kein Electron, kein gebündelter Browser.
- **Entwicklungsmodus:** Der Dienst läuft als lokaler Server und die Oberfläche in einem beliebigen Browser. Entwicklung und Auslieferung nutzen dieselbe Oberfläche und dieselbe Logik.

## Vorgehen

- **Spec-getrieben:** Gebaut wird, was in `req/18` steht. Fehlt etwas oder passt etwas nicht, zuerst das Requirement ändern, dann den Code.
- **Testgetrieben (TDD):** Erst der fehlschlagende Test, dann die Implementierung. Jeder Test trägt die Kennung seines Akzeptanzkriteriums (`<ID>/AK<n>`).
- **Ohne GPU testbar:** Kernlogik und Adapter laufen gegen eine simulierte Engine. Linux-spezifische Tests und Tests gegen ein echtes vLLM laufen in einem Container; echtes vLLM steht in diesem Projekt nur als Container zur Verfügung.
- **Phasen** gemäß `req/index.md`, Abschnitt „Zielprodukt nach Phase". Umgesetzt sind 1 bis 13; Phase 13 ist der Umbau auf den Hauptzweck (`spec/infvr-v1.12-umbau-auf-den-hauptzweck.md`, E-034; Abnahme auf dem Zielrechner offen), Phase 14 ist zurückgestellt (E-029, `backlog.md`; E-028 und E-029 nennen sie noch Phase 13): Vorrang haben Linux, eine benutzbare Weboberfläche und die volle Funktion des Dienstes; die Nachsteuerung vom 13.12.2026 bringt 9 bis 13 (`spec/infvr-v1.8-nachsteuerung.md` §5).
- **Dienst zuerst:** Die Funktionen der Phasen 9 und 10 entstehen vollständig im Hintergrunddienst und sind über dessen Befehle und `infvr-ctl` bedienbar. Ansichten dafür gibt es erst in Phase 11, nach der Freigabe (DEV-006): alle Tests gegen simulierte Gegenstellen grün und eine Schleife mit einem echten Pi-Client über den Modell-Endpunkt.
- **Rechnerabhängige Vorgaben nicht raten:** Was vom Zielrechner abhängt (Kernel, Modulparameter, Bildschirme an der GPU), steht als vorläufig gekennzeichnet in Vorlagen und Rezepten und wird vor einem Test mit echter GPU beim Auftraggeber erhoben (DEV-007, `decisions/004-rechnerabhaengige-vorgaben.md`).
- **Prüfen:** `pwsh tools/test-container.ps1` baut die Container-Umgebung Stufe 1 und führt Formatierung, Clippy, Build und alle Tests aus, danach die AK-Abdeckung (`tools/check-ak.ps1`; bewusste Lücken mit Begründung in `tools/ak-luecken.txt`). Einzelbefehle: `pwsh tools/test-container.ps1 cargo test -p infvr-core`. Rust wird nur im Container gebraucht.
- **Desktop-App (.deb, AppImage):** `pwsh tools/package.ps1` baut die Oberfläche, im Container auf Ubuntu-24.04-Basis die Pakete nach `dist/` und prüft die gebaute App Ende zu Ende unter Xvfb (Fenster, Schließen, Zweitstart, Ports, Speicher), danach den Start auf frischem Debian 13 und Ubuntu 24.04. `pwsh tools/leistung-server.ps1 doku` misst danach den Server-Modus daneben und schreibt `docs/leistung.md` (DIST-020/AK3). Die Hülle (`crates/app-tauri`) ist ein dünner Client des Dienstes; ihre Logik ohne Fenster ist in Stufe 1 getestet.
- **Stufe 2 (echtes vLLM ohne GPU):** `pwsh tools/test-vllm.ps1`, gegen die neueste Version `pwsh tools/test-vllm.ps1 latest`, echter Bezug nach der mitgelieferten Vorlage (lädt aus dem Netz) `pwsh tools/test-vllm.ps1 bezug`.
- **Entwicklungsmodus:** `pwsh tools/dev-server.ps1 [-Modelle <ordner>,…]` (Dienst im Container, Port nur auf 127.0.0.1; Modellordner nur lesend unter `/modelle/<name>`, der Hugging-Face-Cache des Rechners ebenso), danach im Ordner `frontend` `npm run dev` und `http://127.0.0.1:5173` öffnen. Die simulierte Engine ist dort unter `/work/target/debug/mock-engine` registrierbar. Der Auftraggeber betreibt das System während der Entwicklung so (Linux, Docker); neue Funktionen zuerst dafür auslegen.
- **Schnittstellentypen:** `frontend/src/lib/generated` entsteht aus den Rust-Typen (ts-rs, `#[derive(ts_rs::TS)] #[ts(export)]`) bei jedem `cargo test`; nie von Hand ändern. Neue Typen der Schnittstelle bekommen diese Ableitung und einen Re-Export in `frontend/src/lib/types.ts`.

## Arbeitsregeln für Claude

- **Keine Git-Worktrees.** Höchstens Feature-Branches.
- **Subagenten nur, wenn sie das Ergebnis verbessern und dabei Tokens sparen.** Das ist eine harte Regel; im Zweifel selbst und nacheinander arbeiten.
- **Wiederkehrende Prüfungen als Skript (empfohlen).** Was sich automatisiert prüfen lässt und häufiger ausgeführt wird, bekommt ein Skript im Projekt, statt es jedes Mal von Hand oder Schritt für Schritt zu prüfen. Das Skript gibt bei Erfolg eine knappe Zusammenfassung aus, bei Fehlern nur das Nötige und endet dann mit einem Exit-Code ungleich 0. Vorhandene Skripte zuerst nutzen (z. B. `req/_tools/build-index.ps1`).
- **Entscheidungen festhalten.** Jede Wahl mit Folgen für Requirements, Specs oder Code bekommt eine Datei in `decisions/` nach der dortigen README; eigene Vorschläge mit Status `vorgeschlagen`. Danach `pwsh decisions/_tools/build-index.ps1` ausführen.
- Projektdokumente und Antworten auf Deutsch.
- Angaben zu vLLM, Radiance, Paiton und anderen Engines nicht aus dem Gedächtnis und nicht ungeprüft aus dem Steering-Brief übernehmen, sondern an Dokumentation oder Installation prüfen und Ungeprüftes kennzeichnen; der Stand steht in `spec/infvr-v1.8-nachsteuerung.md` §6.
