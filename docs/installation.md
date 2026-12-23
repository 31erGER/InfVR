# Installation – Nachschlagewerk

Die Installation auf jedem der drei Wege – Paket `.deb`, AppImage und Container – beschreibt die [README](../README.md#installation) Schritt für Schritt, samt Aktualisieren und Entfernen; den kürzesten Weg nennt ihr [Schnellstart](../README.md#schnellstart). Hier stehen die Angaben zum Nachschlagen: Bau aus dem Quellstand, Variablen, Modell-Endpunkt, Orte der Daten und Erscheinungsbild.

## Aus dem Quellstand bauen

Auf dem Rechner braucht es nur `git` und Docker; übersetzt wird in Containern.

```sh
git clone https://github.com/31erGER/InfVR.git
cd InfVR
```

- **Eigenständiges Programm `infvr-server`:** `bash tools/server-archiv.sh bauen` legt das Archiv ohne Versionsnummer als echte Datei `dist/infvr-server-x86_64-linux.tar.gz` an und erzeugt dieselbe Datei zusätzlich mit Versionsnummer `dist/infvr-server-<Version>-x86_64-linux.tar.gz` (beide bytegleich) und zeigt dabei jeden Schritt samt Ausgabe des Baus; daneben erzeugt es die Freigabenotiz `dist/infvr-server-<Version>-x86_64-linux.md` (Versions- und Bau-Metadaten, Änderungen, Größe und Prüfsumme des Archivs; dieselbe Notiz liegt als `RELEASE-<Version>.md` im Archiv). Danach wie in der [README](../README.md#installation-als-eigenständiges-programm) ab „Installieren“, etwa `tar -xzf dist/infvr-server-*-x86_64-linux.tar.gz -C ~/Programme`. Dieser Weg ist nötig, um Engines in einem eigenen Container zu betreiben (Paiton, Radiance oder llama.cpp als Image): Im Container-Weg fehlt InfVR die Container-Laufzeit des Rechners.
- **Container-Image:** `docker build -t infvr:lokal -f container/Dockerfile .` und danach `INFVR_IMAGE=infvr:lokal docker compose --profile cpu up -d` (oder `amd`, `nvidia`).
- **`.deb` und AppImage:** `bash tools/pakete.sh`. Das Skript baut beide Pakete, prüft die gebaute App Ende zu Ende und startet beide Wege auf frischem Debian 13 und Ubuntu 24.04; es braucht dafür nur Docker und dauert entsprechend. Die Dateien liegen danach unter `dist/release/` mit den Namen einer Veröffentlichung (`infvr_amd64.deb`, `InfVR-x86_64.AppImage`, `compose.yaml`, `SHA256SUMS`), die Messwerte in `dist/leistung.txt`.

Was das Skript im Einzelnen tut und wie sich die übrigen Prüfungen starten, steht in [entwicklung.md](entwicklung.md).

## Container

Die Profile `amd` und `nvidia` reichen die Geräte so durch, wie es die Anleitungen von vLLM und Radiance beschreiben; beide sind auf Zielhardware noch nicht abgenommen. Ob die Geräte ankommen, zeigt die Systemprüfung (`docker compose exec <profil> infvr-ctl check`).

### Variablen der Compose-Datei

Gesetzt in der Umgebung oder in einer Datei `.env` neben der Compose-Datei. Ordner des Rechners als absoluten Pfad oder mit `./` beginnend angeben.

| Variable | Vorgabe | Bedeutung |
|---|---|---|
| `INFVR_MODELLE` | Volume `infvr-modelle` | Ordner des Rechners mit Modellen; im Container nur lesend unter `/modelle` |
| `INFVR_HF_CACHE` | Volume `infvr-hf` | Hugging-Face-Cache des Rechners, z. B. `~/.cache/huggingface`; im Container unter `/hf` |
| `INFVR_DATEN` | Volume `infvr-daten` | Ort der Daten (Templates, Katalog, Einstellungen, installierte Engines): Volume oder Ordner des Rechners |
| `INFVR_PORT` | `8787` | Port der Oberfläche auf dem Rechner |
| `INFVR_MODELL_PORT` | `8788` | Port des Modell-Endpunkts auf dem Rechner |
| `INFVR_IMAGE` | `ghcr.io/31erger/infvr:latest` | anderes Image, z. B. eine bestimmte Version |

Außerdem reicht die Compose-Datei `HF_TOKEN` und den Zugangsschlüssel aus der Tabelle der [Variablen der Programme](#variablen-der-programme) an den Container durch, wenn sie gesetzt sind.

## Modell-Endpunkt

Der Modell-Endpunkt ist eine feste Adresse für OpenAI-kompatible Clients, über die jedes Template unter seinem Modellnamen erreichbar ist, auch mehrere je Modell. Er ist in der Vorgabe aus; eingeschaltet wird er im Assistenten oder auf der Startseite.

1. Jedes Template hat einen **Modellnamen in der Anfrage**, den InfVR beim Speichern vorschlägt, und beliebig viele weitere. Er muss eindeutig sein. Die Namen der Engine selbst (bei vLLM `--served-model-name`, bei Radiance die Schlüssel unter `models`, bei llama.cpp `--alias`) gelten zusätzlich und führen zum bevorzugten Template des Modells. Auch die mitgelieferten Standard-Templates sind unter ihrem Modellnamen erreichbar; trägt ein eigenes denselben Namen, geht das eigene vor.
2. Adresse einschalten und in den Client übernehmen, z. B. `http://127.0.0.1:8788/v1`; als Schlüssel genügt ein beliebiger Text. `GET /v1/models` nennt alle erreichbaren Namen.
3. Eine Anfrage mit einem anderen Modellnamen lässt laufende Anfragen innerhalb der Abarbeitungsfrist zu Ende laufen, beendet den Server und startet das angefragte Template; Anfragen warten so lange, höchstens bis zur Ladefrist. Der Client braucht eine Wartezeit, die das Laden des Modells abdeckt.

Der Endpunkt lauscht nur an `127.0.0.1` und leitet Anfragen und Antworten unverändert durch; er speichert keine Inhalte. Anfragen, die eine Webseite im Browser auslöst, weist er ab, solange deren Herkunft nicht unter Einstellungen → „Erlaubte Herkünfte“ steht (z. B. `http://localhost:3000` für eine Chat-Oberfläche im Browser); Programme außerhalb des Browsers brauchen keinen Eintrag. „Modell halten“ sperrt Wechsel. Port, Fristen, Mindesthaltezeit, Leerlaufzeit und das Verhalten während eines Wechsels stehen unter „Einstellungen“. Solange der Endpunkt eingeschaltet ist, bleibt der Hintergrunddienst auch ohne Oberfläche bestehen; in der Desktop-App startet ihn „Mit der Anmeldung starten“ als Benutzerdienst von systemd (`~/.config/systemd/user/infvr-daemon.service`). Im Container läuft der Dienst ohnehin durchgehend, die Compose-Datei veröffentlicht den Port nur am eigenen Rechner (`INFVR_MODELL_PORT`).

## Orte der Daten

Das eigenständige Programm legt alles in Ordnern neben sich ab, wo immer es entpackt wurde: `konfiguration/`, `daten/` (Engines, Modelle), `zwischenspeicher/` und `protokolle/` (DIST-019/AK8). Diese Regel gilt, solange `daten/` neben dem Programm liegt; das Archiv bringt die Ordner mit. `.deb` und AppImage verwenden die Verzeichnisse des Benutzers aus der Tabelle. Das eigenständige Programm sperrt sein Datenverzeichnis mit der Datei `infvr-server.lock`, die auch seine Adresse nennt; ein zweiter Start mit demselben Datenverzeichnis nennt diese Adresse und endet. Keiner der Wege löscht sie beim Aktualisieren oder Entfernen.

Zwei Ordner lassen sich unter **Einstellungen → Ordner** und im Assistenten frei wählen: der Modellordner für alle Engines und der Ordner für Templates. Beim Wechsel des zweiten ziehen vorhandene Templates mit um; Modelle verschiebt InfVR nie.

| Inhalt | Ort | im Container |
|---|---|---|
| Konfiguration: Templates, Engine-Register, Katalog, Einstellungen | `~/.config/infvr` | `/daten/config` |
| Daten: über die App installierte Engines, Rezepte | `~/.local/share/infvr` | `/daten/data` |
| Zwischenspeicher: Parameter-Schemata, Angaben zu Modellen | `~/.cache/infvr` | `/daten/cache` |
| Zustand: Sitzungsprotokolle, Absturzbericht | `~/.local/state/infvr` | `/daten/state` |

Die Orte folgen den Variablen `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME` und `XDG_STATE_HOME`, wenn sie gesetzt sind. Jedes Programm nennt mit `--dirs` die Verzeichnisse, die es tatsächlich verwendet. Geheimnisse liegen nicht in diesen Verzeichnissen, sondern im Schlüsselbund des Betriebssystems.

## Variablen der Programme

Alle Programme (`infvr`, `infvr-daemon`, `infvr-ctl`, `infvr-server`) verwenden dieselben Namen. Ein Schalter geht der Variable vor, die Variable der Vorgabe; jedes Programm nennt mit `--help` seine Schalter samt Variable und mit `--version` seine Version.

| Variable | Schalter | Bedeutung |
|---|---|---|
| `INFVR_CONFIG_DIR` | `--config-dir` | Verzeichnis der Konfiguration |
| `INFVR_DATA_DIR` | `--data-dir` | Verzeichnis der Daten |
| `INFVR_CACHE_DIR` | `--cache-dir` | Verzeichnis des Zwischenspeichers |
| `INFVR_STATE_DIR` | `--state-dir` | Verzeichnis des Zustands |
| `INFVR_RUNTIME_DIR` | `--runtime-dir` | Laufzeitverzeichnis: Socket und Sperre des Dienstes, nur für den Benutzer |
| `INFVR_SECRET_STORE` | `--secret-store` | Ablage geheimer Werte: `keyring` (Vorgabe), `environment` (Container), `memory`, `unavailable` |
| `INFVR_SECRETS_DIR` | – | Ordner eingehängter Geheimnis-Dateien für die Ablage `environment`; Vorgabe `/run/secrets` |
| `INFVR_TELEMETRY` | `--telemetry` | Quelle der GPU-Telemetrie: `system` (Vorgabe), `simulated`, `none` |
| `INFVR_CONTAINER` | – | `1` im Container-Image: Die Systemprüfung betrachtet zusätzlich die durchgereichten GPU-Geräte |
| `INFVR_DAEMON` | – | Dienstprogramm, das `infvr-ctl` bei Bedarf startet; Vorgabe `infvr-daemon` neben dem Programm |
| `INFVR_LISTEN` | `--listen` | Server-Modus: Adresse zum Lauschen; Vorgabe `127.0.0.1:8787` |
| `INFVR_ERLAUBTE_NAMEN` | `--allow-host` | Server-Modus: weitere erlaubte Namen für `Host` und `Origin` (`name:port`, mit Komma getrennt) |
| `INFVR_ZUGANG` | – | Server-Modus: Zugangsschlüssel; ist er gesetzt, verlangt jede Anfrage ihn |
| `INFVR_TERMINAL` | – | Terminal für den Knopf „Installieren“ der Systemprüfung (START-008); wird wie `x-terminal-emulator -e` aufgerufen. Ohne Angabe gilt das erste Terminal aus `terminals.toml` im Suchpfad |
| `INFVR_AUSGABE` | `--ausgabe` | Server-Modus: `1` zeigt die Ausgabe der Engine und der Schritte einer Installation zusätzlich im Terminal (DIST-021/AK7) |
| `INFVR_VEROEFFENTLICHT_AN` | – | Server-Modus im Container: Adresse des Rechners, an die der Port veröffentlicht ist; setzt die Compose-Datei |

## Erscheinungsbild

Das Erscheinungsbild (Einstellungen → Erscheinungsbild) ist hell, dunkel oder „System“. „System“ folgt dem Farbschema, das die Web-Ansicht meldet; in der Desktop-App unter Linux ist das die GTK-Einstellung der Arbeitsumgebung, im Container-Weg die des Browsers. Meldet sie keines, zeigt die Oberfläche das dunkle Schema und sagt das in den Einstellungen. Die Schriften der Oberfläche (Inter, Manrope, JetBrains Mono, SIL Open Font License 1.1) liegen samt Lizenztexten bei; geladen wird nichts aus dem Netz.
