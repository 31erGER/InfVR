# Installation

InfVR gibt es für Linux (x86_64) auf drei Wegen. Der [Schnellstart in der README](../README.md#schnellstart) nennt je Weg die Befehle; hier stehen Optionen, Sonderfälle, Aktualisieren und Entfernen.

| Weg | Geeignet für | Oberfläche |
|---|---|---|
| [Paket `.deb`](#paket-deb) | Debian 13, Ubuntu 24.04 oder neuer mit Desktop | eigenes Fenster |
| [AppImage](#appimage) | andere Distributionen, Rechner ohne Administratorrechte | eigenes Fenster |
| [Container](#container) | Rechner ohne Desktop, Betrieb neben anderen Containern | im Browser |

Auf keinem Weg bringt InfVR eine Engine mit. Nach dem ersten Start führt die Ersteinrichtung durch drei Schritte: Engine registrieren oder beziehen, Modelle aufnehmen, erstes Preset anlegen und starten. Ob der Rechner bereit ist, zeigt die Systemprüfung (Einstellungen → Systemprüfung oder `infvr-ctl check`).

Das Erscheinungsbild (Einstellungen → Erscheinungsbild) ist hell, dunkel oder „System“. „System“ folgt dem Farbschema, das die Web-Ansicht meldet; in der Desktop-App unter Linux ist das die GTK-Einstellung der Arbeitsumgebung, im Container-Weg die des Browsers. Meldet sie keines, zeigt die Oberfläche das dunkle Schema und sagt das in den Einstellungen. Die Schriften der Oberfläche (Inter, Manrope, JetBrains Mono, SIL Open Font License 1.1) liegen samt Lizenztexten bei; geladen wird nichts aus dem Netz.

Alle Dateien einer Veröffentlichung liegen unter `https://github.com/31erGER/InfVR/releases/latest/download/`; die Datei `SHA256SUMS` dort enthält die Prüfsummen. Prüfen nach dem Laden:

```sh
curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

## Paket `.deb`

Das Paket nutzt die Web-Ansicht des Systems (WebKitGTK); die Paketverwaltung installiert die Abhängigkeiten mit. Es enthält die Programme `infvr` (Oberfläche), `infvr-daemon` (Hintergrunddienst) und einen Eintrag im Anwendungsmenü.

- **Aktualisieren:** die neuere Datei laden und wie beim ersten Mal mit `sudo apt install ./infvr_amd64.deb` installieren. Presets, Katalog, Einstellungen und bezogene Engines bleiben erhalten. Läuft dabei noch ein Dienst der alten Version – etwa weil ein Server weiterläuft –, bietet die neue Oberfläche an, ihn zu ersetzen; ein laufender Server wird dabei nur nach Bestätigung beendet.
- **Entfernen:** `sudo apt remove infvr`. Die Daten des Benutzers bleiben bestehen (siehe [Orte der Daten](#orte-der-daten)); wer sie nicht mehr braucht, löscht die dort genannten Ordner von Hand.
- **Bestimmte Version:** Jede Veröffentlichung enthält dasselbe Paket zusätzlich mit Versionsnummer im Namen (`infvr_<Version>_amd64.deb`).

## AppImage

Eine einzelne Datei, die ohne Installation und ohne Administratorrechte läuft. Sie bringt die Web-Ansicht mit; vom System braucht sie GTK 3 und die Grafiktreiber.

- **Ohne FUSE** (z. B. in Containern oder auf minimalen Installationen) startet sie mit `./InfVR-x86_64.AppImage --appimage-extract-and-run`.
- **Anwendungsmenü:** Unter Einstellungen → „Im Anwendungsmenü anzeigen“ trägt sich die Anwendung in das Menü des Benutzers ein und auf Wunsch wieder aus. Ohne diese Wahl schreibt sie nichts außerhalb ihrer eigenen Verzeichnisse. Der Eintrag verweist auf den Ort der Datei; wer sie verschiebt, schaltet die Einstellung einmal aus und wieder ein.
- **Aktualisieren:** die Datei durch die neuere ersetzen. Presets, Katalog, Einstellungen und bezogene Engines bleiben erhalten; für einen noch laufenden Dienst der alten Version gilt dasselbe wie beim `.deb`.
- **Entfernen:** die Datei löschen, vorher gegebenenfalls den Menüeintrag ausschalten. Die Daten des Benutzers bleiben bestehen.

## Container

Das Image enthält den Dienst im Server-Modus und die Oberfläche, aber keine Engine. Engines werden wie auf dem Desktop über die Oberfläche bezogen und liegen danach im Daten-Volume; sie überstehen damit auch den Wechsel auf ein neueres Image. Die Compose-Datei startet ohne Änderung:

```sh
docker compose --profile amd up -d      # AMD (ROCm)
docker compose --profile nvidia up -d   # NVIDIA, braucht das NVIDIA Container Toolkit
docker compose --profile cpu up -d      # ohne GPU, zum Ausprobieren
```

Danach ist die Oberfläche unter `http://127.0.0.1:8787` erreichbar – nur vom eigenen Rechner aus. Der Port des Modell-Endpunkts (`8788`) ist ebenfalls nur am eigenen Rechner veröffentlicht.

- **GPU:** Die Profile `amd` und `nvidia` reichen die Geräte so durch, wie es die Anleitungen von vLLM und Radiance beschreiben. Die Gruppen der Gerätedateien übernimmt der Startschritt des Image selbst; Gruppennummern müssen nicht ermittelt werden. Ob die Geräte ankommen, zeigt die Systemprüfung. Beide Profile sind auf Zielhardware noch nicht abgenommen.
- **Modelle:** Der Ordner aus `INFVR_MODELLE` erscheint im Container nur lesend unter `/modelle`, der Hugging-Face-Cache aus `INFVR_HF_CACHE` unter `/hf`. In der Oberfläche unter „Modelle“ den Ordner `/modelle` als Quelle hinterlegen. Weitere Ordner lassen sich über eine Datei `compose.override.yaml` neben der Compose-Datei einhängen.
- **Geheimnisse:** Im Container gibt es keinen Schlüsselbund. Geheime Werte kommen von außen – als Umgebungsvariable (z. B. `HF_TOKEN`) oder als eingehängte Datei unter `/run/secrets/<name>` – und werden nie gespeichert. In der Oberfläche eingegebene Werte gelten nur bis zum Neustart des Containers; die Oberfläche sagt das bei der Eingabe.
- **Aktualisieren:** `docker compose --profile <profil> pull` und danach wieder `up -d`. Die Daten liegen im Volume und bleiben erhalten.
- **Entfernen:** `docker compose --profile <profil> down`; mit `-v` werden auch die Volumes mit den Daten gelöscht.
- **Zugriff von anderen Rechnern** ist in der Vorgabe ausgeschlossen. Wer die Ports in einer eigenen Compose-Datei an eine andere Adresse veröffentlicht, muss `INFVR_ZUGANG` setzen und die Namen, unter denen die Oberfläche angesprochen wird, in `INFVR_ERLAUBTE_NAMEN` nennen; ohne Zugangsschlüssel verweigert der Server den Start. Wer die Oberfläche erreicht, kann auf dem Rechner Programme starten.

### Variablen der Compose-Datei

Gesetzt in der Umgebung oder in einer Datei `.env` neben der Compose-Datei. Ordner des Rechners als absoluten Pfad oder mit `./` beginnend angeben.

| Variable | Vorgabe | Bedeutung |
|---|---|---|
| `INFVR_MODELLE` | Volume `infvr-modelle` | Ordner des Rechners mit Modellen; im Container nur lesend unter `/modelle` |
| `INFVR_HF_CACHE` | Volume `infvr-hf` | Hugging-Face-Cache des Rechners, z. B. `~/.cache/huggingface`; im Container unter `/hf` |
| `INFVR_DATEN` | Volume `infvr-daten` | Ort der Daten (Presets, Katalog, Einstellungen, bezogene Engines): Volume oder Ordner des Rechners |
| `INFVR_PORT` | `8787` | Port der Oberfläche auf dem Rechner |
| `INFVR_MODELL_PORT` | `8788` | Port des Modell-Endpunkts auf dem Rechner |
| `INFVR_IMAGE` | `ghcr.io/31erger/infvr:latest` | anderes Image, z. B. eine bestimmte Version |

Außerdem reicht die Compose-Datei `HF_TOKEN` und den Zugangsschlüssel aus der Tabelle der [Variablen der Programme](#variablen-der-programme) an den Container durch, wenn sie gesetzt sind.

## Modell-Endpunkt

Der Modell-Endpunkt ist eine feste Adresse für OpenAI-kompatible Clients, über die jedes Modell mit einem Standard-Preset erreichbar ist. Er ist in der Vorgabe aus und wird auf dem Dashboard eingeschaltet.

1. Im Parameter-Editor je Modell ein Preset als **Standard-Preset dieses Modells** markieren. Seine Modellnamen am Endpunkt sind die der Engine (bei vLLM `--served-model-name`, ohne Angabe die Modellangabe; bei Radiance die Schlüssel unter `models`) und die eingetragenen **Aliase**.
2. Auf dem Dashboard „Modell-Endpunkt“ einschalten und die Adresse in den Client übernehmen, z. B. `http://127.0.0.1:8788/v1`. `GET /v1/models` nennt alle erreichbaren Namen.
3. Eine Anfrage mit einem anderen Modellnamen lässt laufende Anfragen innerhalb der Abarbeitungsfrist zu Ende laufen, beendet den Server und startet das Standard-Preset des angefragten Modells; Anfragen warten so lange, höchstens bis zur Ladefrist.

Der Endpunkt lauscht nur an `127.0.0.1` und leitet Anfragen und Antworten unverändert durch; er speichert keine Inhalte. „Modell halten“ sperrt Wechsel. Port, Fristen, Mindesthaltezeit, Leerlaufzeit und das Verhalten während eines Wechsels stehen unter „Einstellungen“. Solange der Endpunkt eingeschaltet ist, bleibt der Hintergrunddienst auch ohne Oberfläche bestehen; in der Desktop-App startet ihn „Mit der Anmeldung starten“ als Benutzerdienst von systemd (`~/.config/systemd/user/infvr-daemon.service`). Im Container läuft der Dienst ohnehin durchgehend, die Compose-Datei veröffentlicht den Port nur am eigenen Rechner (`INFVR_MODELL_PORT`).

## Orte der Daten

`.deb` und AppImage verwenden dieselben Verzeichnisse des Benutzers; wer den Weg wechselt, findet seine Daten vor. Keiner der Wege löscht sie beim Aktualisieren oder Entfernen.

| Inhalt | Ort | im Container |
|---|---|---|
| Konfiguration: Presets, Engine-Register, Katalog, Einstellungen | `~/.config/infvr` | `/daten/config` |
| Daten: über die App bezogene Engines, Rezepte | `~/.local/share/infvr` | `/daten/data` |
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
| `INFVR_VEROEFFENTLICHT_AN` | – | Server-Modus im Container: Adresse des Rechners, an die der Port veröffentlicht ist; setzt die Compose-Datei |
