# Entwicklung

Für alles hier braucht es auf dem Rechner nur **Docker** (mit Compose). Rust, Node und PowerShell laufen in Containern; die Skripte starten sich dafür selbst in einem kleinen Werkzeug-Container. Unter Windows kommen Docker Desktop und PowerShell 7 dazu, die Aufrufe stehen in der [Tabelle der Skripte](#skripte).

## Entwicklungsmodus

```sh
tools/dev.sh
```

Der Befehl startet den Dienst als lokalen Server und die Oberfläche mit Neuladen bei Änderungen, beide in Containern, und nennt die Adresse der Oberfläche (`http://127.0.0.1:5173`). Der erste Start baut die Programme und dauert einige Minuten. Strg+C beendet beides.

| Aufruf | Wirkung |
|---|---|
| `tools/dev.sh --modelle <ordner>` | Modellordner nur lesend unter `/modelle/<name>` einhängen (mehrfach möglich); in der Oberfläche unter „Modelle“ als Quelle hinterlegen |
| `tools/dev.sh --hf-cache <ordner>` | Hugging-Face-Cache nur lesend einhängen; ohne Angabe `~/.cache/huggingface`, falls vorhanden |
| `tools/dev.sh --hintergrund` | nach dem Start zurückkehren, statt der Ausgabe zu folgen |
| `tools/dev.sh stop` | Dienst und Oberfläche beenden |
| `tools/dev.sh --port <n> --dienst-port <n> --modell-port <n>` | andere Ports auf dem Rechner (Vorgaben 5173, 8787, 8788) |

- Alle Ports sind nur an `127.0.0.1` veröffentlicht; der Modell-Endpunkt lauscht erst, wenn er eingeschaltet ist.
- Die simulierte Engine ist im Entwicklungsmodus unter `/work/target/debug/mock-engine` registrierbar; die GPU-Telemetrie ist simuliert, geheime Werte liegen nur im Speicher.
- Presets, Register und Katalog liegen im Volume `infvr-devdata` und überdauern Neustarts. Zurücksetzen: `docker volume rm infvr-devdata`.
- Nach Änderungen am Rust-Code den Entwicklungsmodus neu starten; Änderungen an der Oberfläche erscheinen sofort.
- Entwicklung und Auslieferung nutzen dieselbe Oberfläche und dieselbe Logik; nur der Transport unterscheidet sich (HTTP statt Unix-Socket).

## Gesamtprüfung

```sh
tools/test.sh
```

Der Befehl führt nacheinander aus und endet beim ersten Fehler mit einem Exit-Code ungleich 0:

1. **Stufe 1** (`tools/ci.sh` im Container): Formatierung, Clippy, Build, alle Tests des Arbeitsbereichs, erzeugte Schnittstellentypen; danach „Dienst zuerst“ (`tools/check-freigabe.sh`): seit Beginn der Phase 9 unter `frontend/src` nur erzeugte Typen geändert, die Hülle unverändert.
2. **Oberfläche:** feste Farbwerte außerhalb der Farbdefinition (`tools/check-farben.sh`), Typprüfung, Tests, Bau und Prüfung der gebauten Oberfläche auf Abrufe aus dem Netz samt Lizenztexten der Schriften (`tools/check-netz.sh`).
3. **Dokumentation** (`tools/doku.sh`): Form des Schnellstarts, Variablentabellen gegen Programm und Compose-Datei, Verweise.
4. **Entwicklungsmodus** (`tools/dev.sh pruefen`): startet ihn mit eigenen Ports und Daten.
5. **Container-Image** (`tools/image.sh`): Bau, Inhalt, Start ohne Netz und GPU, Compose-Profile.
6. **Eigenständiges Programm** (`tools/server-archiv.sh`): Archiv des Server-Modus bauen, auf frischem Debian 13 und Ubuntu 24.04 den Schnellstart der README ausführen, zweiten Start und Benutzerdienst prüfen.
7. **Pakete** (`tools/pakete.sh`): Leistungsziele, `.deb` und AppImage, Ende-zu-Ende-Prüfung der gebauten App, Dateien der Veröffentlichung, beide Wege auf frischem Debian 13 und Ubuntu 24.04 mit den Befehlen der README.
8. **Schnellstart Container** (`tools/schnellstart.sh container`): die Befehle der README gegen das gebaute Image.
9. **AK-Abdeckung** (`tools/check-ak.sh`): Jedes Akzeptanzkriterium der umgesetzten Phasen hat einen Test oder steht begründet in `tools/ak-luecken.txt`.

Der erste Lauf lädt Basis-Images und baut alles; er dauert entsprechend lange. Spätere Läufe nutzen die Volumes `infvr-target`, `infvr-target-pkg`, `infvr-cargo` und `infvr-node-modules`.

| Aufruf | Wirkung |
|---|---|
| `tools/test.sh kurz` | nur Stufe 1, Oberfläche, Dokumentation und AK-Abdeckung – für zwischendurch |
| `tools/test.sh cargo test -p infvr-core` | einzelner Befehl in der Umgebung Stufe 1 |
| `tools/test.sh shell` | Shell in der Umgebung Stufe 1 |

## Skripte

Die Logik steht nur in den Shell-Skripten. Die PowerShell-Dateien sind dünne Aufrufer, die dasselbe Skript über `tools/werkzeug.ps1` im Werkzeug-Container starten.

| Linux | Windows | Zweck |
|---|---|---|
| `tools/dev.sh` | `pwsh tools/dev.ps1 [-Modelle <ordner>,…]` | Entwicklungsmodus |
| `tools/test.sh` | `pwsh tools/test-container.ps1` | Gesamtprüfung, einzelne Befehle in Stufe 1 |
| `tools/test-vllm.sh [latest \| bezug]` | `pwsh tools/test-vllm.ps1 [latest \| bezug]` | Stufe 2: Tests gegen ein echtes vLLM ohne GPU; `latest` gegen die neueste Version, `bezug` bezieht vLLM nach der mitgelieferten Vorlage (lädt aus dem Netz) |
| `tools/test-radiance.sh [<Version> \| bezug]` | `pwsh tools/test-radiance.ps1 [<Version> \| bezug]` | Adapter gegen ein echtes Radiance ohne GPU (Inhalt des veröffentlichten Image, Standard 2.7.0); `bezug` bezieht Radiance nach der mitgelieferten Vorlage (lädt aus dem Netz) |
| `tools/pakete.sh` | `pwsh tools/package.ps1` | `.deb` und AppImage bauen und prüfen, Ergebnis in `dist/` |
| `tools/image.sh` | `pwsh tools/werkzeug.ps1 image.sh` | Container-Image `infvr:test` bauen und prüfen |
| `tools/server-archiv.sh [bauen]` | `pwsh tools/werkzeug.ps1 server-archiv.sh [bauen]` | Archiv des Server-Modus nach `dist/` bauen und auf frischen Distributionen prüfen; `bauen`: nur bauen |
| `tools/pi-schleife.sh [neu]` | `pwsh tools/werkzeug.ps1 pi-schleife.sh [neu]` | Pi-Schleife (DEV-006/AK4, Bedingung für Phase 11): ein echter Pi-Client über den Modell-Endpunkt und den festen Modellnamen gegen die simulierte Engine. Installiert Pi beim ersten Lauf mit npm (lädt aus dem Netz) in das Volume `infvr-pi`; `neu` installiert neu, die Version wählt `PI_VERSION` (Vorgabe die zuletzt bestandene, 1.10.0) |
| `tools/check-freigabe.sh` | `pwsh tools/werkzeug.ps1 check-freigabe.sh` | Dienst zuerst: Änderungen unter `frontend/src` und an der Hülle seit `tools/freigabe-basis.txt` |
| `tools/check-ak.sh <Phase>` | `pwsh tools/check-ak.ps1 -Phase <Phase>` | AK-Abdeckung |
| `tools/doku.sh` | `pwsh tools/werkzeug.ps1 doku.sh` | Dokumentation prüfen |
| `tools/leistung.sh` | `pwsh tools/leistung.ps1` | Leistungsziele messen |
| `tools/bildschirmfotos.sh [--bisherig] [--nur-belege]` | `pwsh tools/bildschirmfotos.ps1 [--bisherig] [--nur-belege]` | Bildschirmfotos jeder Ansicht und der Dialoge in beiden Farbschemata und drei Breiten nach `dist/bildschirmfotos`, aufgenommen in WebKitGTK; misst Überstand am Rand, Farbschema der Web-Ansicht, Schriften und Kosten der Unschärfe (`bericht.txt`). `--bisherig`: die bisherige Oberfläche statt der neuen (UI-011). `--nur-belege`: nur die Messungen |
| `tools/check-farben.sh` | `pwsh tools/werkzeug.ps1 check-farben.sh` | feste Farbwerte in der Oberfläche finden |
| `tools/icon.sh` | `pwsh tools/werkzeug.ps1 icon.sh` | Symbole der Anwendung (Desktop-Pakete, Favicon, Marke der Oberfläche) aus dem Bild in `icon/` erzeugen |
| `tools/check-netz.sh [<Ordner>]` | `pwsh tools/werkzeug.ps1 check-netz.sh` | gebaute Oberfläche (`frontend/dist`) auf Abrufe aus dem Netz und Lizenztexte der Schriften prüfen |
| `tools/release.sh <Versionsmarke>` | `pwsh tools/werkzeug.ps1 release.sh <Versionsmarke>` | Veröffentlichung im Trockenlauf |
| `tools/req-index.sh` | `pwsh req/_tools/build-index.ps1` | Requirements prüfen, `req/index.md` erzeugen |

Hinweise zur Umgebung:

- Die Container für Build und Tests arbeiten als Benutzer mit der Nummer 1000 und schreiben in den Quellbaum (erzeugte Typen, `dist/`). Gehören die Quellen einem anderen Benutzer, braucht dieser Benutzer dort Schreibrechte.
- Die Skripte verwenden den Docker-Dienst des Rechners über dessen Socket. Sie starten Geschwister-Container, keine Container in Containern.
- Echtes vLLM steht in diesem Projekt nur als Container zur Verfügung (Stufe 2); die Tests der Stufe 1 laufen gegen die simulierte Engine und brauchen weder GPU noch Python.

## Aufbau der Quellen

| Ort | Inhalt |
|---|---|
| `crates/core` | reine Kernlogik ohne Betriebssystem-Abhängigkeit: Schema, Presets, Befehlsbau, Zustandsmaschine, VRAM-Schätzung, Rezepte, Systemprüfung |
| `crates/adapters` | Engine-Adapter, Prozesse im Pseudo-Terminal, Ablagen, Telemetrie |
| `crates/daemon` | Hintergrunddienst (`infvr-daemon`), Befehlswerkzeug (`infvr-ctl`) und gemeinsame Anwendungslogik |
| `crates/dev-server` | dieselbe Logik über HTTP: Entwicklungsmodus (`infvr-dev`) und Server-Modus des Container-Wegs (`infvr-server`) |
| `crates/app-tauri` | Desktop-Hülle (`infvr`): dünner Client des Dienstes |
| `crates/mock-engine` | simulierte Engine für Tests ohne GPU |
| `frontend` | Oberfläche (Svelte 5, TypeScript) |
| `container` | Container-Image des Produkts, Umgebungen für Prüfung und Paketbau, Compose-Datei des Entwicklungsmodus |
| `compose.yaml` | Compose-Datei des Container-Wegs, Teil jeder Veröffentlichung |
| `req`, `spec`, `design` | Requirements, Architektur, Oberflächenentwürfe |

## Vorgehen

- **Spec-getrieben:** Gebaut wird, was in [`req/18-zielprodukt-engine-launcher.md`](../req/18-zielprodukt-engine-launcher.md) steht. Fehlt etwas oder passt etwas nicht, zuerst das Requirement ändern, dann den Code. Nach einer Änderung dort `tools/req-index.sh` ausführen; das Skript prüft IDs, Pflichtfelder und Verweise und erzeugt [`req/index.md`](../req/index.md).
- **Testgetrieben:** erst der fehlschlagende Test, dann die Implementierung. Jeder Test trägt die Kennung seines Akzeptanzkriteriums (z. B. `PROC-013/AK2`). Was sich nur auf Zielhardware nachweisen lässt, steht mit Begründung in `tools/ak-luecken.txt`.
- **Lose Kopplung:** Die App enthält kein Wissen über eine Engine. Adressen, Paketnamen, Befehle und Parameternamen gehören in Rezepte, Overlay oder Adapter.
- **Schnittstellentypen:** `frontend/src/lib/generated` entsteht bei jedem Testlauf aus den Rust-Typen und wird nie von Hand geändert. Neue Typen der Schnittstelle bekommen die Ableitung `ts_rs::TS` mit `#[ts(export)]` und einen Re-Export in `frontend/src/lib/types.ts`.
- **Wiederkehrende Prüfungen** bekommen ein Skript in `tools/`: knappe Zusammenfassung bei Erfolg, bei Fehlern nur das Nötige und ein Exit-Code ungleich 0.

## Veröffentlichung

Eine Veröffentlichung enthält `infvr_amd64.deb`, `InfVR-x86_64.AppImage`, `compose.yaml` und `SHA256SUMS`, dieselben Pakete mit Versionsnummer im Namen sowie das Image `ghcr.io/31erger/infvr` mit der Versionsnummer und `latest`. Die Version steht in `Cargo.toml` (`[workspace.package]`) und gleichlautend in `crates/app-tauri/tauri.conf.json`.

```sh
tools/release.sh v0.1.0
```

Das ist der **Trockenlauf**: Er bricht ab, wenn die Versionsmarke nicht zur Version des Quellstands passt, führt die Gesamtprüfung aus, legt die Dateien unter ihren Namen nach `dist/release`, benennt das Image und prüft Namen und Prüfsummen. Er lädt nichts hoch.

Veröffentlicht wird ausschließlich vom Ablauf `.github/workflows/release.yml`, sobald eine Versionsmarke `v<Version>` in das Repository gelangt. Er führt zuerst denselben Trockenlauf aus und lädt nur nach dessen Erfolg das Image und die Dateien hoch. Reihenfolge für eine Version:

1. Version in `Cargo.toml` und `crates/app-tauri/tauri.conf.json` anheben, Änderung nach `main` bringen.
2. Trockenlauf lokal ausführen.
3. Versionsmarke setzen und pushen.

Einmalig einzurichten auf GitHub: Actions für das Repository erlauben, dem Ablauf Schreibrechte auf Inhalte und Pakete geben und das veröffentlichte Image auf „öffentlich“ stellen, damit die Compose-Datei es ohne Anmeldung laden kann. Die Adressen der Form `…/releases/latest/download/<Name>` aus der README führen danach immer zur neuesten Veröffentlichung.
