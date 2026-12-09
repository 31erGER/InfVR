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
| `req/19-zielabgleich.md`, `req/00`–`17` | LM-Studio-Referenz und ihre Zuordnung zum Ziel. Nachschlagewerk, kein Auftrag. |
| `REQUEST_TO_SPEC.md` | Ursprünglicher Wunsch: alle Einstellungen sichtbar. |
| `design/` | Oberflächenentwürfe (Aufbau: Reihe D; Stil: Entwurf E1). Vorlage für Aufbau und Gestaltung, nicht maßgeblich. |

Bei Widerspruch gilt `req/18`. Wer dort etwas ändert, führt danach `pwsh req/_tools/build-index.ps1` aus; das Skript prüft IDs, Pflichtfelder und Verweise und erzeugt `req/index.md`.

## Grundsätze

- **Lose Kopplung.** Die App implementiert keine Engine und enthält keinen Engine-Code, damit sie nicht auf jedes Engine-Update gepatcht werden muss. Parameter werden zur Laufzeit aus der installierten Engine ermittelt und nie fest im Programm hinterlegt. Die App sucht selbsttätig nach neuen oder geänderten Parametern und passt sich an Engine-Updates an.
- **Engines austauschbar** hinter einer Adapter-Schnittstelle: vLLM (Python, Kommandozeilen-Flags) und Radiance ab 2.0 (kompiliertes Programm, YAML-Konfigurationsdatei). Radiance soll nativ kompiliert und performant laufen. Unterschiedliche Rechen-Backends (z. B. ROCm, CUDA) werden als getrennte Installationen geführt. Kein Vulkan im MVP.
- **Engines beziehen.** Die App darf Engines zum Download anbieten, ähnlich wie LM Studio seine Backends, und installiert sie auf ausdrückliche Aktion in ein eigenes Verzeichnis. Sie prüft Voraussetzungen wie Python und gibt Installationshinweise, wenn etwas fehlt oder veraltet ist. Sie sucht auf Knopfdruck nach neuen Engine-Versionen, nach einmaliger Zustimmung auch selbsttätig; installiert und aktualisiert wird nur auf ausdrückliche Aktion. Systempakete, Treiber und GPU-Laufzeiten installiert sie nie selbst.
- **Server überlebt die Oberfläche.** Ein Hintergrunddienst besitzt den Engine-Prozess. Das Schließen der Oberfläche wird mit einer Warnung quittiert; der Server darf weiterlaufen, die Oberfläche gibt ihre Ressourcen frei. Beim Wiederöffnen zeigt sie dieselbe Instanz, sodass Oberfläche und Engine-Prozess immer verbunden bleiben. Vorerst höchstens ein Server gleichzeitig.
- **Ein Modell zur Zeit.** Es ist immer höchstens ein Modell geladen. Über einen festen, abschaltbaren Modell-Endpunkt löst eine Anfrage mit einem anderen Modellnamen den Wechsel aus: Die App beendet den laufenden Server und startet das Standard-Preset des angefragten Modells. Die App leitet Anfragen nur unverändert durch und implementiert selbst keine Inferenz.
- **Lokal und privat.** Keine Telemetrie. In der Vorgabe keine selbsttätigen Netzwerkzugriffe und kein offener Netzwerkport in der ausgelieferten App. Verbindungen ins Netz nur für einen vom Benutzer ausgelösten Engine-Bezug und, nach einmaliger Zustimmung, für die Suche nach Engine-Updates. Ports nur an der Loopback-Adresse und nur für den vom Benutzer eingeschalteten Modell-Endpunkt und den Server-Modus des Container-Wegs. Geheimnisse nur im Schlüsselbund des Betriebssystems.
- **Sparsam und reaktionsfähig.** Begrenzter Speicher (Ringspeicher für die Ausgabe), nebenläufige Verarbeitung, die Oberfläche blockiert nie.

## Nicht-Ziele

Kein Chat (Ausnahme: Smoke-Test mit einem einzelnen Prompt), kein RAG, keine Agenten, keine Modellsuche, kein Modell-Download durch die App, keine Cluster.

## Plattform und Technik

- **Linux zuerst** (x86_64), ausgeliefert als `.deb`, AppImage und Container-Image (Server-Modus, Oberfläche im Browser). macOS und Windows sind nachrangig und folgen später für die Open-Source-Gemeinschaft; die Kernlogik bleibt frei von Betriebssystem-Abhängigkeiten.
- **Rust** für die gesamte Anwendungslogik; Tauri v2 mit der Web-Ansicht des Systems als Hülle. Kein Electron, kein gebündelter Browser.
- **Entwicklungsmodus:** Der Dienst läuft als lokaler Server und die Oberfläche in einem beliebigen Browser. Entwicklung und Auslieferung nutzen dieselbe Oberfläche und dieselbe Logik.

