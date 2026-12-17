# InfVR

**Eine Adresse für alle lokalen Modelle: Der Modellname in der Anfrage bestimmt, welche Engine mit welchen Einstellungen läuft.**

InfVR startet, überwacht und beendet eine installierte Engine wie [vLLM](https://github.com/vllm-project/vllm) und zeigt ihre Terminalausgabe – ähnlich wie LM Studio für llama.cpp, aber ohne die Engine selbst mitzubringen. Die App liest **alle** Einstellungen zur Laufzeit aus der installierten Engine, gruppiert sie, macht sie durchsuchbar und über Bedienelemente setzbar und speichert sie als Template. Jedes Template ist über einen festen Modell-Endpunkt unter seinem Namen erreichbar; fragt ein Client ein anderes an, wechselt InfVR das Modell. Geladen ist immer höchstens eines.

> **Stand:** in Entwicklung. Die Funktionen sind gegen eine simulierte Engine und gegen ein echtes vLLM im Container getestet, aber **noch nicht auf echter GPU-Hardware abgenommen**. Eine erste Version ist noch nicht veröffentlicht; bis dahin entstehen Pakete und Image [aus dem Quellstand](#aus-dem-quellstand). Linux (x86_64) zuerst; macOS und Windows folgen später.

## Schnellstart

Vier Wege unter Linux (x86_64). Die Engine bringt InfVR nicht mit: Nach dem ersten Start führt ein Assistent von der Engine bis zur ersten Antwort. Jeden Weg Schritt für Schritt mit Optionen, Aktualisieren und Entfernen beschreibt der Abschnitt [Installation](#installation); Variablen, Orte der Daten und Sonderfälle stehen in der [Installationsanleitung](docs/installation.md), Hilfe bei Störungen in der [Fehlersuche](docs/fehlersuche.md). Den ersten Test mit echter GPU (Paiton und Radiance) beschreibt [Erster Test am Linux-Rechner](docs/erster-test-linux.md).

### Eigenständiges Programm

Voraussetzung: Linux (x86_64) mit `curl`; weder Administratorrechte noch Container sind nötig.

```sh
curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/infvr-server-x86_64-linux.tar.gz
tar -xzf infvr-server-x86_64-linux.tar.gz
./infvr-server/infvr-server
```

Danach die angezeigte Adresse (Vorgabe http://127.0.0.1:8787) im Browser öffnen.

### Paket `.deb`

Voraussetzung: Debian 13, Ubuntu 24.04 oder neuer mit Desktop, `curl` und Administratorrechten.

```sh
curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/infvr_amd64.deb
sudo apt install ./infvr_amd64.deb
```

Danach InfVR im Anwendungsmenü öffnen oder `infvr` im Terminal starten.

### AppImage

Voraussetzung: eine Desktop-Installation mit GTK 3 und `curl`; Administratorrechte sind nicht nötig.

```sh
curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/InfVR-x86_64.AppImage
chmod +x InfVR-x86_64.AppImage
./InfVR-x86_64.AppImage
```

Danach führt die Ersteinrichtung im geöffneten Fenster weiter.

### Container

Voraussetzung: Docker mit Compose und `curl`; für die GPU die Container-Unterstützung des Herstellers.

```sh
curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/compose.yaml
docker compose --profile amd up -d     # oder: nvidia, cpu
```

Dann http://127.0.0.1:8787 im Browser öffnen.

## Installation

Diese Anleitung beschreibt jeden Weg vollständig: Voraussetzungen, Laden und Prüfen, Installieren, erster Start, Aktualisieren und Entfernen. Nachschlagewerk für Variablen, Orte der Daten und den Modell-Endpunkt ist die [Installationsanleitung](docs/installation.md), Hilfe bei Störungen die [Fehlersuche](docs/fehlersuche.md).

| Weg | Geeignet für | Oberfläche | Administratorrechte |
|---|---|---|---|
| [Eigenständiges Programm](#installation-als-eigenständiges-programm) | jeder Linux-Rechner, auch ohne Desktop; Engines im Container | im Browser | nein |
| [Paket `.deb`](#installation-als-paket-deb) | Debian 13, Ubuntu 24.04 oder neuer mit Desktop | eigenes Fenster | ja |
| [AppImage](#installation-als-appimage) | andere Distributionen mit Desktop, Rechner ohne Administratorrechte | eigenes Fenster | nein |
| [Container](#installation-im-container) | Rechner ohne Desktop, Server, Betrieb neben anderen Containern | im Browser | für Docker |

Eigenständiges Programm, `.deb` und AppImage verwenden dieselben Verzeichnisse des Benutzers; wer zwischen ihnen wechselt, findet Templates, Katalog, Einstellungen und installierte Engines vor. Der Container hält seine Daten in einem eigenen Volume.

> **Noch keine Veröffentlichung?** Solange unter [Releases](https://github.com/31erGER/InfVR/releases) keine Version steht, führen die Download-Befehle ins Leere. Dann entstehen Pakete und Image aus dem Quellstand, siehe [Aus dem Quellstand](#aus-dem-quellstand); danach geht es bei „Installieren“ des jeweiligen Wegs weiter.

### Vor der Installation

- **Rechner:** Linux auf x86_64. macOS und Windows folgen später.
- **GPU-Treiber:** InfVR installiert nie Treiber, GPU-Laufzeiten oder Systempakete. Für AMD gehört der Treiber `amdgpu` mit ROCm-Unterstützung dazu, für NVIDIA der proprietäre Treiber; welche Versionen eine Engine braucht, nennt die App bei der Installation der Engine. Ohne GPU läuft alles mit einer CPU-Variante der Engine, nur langsam.
- **Engine:** Keiner der Wege bringt eine Engine mit. Sie kommt nach dem ersten Start dazu, siehe [Nach der Installation](#nach-der-installation). Für die Installation von vLLM braucht der Rechner Python 3.11 bis 3.14 mit `venv`, `uv` und `curl`; fehlt etwas, nennt die App den Befehl zum Nachinstallieren. Im Container ist alles dafür enthalten.
- **Modelle:** InfVR lädt nur Modelle seiner Empfehlungsliste, und nur auf Knopfdruck. Sonst verweist es auf Modelle, die schon auf dem Rechner liegen, als Ordner im Format von Hugging Face oder im Hugging-Face-Cache (`~/.cache/huggingface`).
- **Prüfsummen:** Jede Veröffentlichung enthält die Datei `SHA256SUMS`. Nach dem Laden einer Datei im selben Ordner:

  ```sh
  curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/SHA256SUMS
  sha256sum --check --ignore-missing SHA256SUMS
  ```

  Die Ausgabe muss für die geladene Datei `OK` melden.

### Installation als eigenständiges Programm

Der Server-Modus als einzelnes Programm ohne Fenster: Dienst, Modell-Endpunkt und Oberfläche laufen in einem Prozess des Benutzers, bedient wird im Browser. Weder Desktop noch Container noch Administratorrechte sind nötig. Diesen Weg braucht, wer Engines in einem eigenen Container betreiben will, denn InfVR startet sie vom Rechner aus.

**Laden und prüfen**, in einem Ordner nach Wahl, etwa `~/Programme`:

```sh
curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/infvr-server-x86_64-linux.tar.gz
curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

**Installieren.** `tar -xzf infvr-server-x86_64-linux.tar.gz` legt den Ordner `infvr-server` an: das Programm `infvr-server`, das Befehlsprogramm `infvr-ctl` und die Lizenz. Weitere Pakete braucht es nicht; das Programm nutzt nur die Systembibliotheken der Distribution (geprüft auf Debian 13 und Ubuntu 24.04).

**Erster Start.** `./infvr-server/infvr-server` lauscht an `127.0.0.1:8787` und nennt die Adresse; sie im Browser öffnen. Der Modell-Endpunkt lauscht nach dem Einschalten an `127.0.0.1:8788`. Ein zweiter Start mit demselben Datenverzeichnis startet keine zweite Instanz, sondern nennt die Adresse der laufenden. Strg+C beendet das Programm; ein laufender Server der Engine endet mit.

**Mit der Anmeldung starten.**

```sh
./infvr-server/infvr-server dienst einrichten
./infvr-server/infvr-server dienst entfernen
```

`dienst einrichten` legt die Dienstdatei `~/.config/systemd/user/infvr-server.service` an und schaltet sie mit `systemctl --user` ein; der Dienst startet sofort und mit jeder Anmeldung. Schalter hinter dem Befehl, etwa `--listen 127.0.0.1:9000`, übernimmt die Dienstdatei. `dienst entfernen` schaltet ihn aus und löscht die Datei. Beides geschieht nur auf diesen Befehl hin und ohne Administratorrechte. Soll der Dienst auch ohne Anmeldung laufen, muss das System es für den Benutzer erlauben (`loginctl enable-linger`).

**Aktualisieren.** Programm oder Dienst beenden (`systemctl --user stop infvr-server`), das neue Archiv an derselben Stelle entpacken und wieder starten. Templates, Katalog, Einstellungen und installierte Engines liegen in den Ordnern neben dem Programm und bleiben.

**Entfernen.** `./infvr-server/infvr-server dienst entfernen`, dann den Ordner `infvr-server` löschen; damit sind auch Konfiguration, Daten und Protokolle weg ([Orte der Daten](docs/installation.md#orte-der-daten)). Geheimnisse liegen im Schlüsselbund des Betriebssystems.

### Installation als Paket `.deb`

Das Paket nutzt die Web-Ansicht des Systems (WebKitGTK); die Paketverwaltung installiert sie als Abhängigkeit mit. Es enthält die Oberfläche `infvr`, den Hintergrunddienst `infvr-daemon` und einen Eintrag im Anwendungsmenü.

**Voraussetzungen:** Debian 13, Ubuntu 24.04 oder neuer mit grafischer Arbeitsumgebung, `curl`, Administratorrechte (`sudo`).

1. **Laden** – in einem beliebigen Ordner, z. B. `~/Downloads`:

   ```sh
   curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/infvr_amd64.deb
   ```

   Optional die Prüfsumme kontrollieren, siehe [Vor der Installation](#vor-der-installation).

2. **Installieren** – der Pfad mit `./` ist wichtig, sonst sucht `apt` in den Paketquellen:

   ```sh
   sudo apt install ./infvr_amd64.deb
   ```

3. **Starten** – über das Anwendungsmenü („InfVR“) oder im Terminal mit `infvr`. Beim ersten Start legt die App ihre Verzeichnisse an und startet die [Ersteinrichtung](#nach-der-installation).

4. **Prüfen** – ob der Rechner bereit ist, zeigt Einstellungen → Systemprüfung oder im Terminal `infvr check`.

**Aktualisieren:** die neuere Datei laden und genauso mit `sudo apt install ./infvr_amd64.deb` installieren. Templates, Katalog, Einstellungen und installierte Engines bleiben erhalten. Läuft dabei noch ein Dienst der alten Version – etwa weil ein Server weiterläuft –, bietet die neue Oberfläche an, ihn zu ersetzen; ein laufender Server wird nur nach Bestätigung beendet.

**Bestimmte Version:** Jede Veröffentlichung enthält dasselbe Paket zusätzlich mit Versionsnummer im Namen (`infvr_<Version>_amd64.deb`), unter `https://github.com/31erGER/InfVR/releases/download/v<Version>/`.

**Entfernen:**

```sh
sudo apt remove infvr
```

Die Daten des Benutzers bleiben bestehen; ihre Orte nennt die [Installationsanleitung](docs/installation.md#orte-der-daten). Wer sie nicht mehr braucht, löscht diese Ordner von Hand. Über die App installierte Engines liegen dort ebenfalls und verschwinden mit ihnen.

### Installation als AppImage

Eine einzelne Datei, die ohne Installation und ohne Administratorrechte läuft. Sie bringt die Web-Ansicht mit; vom System braucht sie GTK 3 und die Grafiktreiber, also eine Desktop-Installation.

**Voraussetzungen:** grafische Arbeitsumgebung mit GTK 3, `curl`.

1. **Ablageort wählen** – die Datei bleibt dort liegen, z. B. in `~/Programme`:

   ```sh
   mkdir -p ~/Programme && cd ~/Programme
   ```

2. **Laden und ausführbar machen:**

   ```sh
   curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/InfVR-x86_64.AppImage
   chmod +x InfVR-x86_64.AppImage
   ```

3. **Starten:**

   ```sh
   ./InfVR-x86_64.AppImage
   ```

   Meldet sie fehlendes FUSE (häufig auf minimalen Installationen), startet sie mit `./InfVR-x86_64.AppImage --appimage-extract-and-run`.

4. **Im Anwendungsmenü anzeigen** (optional) – Einstellungen → „Im Anwendungsmenü anzeigen“. Ohne diese Wahl schreibt die App nichts außerhalb ihrer eigenen Verzeichnisse. Der Eintrag verweist auf den Ort der Datei; wer sie verschiebt, schaltet die Einstellung einmal aus und wieder ein.

Der Hintergrunddienst soll die Oberfläche überleben, das eingehängte AppImage endet aber mit ihr. Deshalb legt die App das Dienstprogramm beim Start als Kopie je Version unter `~/.local/share/infvr/bin` ab.

**Aktualisieren:** die Datei durch die neuere ersetzen (gleicher Name, gleicher Ort) und starten. Daten bleiben erhalten; für einen noch laufenden Dienst der alten Version gilt dasselbe wie beim `.deb`.

**Entfernen:** gegebenenfalls zuerst den Menüeintrag ausschalten, dann die Datei löschen. Die Daten des Benutzers bleiben bestehen, siehe [Orte der Daten](docs/installation.md#orte-der-daten).

### Installation im Container

Das Image enthält den Dienst im Server-Modus und die Oberfläche, aber keine Engine. Die Oberfläche läuft im Browser. Engines werden wie auf dem Desktop über die Oberfläche installiert und liegen danach im Daten-Volume; sie überstehen so auch den Wechsel auf ein neueres Image.

**Voraussetzungen:**

- Docker Engine mit dem Compose-Plugin (`docker compose version` muss antworten) und `curl`.
- **AMD:** die Gerätedateien `/dev/kfd` und `/dev/dri` auf dem Rechner, also ein geladener Treiber `amdgpu`. Die Gruppen der Gerätedateien übernimmt das Image selbst. Der Docker-Dienst muss dafür direkt auf dem Rechner laufen: Docker Desktop führt Container unter Linux in einer virtuellen Maschine aus, in der diese Gerätedateien fehlen, siehe [Fehlersuche](docs/fehlersuche.md#container).
- **NVIDIA:** zusätzlich das [NVIDIA Container Toolkit](https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/install-guide.html), eingerichtet für Docker.
- **Ohne GPU:** nichts weiter; das Profil `cpu` dient zum Ausprobieren.

1. **Ordner anlegen und die Compose-Datei laden:**

   ```sh
   mkdir -p ~/infvr && cd ~/infvr
   curl -fLO https://github.com/31erGER/InfVR/releases/latest/download/compose.yaml
   ```

2. **Modelle und Optionen einstellen** (optional, aber meist gewünscht) – in einer Datei `.env` neben der Compose-Datei. Ordner des Rechners als absoluten Pfad angeben:

   ```sh
   cat > .env <<'EOF'
   INFVR_MODELLE=/srv/modelle
   INFVR_HF_CACHE=/home/anna/.cache/huggingface
   EOF
   ```

   Der Modellordner erscheint im Container nur lesend unter `/modelle`, der Hugging-Face-Cache unter `/hf`. Ports, Ort der Daten und Image lassen sich ebenso wählen; alle Variablen stehen in der Tabelle [Variablen der Compose-Datei](docs/installation.md#variablen-der-compose-datei). Ein Zugangstoken für Hugging Face kommt als `HF_TOKEN=…` in dieselbe Datei; es wird nur durchgereicht, nie gespeichert.

3. **Starten** – mit dem Profil der GPU:

   ```sh
   docker compose --profile amd up -d       # AMD (ROCm)
   docker compose --profile nvidia up -d    # NVIDIA
   docker compose --profile cpu up -d       # ohne GPU
   ```

4. **Öffnen:** http://127.0.0.1:8787 im Browser. Die Oberfläche ist nur vom eigenen Rechner aus erreichbar, ebenso der Modell-Endpunkt auf Port `8788`.

5. **Prüfen:**

   ```sh
   docker compose ps                              # Zustand, „healthy“ wenn bereit
   docker compose logs -f                         # Ausgabe des Dienstes
   docker compose exec amd infvr-ctl check        # Systemprüfung; amd durch das Profil ersetzen
   ```

   Die Systemprüfung zeigt im Container zusätzlich, ob die GPU-Geräte angekommen und für den Dienst zugänglich sind.

**Modelle in der Oberfläche:** unter „Modelle“ mit **Weiteren Ordner durchsuchen** den Ordner `/modelle` angeben; der Hugging-Face-Cache ist schon eingebaut. Weitere Ordner des Rechners lassen sich über eine Datei `compose.override.yaml` neben der Compose-Datei einhängen, am besten mit `:ro` (nur lesend).

**Geheimnisse:** Im Container gibt es keinen Schlüsselbund. Geheime Werte kommen von außen – als Umgebungsvariable wie `HF_TOKEN` oder als eingehängte Datei unter `/run/secrets/<name>`. In der Oberfläche eingegebene Werte gelten nur bis zum Neustart des Containers; die Oberfläche sagt das bei der Eingabe.

**Von einem anderen Rechner aus bedienen:** In der Vorgabe ist das ausgeschlossen, und das ist Absicht: Wer die Oberfläche erreicht, kann auf dem Rechner Programme starten. Der sichere Weg ist ein SSH-Tunnel vom eigenen Rechner aus; danach öffnet dort http://127.0.0.1:8787 die Oberfläche auf dem Server:

```sh
ssh -N -L 8787:127.0.0.1:8787 -L 8788:127.0.0.1:8788 benutzer@server
```

Wer die Ports stattdessen in einer eigenen Compose-Datei an eine andere Adresse veröffentlicht, muss den Zugangsschlüssel `INFVR_ZUGANG` setzen und die Namen, unter denen die Oberfläche angesprochen wird, in `INFVR_ERLAUBTE_NAMEN` nennen. Ohne Schlüssel warnt der Server beim Start deutlich.

**Aktualisieren:**

```sh
docker compose --profile amd pull && docker compose --profile amd up -d
```

Die Daten liegen im Volume `infvr-daten` (oder im Ordner aus `INFVR_DATEN`) und bleiben erhalten.

**Entfernen:** `docker compose --profile amd down` beendet und entfernt den Container; mit `down -v` werden auch die Volumes mit Templates, Katalog und installierten Engines gelöscht. Eingehängte Ordner des Rechners bleiben in jedem Fall unberührt.

### Aus dem Quellstand

Solange keine Version veröffentlicht ist – oder wer den neuesten Stand ausprobieren will –, baut Pakete und Image selbst. Auf dem Rechner braucht es dafür nur `git` und Docker ab Version 23 (mit BuildKit, der Vorgabe seit dieser Version); übersetzt wird in Containern. Beim ersten Mal dauert das deutlich länger, weil alle Abhängigkeiten geladen und übersetzt werden.

```sh
git clone https://github.com/31erGER/InfVR.git
cd InfVR
```

**Container:** Das Image entsteht mit einem einzigen Befehl; die Compose-Datei aus dem Quellstand startet es dann statt des veröffentlichten:

```sh
docker build -t infvr:lokal -f container/Dockerfile .
INFVR_IMAGE=infvr:lokal docker compose --profile cpu up -d     # oder amd, nvidia
```

Die Variable `INFVR_IMAGE=infvr:lokal` gehört dann auch in die Datei `.env`, damit spätere Aufrufe dasselbe Image nehmen. Weiter wie bei [Installation im Container](#installation-im-container) ab Schritt 4.

**`.deb` und AppImage:** Den Paketbau startet ein Skript, das zugleich die gebaute App prüft; der Befehl steht in der [Installationsanleitung](docs/installation.md#aus-dem-quellstand-bauen). Die fertigen Dateien liegen danach unter `dist/release/` mit denselben Namen wie in einer Veröffentlichung. Installiert wird wie oben, nur mit dem Pfad dorthin, z. B. `sudo apt install ./dist/release/infvr_amd64.deb` oder `./dist/release/InfVR-x86_64.AppImage`.

### Nach der Installation

Beim ersten Start öffnet sich der **Assistent**. Er lässt sich schließen und auf der Startseite oder unter „Engines“ wieder öffnen.

1. **Engine** – er erkennt GPU und Docker und schlägt die passende Engine vor (vLLM, Radiance, Paiton); ein Knopf installiert sie in ein eigenes Verzeichnis oder als Container. Eine schon installierte Engine nimmt er über den Pfad zu ihrem Programm auf, z. B. `~/venvs/vllm/bin/vllm`.
2. **Modell** – ein vorhandenes wählen, einen Ordner angeben oder ein empfohlenes laden. Vorhandene Dateien bleiben, wo sie sind.
3. **Template** – der Vorschlag nennt Einstellungen und Modellnamen für die Anfrage.
4. **Verbinden** – Adresse einschalten, Testanfrage senden, Angaben in den Client übernehmen.

Für jedes weitere Modell denselben Weg noch einmal; danach wechselt der Modellname in der Anfrage das Modell. Einzelheiten zum Endpunkt stehen in der [Installationsanleitung](docs/installation.md#modell-endpunkt).

## Funktionen

- **Alle Parameter der Engine** – zur Laufzeit ermittelt, nie fest einprogrammiert. Nach einem Engine-Update erkennt die App neue, geänderte und entfallene Parameter und zeigt die Unterschiede.
- **Modellkatalog** – ein Modellordner für alle Engines, in dem InfVR sucht und Downloads ablegt, auf Wunsch je Engine ein anderer; weitere Ordner und einzelne Modelle lassen sich hinzufügen, der Hugging-Face-Cache ist eingebaut. Angezeigt wird, was die Dateien hergeben (Format, Größe, Architektur, Kontextlänge, Datentyp, Quantisierung), dazu die Verwendbarkeit je Engine und eine Speicherschätzung. Templates hängen am Katalogeintrag; zieht ein Modell um, genügt es, den Pfad einmal neu zuzuweisen. Der Katalog verweist nur – er kopiert, ändert oder lädt keine Modelldateien.
- **Templates je Modell** mit Prüfung gegen das aktuelle Schema, Befehlsvorschau in Echtzeit und Rückweg vom Befehl – bei Radiance vom Text der Konfigurationsdatei – in die Bedienelemente.
- **Standard-Templates** – zu jedem Modell im Katalog liegt eine Sammlung fertiger Templates bereit, ohne dass etwas anzulegen ist. Sie lassen sich starten und unter ihrem Modellnamen anfragen, aber nicht überschreiben; mit „Speichern unter …“ wird daraus ein eigenes.
- **Server überlebt die Oberfläche** – ein Hintergrunddienst besitzt den Engine-Prozess. Fenster schließen, später wieder öffnen: dieselbe Instanz mit ihrer Ausgabe. Beim Schließen fragt die App nach, ob der Server weiterlaufen soll.
- **Terminal wie im Terminal** – Farben, Fortschrittsbalken, Suche; der Verlauf ist begrenzt, damit lange Sitzungen den Arbeitsspeicher nicht füllen.
- **GPU-Telemetrie** (AMD über sysfs, NVIDIA über `nvidia-smi`) und **Abschätzung des GPU-Speicherbedarfs** vor dem Start: Gewichte, KV-Cache und Grundbedarf, eingeordnet als unkritisch, knapp oder voraussichtlich zu groß.
- **Engines installieren und aktualisieren** nach anpassbaren Rezepten – mit Ausgabe wie im Terminal, abbrechbar; scheitert eine Aktualisierung, bleibt die bisherige Installation nutzbar. Nach Updates sucht die App auf Knopfdruck, selbsttätig nur nach einmaliger Zustimmung; installiert wird nur auf ausdrückliche Aktion. Die vorherige Version bleibt vorgehalten, ein Klick geht zu ihr zurück; wo das Rezept es vorsieht, lässt sich eine bestimmte Version installieren.
- **Systemprüfung** – zeigt in der Oberfläche und als Befehl, ob GPU, Engines, Voraussetzungen, Verzeichnisse, Ports und Schlüsselbund betriebsbereit sind, und nennt bei einem Mangel die Abhilfe.
- **Modell-Endpunkt mit Modellwechsel auf Anfrage** – auf Wunsch eine feste Adresse (`http://127.0.0.1:8788/v1`) für alle Modelle: Fragt ein Client ein anderes Modell an, beendet die App den laufenden Server und startet das angefragte Template. Anfragen und Antworten gehen unverändert durch; es ist immer höchstens ein Modell geladen. In der Vorgabe aus und nur am eigenen Rechner erreichbar.
- **Fester Modellname** – Clients fragen `local-default` an und müssen weder Engine noch Modell kennen; der Name zeigt auf ein Template, das auf der Startseite gewählt wird. Vor jedem Start wartet die App, bis der GPU-Speicher des vorigen Servers frei ist; ein Wächter meldet Anfragen, die ohne Ausgabe hängen.
- **Leitplanken** – auf Wunsch je Template ein Regelsatz, der benannte Felder einer Anfrage begrenzt; jede Wirkung erscheint als Ereignis, in der Oberfläche zusammen mit denen des Wächters als Kachel auf der Startseite. Dort steht auch der Durchsatz in Token je Sekunde, soweit die Engine ihn meldet (vLLM, llama.cpp).
- **Engines im Container** – Engines wie Paiton laufen in einem eigenen Container, gesteuert über das Kommandozeilenprogramm der Container-Laufzeit (Vorgabe `docker`); das Image bleibt über seine Kennung festgehalten, eine Aktualisierung hält das vorige als Vorversion vor.
- **Empfehlungsliste** – eine anpassbare Liste von Modellen und Images mit Begründung und geschätztem Bedarf; unter „Modelle“ → „Marketplace“ wird ein Eintrag nur auf ausdrückliche Aktion geladen, mit Rückfrage, Fortschritt und Abbruch. Aus Vorlagen entsteht danach ein passendes Template.
- **Steuerschnittstelle über HTTP** – Zustand, Umschalten des Ziels, Templates, Empfehlungen, Downloads und Kennzahlen über benannte Adressen am Port des Server-Modus, Ausgabe und Ereignisse als Server-Sent Events; Beschreibung in [`docs/steuerschnittstelle.md`](docs/steuerschnittstelle.md).
- **Smoke-Test** mit einem einzelnen Prompt: Zeit bis zum ersten Token, Zeit je Token, Tokens pro Sekunde.
- **Geheimnisse im Schlüsselbund des Betriebssystems**, nie in Templates oder Exporten; Export als Shell-Skript, systemd-Dienst oder vLLM-Konfigurationsdatei.
- **Lokal und privat** – keine Telemetrie, ohne Zustimmung keine selbsttätigen Netzwerkzugriffe, kein Port, der außerhalb des eigenen Rechners erreichbar ist; in der Vorgabe gar keiner.

Bewusst **nicht** enthalten: Chat, RAG, Agenten, Modellsuche und Modell-Download außer den Einträgen der Empfehlungsliste.

## Unterstützte Engines

| Engine | Stand |
|---|---|
| vLLM (ab 0.34) | unterstützt; Parameter über Introspektion, ersatzweise über `--help` |
| Radiance (ab 2.0) | Adapter mit YAML-Konfigurationsdatei; in Docker (Vorgabe), vorgebaut ohne Docker oder aus dem Quellcode für die GPU-Familie. Geprüft mit 2.7.0 ohne GPU; auf Zielhardware noch nicht abgenommen |
| llama.cpp (`llama-server`) | Adapter mit Ermittlung der Parameter aus der Hilfeausgabe, für GGUF-Modelle; in Docker mit Vulkan (Vorgabe) oder ROCm, oder selbst installiert. Geprüft mit 1.2.0 ohne GPU; auf Zielhardware noch nicht abgenommen |

Unterschiedliche Rechen-Backends (CUDA, ROCm, Vulkan, CPU) werden als getrennte Installationen geführt.

Die Engine kommt auf einem von zwei Wegen dazu:

- **Über die App installieren:** im Assistenten oder unter „Engines“ eine Variante wählen. Die App prüft die Voraussetzungen, zeigt die Schritte, wie sie ausgeführt werden, und installiert in ein eigenes Verzeichnis, das sich später vollständig entfernen lässt. Systempakete und Treiber installiert die App nie. Die Schritte stehen in einem Rezept, das sich in der App anpassen lässt.
- **Selbst installieren** und in der App über den Pfad zum Programm eintragen (z. B. `~/venvs/vllm/bin/vllm`).

## Aufbau

```
Oberfläche (Svelte) – im Fenster der Desktop-App oder im Browser
        │  Desktop: lokaler Unix-Socket, nur für den eigenen Benutzer
        │  Container: HTTP an der Loopback-Adresse des Rechners
Hintergrunddienst (Rust) ── besitzt Engine-Prozess, Pseudo-Terminal, Ausgabepuffer
        │
Adapter je Engine ── Erkennung, Schema-Ermittlung, Befehlsbau
```

## Mitentwickeln

Für den Entwicklungsmodus und die Gesamtprüfung braucht es auf dem Rechner nur Docker; beides startet mit je einem Befehl. Alles Weitere – Aufbau der Quellen, Vorgehen, Paketbau, Veröffentlichung – steht in [docs/entwicklung.md](docs/entwicklung.md).

Das Projekt ist spec-getrieben und testgetrieben: Maßgeblich sind die Requirements in [`req/18-zielprodukt-engine-launcher.md`](req/18-zielprodukt-engine-launcher.md), die Architektur steht in [`spec/`](spec/), die Oberflächenentwürfe in [`design/`](design/). Projektdokumente sind auf Deutsch.

## Lizenz

MIT oder Apache-2.0, nach Wahl (laut `Cargo.toml`).