## Vorgehen

- **Spec-getrieben:** Gebaut wird, was in `req/18` steht. Fehlt etwas oder passt etwas nicht, zuerst das Requirement ändern, dann den Code.
- **Testgetrieben (TDD):** Erst der fehlschlagende Test, dann die Implementierung. Jeder Test trägt die Kennung seines Akzeptanzkriteriums (`<ID>/AK<n>`).
- **Ohne GPU testbar:** Kernlogik und Adapter laufen gegen eine simulierte Engine. Linux-spezifische Tests und Tests gegen ein echtes vLLM laufen in einem Container; echtes vLLM steht in diesem Projekt nur als Container zur Verfügung.
- **Phasen** gemäß `req/index.md`, Abschnitt „Zielprodukt nach Phase".
- **Prüfen:** `pwsh tools/test-container.ps1` baut die Container-Umgebung Stufe 1 und führt Formatierung, Clippy, Build und alle Tests aus, danach die AK-Abdeckung (`tools/check-ak.ps1`; bewusste Lücken mit Begründung in `tools/ak-luecken.txt`). Einzelbefehle: `pwsh tools/test-container.ps1 cargo test -p infvr-core`. Rust wird nur im Container gebraucht.
- **Desktop-App (.deb, AppImage):** `pwsh tools/package.ps1` baut die Oberfläche, im Container auf Ubuntu-24.04-Basis die Pakete nach `dist/` und prüft die gebaute App Ende zu Ende unter Xvfb (Fenster, Schließen, Zweitstart, Ports, Speicher), danach den Start auf frischem Debian 13 und Ubuntu 24.04. Die Hülle (`crates/app-tauri`) ist ein dünner Client des Dienstes; ihre Logik ohne Fenster ist in Stufe 1 getestet.
- **Stufe 2 (echtes vLLM ohne GPU):** `pwsh tools/test-vllm.ps1`, gegen die neueste Version `pwsh tools/test-vllm.ps1 latest`, echter Bezug nach der mitgelieferten Vorlage (lädt aus dem Netz) `pwsh tools/test-vllm.ps1 bezug`.
- **Entwicklungsmodus:** `pwsh tools/dev-server.ps1 [-Modelle <ordner>,…]` (Dienst im Container, Port nur auf 127.0.0.1; Modellordner nur lesend unter `/modelle/<name>`, der Hugging-Face-Cache des Rechners ebenso), danach im Ordner `frontend` `npm run dev` und `http://127.0.0.1:5173` öffnen. Die simulierte Engine ist dort unter `/work/target/debug/mock-engine` registrierbar. Der Auftraggeber betreibt das System während der Entwicklung so (Linux, Docker); neue Funktionen zuerst dafür auslegen.
- **Schnittstellentypen:** `frontend/src/lib/generated` entsteht aus den Rust-Typen (ts-rs, `#[derive(ts_rs::TS)] #[ts(export)]`) bei jedem `cargo test`; nie von Hand ändern. Neue Typen der Schnittstelle bekommen diese Ableitung und einen Re-Export in `frontend/src/lib/types.ts`.

## Arbeitsregeln für Claude

- **Keine Git-Worktrees.** Höchstens Feature-Branches.
- **Subagenten nur, wenn sie das Ergebnis verbessern und dabei Tokens sparen.** Das ist eine harte Regel; im Zweifel selbst und nacheinander arbeiten.
- **Wiederkehrende Prüfungen als Skript (empfohlen).** Was sich automatisiert prüfen lässt und häufiger ausgeführt wird, bekommt ein Skript im Projekt, statt es jedes Mal von Hand oder Schritt für Schritt zu prüfen. Das Skript gibt bei Erfolg eine knappe Zusammenfassung aus, bei Fehlern nur das Nötige und endet dann mit einem Exit-Code ungleich 0. Vorhandene Skripte zuerst nutzen (z. B. `req/_tools/build-index.ps1`).
- Projektdokumente und Antworten auf Deutsch.
- Angaben zu vLLM und Radiance nicht aus dem Gedächtnis übernehmen, sondern an Dokumentation oder Installation prüfen und Ungeprüftes kennzeichnen.
