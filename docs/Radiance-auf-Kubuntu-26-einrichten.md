# Radiance auf Kubuntu 26 einrichten – R9700, Qwen, pi.dev und Paperclip

Dec 16, 2026 · @Julian

## Kurzfassung

Am Ende läuft Radiance 2.9 als Docker-Container unter systemd auf Port 8000. Es stellt immer eines der beiden Qwen-Modelle über eine OpenAI-kompatible API bereit, und pi, Paperclip und die Research-Agents sprechen nur mit diesem einen Endpunkt.

*Diagram: Alle Agenten sprechen mit einem Radiance-Endpunkt (Architektur · 3 Clients, 1 Endpunkt, 2 Modelle)*

Radiance hält immer nur ein Modell im VRAM. Die N-Gramm-Tabelle von Qwen4 liegt im Host-RAM, und nur die Research-Agents sprechen zusätzlich mit SearXNG.

- **Kein ROCm auf dem Host.** Das Radiance-Image bringt den ROCm-Userspace mit. Der Host braucht nur den amdgpu-Kerneltreiber, Docker sowie die Gruppen `render` und `video` ([Radiance README](https://codeberg.org/StillDeadcode/radiance), [Level1Techs-Guide](https://forum.level1techs.com/t/ultimate-2x-r9700-guide-for-qwen-3-8-27b-mxfp4-200t-s-c-1-500t-s-at-c-8/257789)).
- **Modelle im .rad-Format.** Radiance lädt eigene `.rad`-Container. GGUF-Dateien musst du erst mit `rad-convert` umpacken, deshalb nutzt diese Anleitung die fertigen Container von StillDeadcode.
- **Eine Karte, ein Modell gleichzeitig.** Radiance belegt beim Start fast den ganzen VRAM ([Erfahrungsbericht R9700](https://akougkas.io/journal/2026/serving-qwen4-35b-a3b-on-a-radeon-ai-pro-r9700/)). Ein Skript wechselt zwischen den Modellen.
- **Die 64 GB RAM werden gebraucht.** Qwen4-35B-A3B hält seine 19,07 GiB große N-Gramm-Tabelle im Host-RAM statt im VRAM.
- **Radiance entwickelt sich schnell.** Version 1.0.0 erschien im Oktober 2026, 2.9.0 am 10.12.2026. Prüfe Flags vor dem Start mit `--help` im Image.

| Rolle | Modell | Datei | Größe auf Platte | VRAM | Kontext |
| --- | --- | --- | --- | --- | --- |
| Standard: Paperclip-Agenten, Research, schnelle Coding-Schleifen | Qwen4-35B-A3B (MoE, 3B aktiv) | `qwen4-35b-a3b-iq4r-v4-df2.rad` aus [StillDeadcode/qwen4-35b-a3b-iqr-v4](https://huggingface.co/StillDeadcode/qwen4-35b-a3b-iqr-v4) | 40,52 GiB | ca. 21,5 GiB | 262.144 |
| Schwere Coding-Aufgaben, Reviews, Architektur | Qwen3.8-27B (dicht) | `qwen3.8-27b-iq5r-v4.rad` aus [StillDeadcode/qwen3.8-27b-iqr-v4](https://huggingface.co/StillDeadcode/qwen3.8-27b-iqr-v4) | 5,43 bit pro Gewicht | passt laut Modellkarte mit langem Kontext auf 32 GB | 200.000 |

Die Rollenverteilung stützt ein Praxistest: Qwen4 löste eine Agenten-Bugfix-Aufgabe in 49 Minuten mit 29 von 30 Punkten, Qwen3.8-27B brauchte 75 Minuten für 30 von 30 ([Quelle](https://akougkas.io/journal/2026/serving-qwen4-35b-a3b-on-a-radeon-ai-pro-r9700/)).

**Reihenfolge:** BIOS → Systemupdate → GPU-Prüfung → Docker → Radiance-Image → Modelle → Dienst und Umschalter → pi → Paperclip → Research-Agents → Benchmark.

## Schritt 1: BIOS und Systembasis

Ziel dieses Schritts: Die Karte ist mit voller BAR-Größe eingebunden, das System ist aktuell, und die Grundwerkzeuge sind installiert.

**1.1 BIOS-Einstellungen setzen** (Namen variieren je nach Mainboard-Hersteller)

| Einstellung | Wert | Warum |
| --- | --- | --- |
| Above 4G Decoding | Enabled | Voraussetzung für Resizable BAR |
| Resizable BAR (Re-Size BAR Support) | Enabled | Radiance empfiehlt beides für volle Leistung ([README](https://codeberg.org/StillDeadcode/radiance)). Ohne ReBAR kostet es laut Messung 0,4 bis 1,8 % Decode-Leistung ([Quelle](https://akougkas.io/journal/2026/serving-qwen4-35b-a3b-on-a-radeon-ai-pro-r9700/)). |
| CSM (Compatibility Support Module) | Disabled | ReBAR funktioniert nur im reinen UEFI-Modus |
| Memory-Profil | EXPO I (DDR5-6000) | Volle RAM-Bandbreite für die N-Gramm-Tabelle von Qwen4, die im Host-RAM liegt |

**1.2 System aktualisieren**

```bash
sudo apt update && sudo apt full-upgrade -y
```

- `apt update` lädt die Paketlisten neu.
- `full-upgrade` aktualisiert alles und darf Pakete ersetzen, wenn Abhängigkeiten das verlangen. Das zieht auch neue `linux-firmware`-Dateien für RDNA4 nach.
- `-y` beantwortet Rückfragen automatisch mit Ja.

```bash
sudo reboot
```

**1.3 Kernel prüfen**

```bash
uname -r
```

Erwartet: `7.0.0-48-generic` oder neuer. Ubuntu 26.04 läuft mit Kernel 7.0, und ROCm unterstützt dort den eingebauten amdgpu-Treiber ohne Zusatzmodul ([ROCm-Kompatibilitätsmatrix](https://rocm.docs.amd.com/en/docs-7.14.1/compatibility/compatibility-matrix.html)). Die amdgpu-Leistungsregression aus Kernel 7.0.0-28 ist seit 7.0.0-29 behoben ([Ubuntu Discourse](https://discourse.ubuntu.com/t/amdgpu-performance-regression-in-kernel-7-0-0-28-28/85237)), dein Kernel ist also nicht betroffen.

**1.4 Grundwerkzeuge installieren**

```bash
sudo apt install -y curl git jq htop nvtop pciutils pipx ca-certificates
```

- `nvtop` zeigt Auslastung, VRAM und Temperatur auch für AMD-Karten.
- `pciutils` liefert `lspci` für den BAR-Check.
- `pipx` installiert Python-Kommandozeilenwerkzeuge (hier später die Hugging-Face-CLI) isoliert, ohne das System-Python zu verändern.

```bash
pipx ensurepath
```

`ensurepath` trägt `~/.local/bin` in deinen `PATH` ein. Danach ein neues Terminal öffnen.

**1.5 Speicherplatz prüfen**

```bash
df -h /opt
```

Plane mindestens 100 GB frei auf einer NVMe ein: 40,5 GiB für Qwen4, rund 20 GB für Qwen3.8-27B, dazu das Image und Puffer für eine zweite Quantisierung.

## Schritt 2: GPU-Treiber prüfen und Docker installieren

Ziel dieses Schritts: Der eingebaute amdgpu-Treiber steuert die R9700 (gfx1201), dein Benutzer darf auf `/dev/kfd` und `/dev/dri` zugreifen, und Docker läuft. ROCm installierst du auf dem Host nicht, weil es im Radiance-Image steckt.

**2.1 Treiber prüfen**

```bash
lspci -nnk | grep -iA3 -E 'vga|display'
```

- `-nn` zeigt Hersteller- und Geräte-IDs, `-k` den geladenen Kerneltreiber.
- `grep -iA3 -E` sucht ohne Groß-/Kleinschreibung (`-i`) nach VGA- oder Display-Geräten und zeigt drei Folgezeilen (`-A3`).

Erwartet: eine Zeile mit der Radeon AI PRO R9700 und `Kernel driver in use: amdgpu`.

```bash
ls -l /dev/kfd /dev/dri/
```

`/dev/kfd` ist die Compute-Schnittstelle von ROCm. Fehlt sie, ist amdgpu nicht geladen, und kein späterer Schritt funktioniert ([Level1Techs-Guide](https://forum.level1techs.com/t/ultimate-2x-r9700-guide-for-qwen-3-8-27b-mxfp4-200t-s-c-1-500t-s-at-c-8/257789)).

**2.2 Resizable BAR prüfen**

```bash
sudo lspci -vvv | grep -iA3 'resizable bar'
```

`-vvv` gibt alle PCI-Fähigkeiten aus. Bei der R9700 sollte `current size` etwa der VRAM-Größe entsprechen (32 GB). Steht dort 256 MB, ist ReBAR im BIOS noch aus.

**2.3 VRAM-Größe prüfen**

```bash
cat /sys/class/drm/card*/device/mem_info_vram_total
```

Der Wert ist in Byte angegeben und sollte bei rund 34 Milliarden liegen (32 GiB).

**2.4 Benutzer in die GPU-Gruppen aufnehmen**

```bash
sudo usermod -aG render,video $USER
```

- `-G render,video` setzt die Zusatzgruppen, `-a` hängt sie an, statt bestehende Gruppen zu ersetzen. Ohne `-a` verlierst du z. B. die `sudo`-Gruppe.

**2.5 rocminfo aus dem Ubuntu-Archiv installieren**

Ubuntu 26.04 führt ROCm 7.1 im eigenen Archiv ([Ubuntu-Blog](https://ubuntu.com/blog/amd-rocm-on-ubuntu)). Für einen schnellen Host-Check reicht ein Werkzeug:

```bash
sudo apt install -y rocminfo
rocminfo | grep -m1 gfx1201
```

`grep -m1` bricht nach dem ersten Treffer ab. Erwartet: `gfx1201`. Radiance selbst braucht das Werkzeug nicht. Du brauchst es aber in Schritt 3.6, um die R9700 von der integrierten Grafik zu unterscheiden.

**2.6 Alte Docker-Pakete entfernen**

```bash
sudo apt remove $(dpkg --get-selections docker.io docker-compose docker-compose-v2 docker-doc podman-docker containerd runc | cut -f1)
```

`dpkg --get-selections` listet nur die davon installierten Pakete, `cut -f1` schneidet die Paketnamen heraus. Meldet apt „nichts zu tun“, ist das in Ordnung.

**2.7 Docker-Repository einrichten** ([offizielle Anleitung](https://docs.docker.com/engine/install/ubuntu/), Ubuntu 26.04 „Resolute“ wird unterstützt)

```bash
sudo install -m 0755 -d /etc/apt/keyrings
sudo curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
sudo chmod a+r /etc/apt/keyrings/docker.asc
```

- `install -m 0755 -d` legt das Verzeichnis mit festen Rechten an.
- `curl -fsSL`: `-f` bricht bei HTTP-Fehlern ab, `-s` ohne Fortschrittsbalken, `-S` zeigt trotzdem Fehler, `-L` folgt Weiterleitungen.
- `chmod a+r` macht den Schlüssel für apt lesbar.

```bash
sudo tee /etc/apt/sources.list.d/docker.sources <<EOF
Types: deb
URIs: https://download.docker.com/linux/ubuntu
Suites: $(. /etc/os-release && echo "${UBUNTU_CODENAME:-$VERSION_CODENAME}")
Components: stable
Architectures: $(dpkg --print-architecture)
Signed-By: /etc/apt/keyrings/docker.asc
EOF
```

Die `Suites`-Zeile liest den Codenamen aus `/etc/os-release`. Kubuntu 26.04 setzt dort `resolute`, also dasselbe Repository wie Ubuntu.

**2.8 Docker installieren**

```bash
sudo apt update
sudo apt install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
```

**2.9 Docker ohne sudo nutzen**

```bash
sudo usermod -aG docker $USER
```

Achtung: Mitglieder der Gruppe `docker` haben faktisch Root-Rechte auf dem Rechner.

Jetzt einmal ab- und wieder anmelden (oder neu starten), damit die Gruppen `render`, `video` und `docker` aktiv werden. Prüfen:

```bash
id -nG
docker run --rm hello-world
```

`id -nG` listet deine Gruppennamen. `--rm` löscht den Testcontainer nach dem Lauf.

## Schritt 3: Radiance installieren

Ziel dieses Schritts: Das Radiance-Image liegt lokal unter einem festen Tag, die Doku ist auf der Platte, und du weißt, unter welcher Kennung Radiance die R9700 ansprechen soll.

**3.1 Verzeichnisse anlegen**

```bash
sudo mkdir -p /opt/radiance/{models,config}
sudo chown -R "$USER":"$USER" /opt/radiance
```

- `mkdir -p` legt fehlende Elternordner mit an und meldet keinen Fehler, wenn sie schon existieren. `{models,config}` erzeugt beide Unterordner in einem Befehl.
- `chown -R` übergibt den Baum rekursiv deinem Benutzer, damit Downloads und Konfiguration ohne `sudo` gehen.

**3.2 Image herunterladen**

```bash
docker pull stilldeadcode/radiance:latest
```

Das Image ist rund 423 MB groß und enthält den ROCm-Userspace sowie fertige Kernel für gfx1201 (RDNA4), gfx12-generic, gfx11-generic und gfx1151 ([README](https://codeberg.org/StillDeadcode/radiance), [Level1Techs-Guide](https://forum.level1techs.com/t/ultimate-2x-r9700-guide-for-qwen-3-8-27b-mxfp4-200t-s-c-1-500t-s-at-c-8/257789)).

**3.3 Getestete Version einfrieren**

```bash
docker tag stilldeadcode/radiance:latest radiance:stable
```

Der Dienst startet später immer `radiance:stable`. So zieht ein versehentliches `docker pull` keine ungetestete Version in den laufenden Betrieb. Wie du sauber aktualisierst, steht in Schritt 9.5.

**3.4 Quellcode und Doku lokal ablegen**

```bash
git clone --depth 1 https://codeberg.org/StillDeadcode/radiance.git /opt/radiance/src
```

`--depth 1` holt nur den neuesten Stand ohne Historie. Wichtig sind drei Dateien, die alle Konfigurationsschlüssel beschreiben:

- `docs/GUIDE.md`: alle Schlüssel der `radiance.yaml`
- `docs/MULTIMODEL.md`: mehrere Modelle hinter einem Port, Laden und Tauschen bei Bedarf
- `docs/DOCKER.md`: alle Optionen für `docker run`

```bash
less /opt/radiance/src/docs/MULTIMODEL.md
```

**3.5 CLI-Hilfe prüfen**

```bash
docker run --rm radiance:stable --help | less
```

Der Einstiegspunkt des Images ist das Radiance-Programm, alles nach dem Image-Namen geht direkt an Radiance. Prüfe hier, dass die Schlüssel aus Schritt 5 in deiner Version existieren. Unbekannte Optionen sind laut Guide meist Tippfehler.

**3.6 Die R9700 eindeutig identifizieren**

Der Ryzen 9 9950X hat eine eigene integrierte Grafik. Taucht sie in ROCm als zweite GPU auf, muss Radiance sie ignorieren, denn das Image enthält keine Kernel für sie.

```bash
rocminfo | grep -E 'Marketing Name|Uuid|Name: +gfx'
```

- `grep -E` nutzt erweiterte reguläre Ausdrücke, `|` bedeutet „oder“.
- Notiere die `Uuid` (Form `GPU-…`) des Blocks mit `gfx1201` und `AMD Radeon AI PRO R9700`. Diese Kennung kommt in Schritt 5 in `ROCR_VISIBLE_DEVICES`, sodass Radiance nur die R9700 sieht.

**Empfehlung zum Desktop:** Schließe den Monitor an den Mainboard-Ausgang an und stelle im BIOS die primäre Anzeige auf die integrierte Grafik (oft „Initial Display Output: IGD“). Radiance belegt beim Start fast den gesamten VRAM, im Praxistest blieben 255 MiB frei ([Quelle](https://akougkas.io/journal/2026/serving-qwen4-35b-a3b-on-a-radeon-ai-pro-r9700/)). KDE Plasma auf derselben Karte würde mit Radiance um Speicher konkurrieren.

## Schritt 4: Modelle herunterladen

Ziel dieses Schritts: Je eine `.rad`-Datei pro Modell liegt in `/opt/radiance/models`. Beide Dateien enthalten schon den DFlash2-Drafter für spekulatives Decoding, du musst nichts extra laden.

**4.1 Hugging-Face-CLI installieren**

```bash
pipx install huggingface_hub
hf --help
```

`pipx install` legt das Paket in einer eigenen virtuellen Umgebung ab und stellt den Befehl `hf` bereit. Beide Modell-Repositories sind frei zugänglich, ein Login ist nicht nötig.

**4.2 Quantisierung wählen**

| Modell | Datei | Größe | KL-Abweichung zu BF16 | Einsatz |
| --- | --- | --- | --- | --- |
| Qwen4-35B-A3B | `qwen4-35b-a3b-iq4r-v4-df2` | 40,52 GiB, ca. 21,5 GiB im VRAM | 0,02164 | **Empfohlen.** Viel Platz für KV-Cache und 262K Kontext |
| Qwen4-35B-A3B | `qwen4-35b-a3b-iq5r-v4-df2` | 44,26 GiB, ca. 25,2 GiB im VRAM | 0,01498 | Bessere Qualität, weniger Platz für parallele Sequenzen |
| Qwen3.8-27B | `qwen3.8-27b-iq5r-v4` | 5,433 bit pro Gewicht | 0,00154 | **Empfohlen.** Größte Stufe, die laut Modellkarte mit langem Kontext auf eine Karte passt |
| Qwen3.8-27B | `qwen3.8-27b-iq4r-l-v4` | 4,793 bit pro Gewicht | 0,00297 | Ausweichstufe, falls der KV-Cache knapp wird |

Quellen: [Qwen4-Modellkarte](https://huggingface.co/StillDeadcode/qwen4-35b-a3b-iqr-v4), [Qwen3.8-Modellkarte](https://huggingface.co/StillDeadcode/qwen3.8-27b-iqr-v4). Die Qwen4-Dateien brauchen Radiance 2.6.0 oder neuer. Bei Qwen4 liegt die 19,07 GiB große N-Gramm-Tabelle in der Datei, wird aber nicht in den VRAM geladen.

**4.3 Qwen4-35B-A3B laden**

```bash
hf download StillDeadcode/qwen4-35b-a3b-iqr-v4 \
  --include 'qwen4-35b-a3b-iq4r-v4-df2*.rad' \
  --local-dir /opt/radiance/models
```

- `--include` lädt nur Dateien, die zum Muster passen. **Ohne diesen Filter lädt `hf` alle 15 Größenstufen des Repositorys**, also mehrere hundert GiB.
- Der Stern im Muster fängt ein mögliches Datums-Suffix im Dateinamen ab.
- `--local-dir` schreibt die echte Datei in den Ordner, statt sie im versteckten Hugging-Face-Cache abzulegen.

**4.4 Qwen3.8-27B laden**

```bash
hf download StillDeadcode/qwen3.8-27b-iqr-v4 \
  --include 'qwen3.8-27b-iq5r-v4.rad' \
  --local-dir /opt/radiance/models
```

**4.5 Ergebnis prüfen**

```bash
ls -lh /opt/radiance/models/*.rad
```

`-l` zeigt Details, `-h` Größen in lesbaren Einheiten. **Notiere die exakten Dateinamen**, sie kommen in Schritt 5 in die Konfiguration.

## Schritt 5: Radiance konfigurieren und als Dienst starten

Ziel dieses Schritts: Eine `radiance.yaml` beschreibt beide Modelle, ein systemd-Dienst startet den Container beim Booten, und die API antwortet auf `127.0.0.1:8000`. Radiance bedient mehrere Modelle hinter einem Port und lädt oder tauscht sie bei Bedarf ([README](https://codeberg.org/StillDeadcode/radiance), Details in `docs/MULTIMODEL.md`). Welches Modell läuft, entscheidet das Feld `model` der Anfrage.

**5.1 Umgebungsdatei mit GPU-Kennung und API-Schlüssel anlegen**

Setze zuerst die UUID aus Schritt 3.6 ein:

```bash
R9700_UUID=GPU-HIER_DEINE_UUID
```

```bash
cat > /opt/radiance/config/radiance.env <<EOF
RENDER_GID=$(getent group render | cut -d: -f3)
VIDEO_GID=$(getent group video | cut -d: -f3)
ROCR_VISIBLE_DEVICES=${R9700_UUID}
RADIANCE_API_KEY=$(openssl rand -hex 32)
EOF
chmod 600 /opt/radiance/config/radiance.env
```

- `getent group render | cut -d: -f3` liest die numerische Gruppen-ID. Der Container braucht die Host-IDs, nicht die Namen.
- `ROCR_VISIBLE_DEVICES` beschränkt ROCm im Container auf die R9700.
- `openssl rand -hex 32` erzeugt einen zufälligen Schlüssel mit 64 Hex-Zeichen.
- `chmod 600` macht die Datei nur für dich lesbar.

**5.2 radiance.yaml schreiben**

Passe die beiden `model:`-Pfade an die Dateinamen aus Schritt 4.5 an.

```bash
cat > /opt/radiance/config/radiance.yaml <<'EOF'
server:
  host: 127.0.0.1
  port: 8000
  api-key-env: RADIANCE_API_KEY

memory:
  gpu-headroom-mib: 768

models:
  qwen4-35b-a3b:
    aliases: [qwen4]
    model: /models/qwen4-35b-a3b-iq4r-v4-df2.rad
    tp: 1
    max-model-len: 262144
    max-num-seqs: 4
    kv-cache-dtype: i8
    ngram-placement: ram
    checkpoint-slots: 32
    num-speculative-tokens: 3

  qwen3.8-27b:
    aliases: [qwen38]
    model: /models/qwen3.8-27b-iq5r-v4.rad
    tp: 1
    max-model-len: 200000
    max-num-seqs: 4
    kv-cache-dtype: fp8
    temp: 1.0
    top-p: 0.95
EOF
```

`<<'EOF'` mit Hochkommas verhindert, dass die Shell irgendetwas im Text ersetzt.

| Schlüssel | Bedeutung |
| --- | --- |
| `server.host: 127.0.0.1` | Nur lokal erreichbar. Für Zugriff aus dem LAN `0.0.0.0` setzen, dann aber Firewall und Schlüssel pflegen. |
| `server.api-key-env` | Name der Umgebungsvariable, die den API-Schlüssel enthält ([Quelle](https://github.com/asf0/radiance-strix-egpu)) |
| `memory.gpu-headroom-mib` | VRAM, den Radiance frei lässt. Läuft der Desktop auf der R9700, erhöhe auf etwa 2048. |
| `aliases` | Kurznamen, die Clients im Feld `model` schicken dürfen |
| `tp: 1` | Tensor-Parallel-Breite, also eine Karte |
| `max-model-len` | Höchste Kontextlänge pro Anfrage (Prompt plus Antwort). Längere Anfragen enden mit HTTP 400. |
| `max-num-seqs` | Gleichzeitige Sequenzen. Mehr Sequenzen oder mehr Kontext verkleinern den KV-Cache pro Sequenz ([Level1Techs](https://forum.level1techs.com/t/ultimate-2x-r9700-guide-for-qwen-3-8-27b-mxfp4-200t-s-c-1-500t-s-at-c-8/257789)). Vier passt zu 2 bis 4 parallelen Agenten. |
| `kv-cache-dtype` | 8-Bit-KV-Cache (`i8` oder `fp8`) halbiert den Speicher gegenüber BF16. Die Werte folgen den jeweiligen Modellkarten. |
| `ngram-placement: ram` | Kopiert die 19 GiB große Qwen4-Tabelle in gepinnten Host-RAM. `disk` liest sie aus der Datei und war im Test 4 bis 5 % langsamer, bei kurzen Prompts im Prefill um ein Viertel ([doug.sh](https://doug.sh/posts/qwen4-35b-a3b-r9700-benchmarks/)). |
| `checkpoint-slots` | Gespeicherte Zwischenstände, damit lange, gleich beginnende Agenten-Prompts nicht neu berechnet werden. Kostet Host-RAM, im Praxistest rund 2,5 GiB. |
| `num-speculative-tokens` | Tiefe des DFlash2-Drafters, `0` schaltet ihn ab. Die Entwürfe werden geprüft und ändern nur das Tempo, nicht die Ausgabe ([Modellkarte](https://huggingface.co/StillDeadcode/qwen3.8-27b-iqr-v4)). |
| `temp`, `top-p` | Standard-Sampling, wenn der Client nichts schickt. Qwen hat Qwen3.8-27B mit 1,0 und 0,95 evaluiert. |

**5.3 Konfiguration testen**

```bash
set -a; . /opt/radiance/config/radiance.env; set +a
```

`set -a` exportiert alle folgenden Variablen automatisch, `.` liest die Datei ein, `set +a` schaltet das wieder ab.

```bash
docker run --rm -it --name radiance --init --network host \
  --device /dev/kfd --device /dev/dri \
  --group-add "$RENDER_GID" --group-add "$VIDEO_GID" \
  --security-opt seccomp=unconfined --ulimit memlock=-1 \
  -e ROCR_VISIBLE_DEVICES -e RADIANCE_API_KEY \
  -v /opt/radiance/models:/models:ro \
  -v /opt/radiance/config/radiance.yaml:/etc/radiance/radiance.yaml:ro \
  radiance:stable --config /etc/radiance/radiance.yaml --check
```

| Flag | Zweck |
| --- | --- |
| `--rm` | Container nach dem Ende löschen |
| `-it` | Interaktiv mit Terminal, damit Strg+C den Test sauber beendet |
| `--init` | Kleiner Init-Prozess im Container, leitet Signale weiter und räumt Zombie-Prozesse ab |
| `--network host` | Der Server lauscht direkt auf dem Host-Netz, ohne Port-Mapping |
| `--device /dev/kfd`, `--device /dev/dri` | Reicht die ROCm-Compute- und Render-Schnittstellen in den Container |
| `--group-add` | Gibt dem Container-Prozess die Host-Gruppen `render` und `video` |
| `--security-opt seccomp=unconfined` | Nötig, weil Radiance `io_uring` nutzt ([doug.sh](https://doug.sh/posts/qwen4-35b-a3b-r9700-benchmarks/)) |
| `--ulimit memlock=-1` | Unbegrenzt gepinnter Speicher. Ohne diese Option bricht Radiance mit „libavx: cannot make a ring“ ab. |
| `-e VAR` ohne Wert | Übernimmt die Variable aus deiner Shell, der Schlüssel taucht so nicht in der Prozessliste auf |
| `-v …:ro` | Bindet Modelle und Konfiguration schreibgeschützt ein |
| `--config` | Pfad zur YAML im Container |
| `--check` | Prüft die Konfiguration, ohne den Server dauerhaft zu starten |

Läuft der Check ohne Fehler, starte denselben Befehl ohne `--check` und lass ihn im Terminal laufen. Teste in einem zweiten Terminal (dort vorher wieder `set -a; . /opt/radiance/config/radiance.env; set +a`):

```bash
curl -sf http://127.0.0.1:8000/health && echo OK
curl -s -H "Authorization: Bearer $RADIANCE_API_KEY" http://127.0.0.1:8000/v1/models | jq
```

```bash
curl -s http://127.0.0.1:8000/v1/chat/completions \
  -H "Authorization: Bearer $RADIANCE_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"model":"qwen4","messages":[{"role":"user","content":"Nenne die Hauptstadt von Frankreich."}],"max_tokens":2048,"reasoning_effort":"low"}' \
  | jq -r '.choices[0].message.content'
```

- `curl -s` ohne Fortschrittsanzeige, `-f` gibt bei HTTP-Fehlern einen Fehlercode zurück, `-H` setzt einen Header, `-d` sendet den JSON-Körper.
- `jq -r` gibt den Text ohne Anführungszeichen aus.
- `max_tokens` großzügig setzen: Bei kleinen Werten kann die Antwort leer bleiben, weil das Modell sein Budget mit Nachdenken verbraucht ([doug.sh](https://doug.sh/posts/qwen4-35b-a3b-r9700-benchmarks/)).

Das Web-Dashboard erreichst du unter `http://127.0.0.1:8000/`. Danach den Testcontainer mit Strg+C beenden.

**5.4 systemd-Dienst anlegen**

```bash
sudo tee /etc/systemd/system/radiance.service > /dev/null <<'EOF'
[Unit]
Description=Radiance LLM-Server (Radeon AI PRO R9700)
Requires=docker.service
After=docker.service network-online.target
Wants=network-online.target

[Service]
EnvironmentFile=/opt/radiance/config/radiance.env
ExecStartPre=-/usr/bin/docker rm -f radiance
ExecStart=/usr/bin/docker run --rm --name radiance --init --network host \
  --device /dev/kfd --device /dev/dri \
  --group-add ${RENDER_GID} --group-add ${VIDEO_GID} \
  --security-opt seccomp=unconfined --ulimit memlock=-1 \
  -e ROCR_VISIBLE_DEVICES -e RADIANCE_API_KEY \
  -v /opt/radiance/models:/models:ro \
  -v /opt/radiance/config/radiance.yaml:/etc/radiance/radiance.yaml:ro \
  radiance:stable --config /etc/radiance/radiance.yaml
ExecStop=/usr/bin/docker stop -t 30 radiance
Restart=on-failure
RestartSec=15

[Install]
WantedBy=multi-user.target
EOF
```

- `EnvironmentFile` lädt GIDs, GPU-Kennung und Schlüssel. systemd ersetzt `${RENDER_GID}` direkt in `ExecStart`.
- `ExecStartPre=-…` räumt einen hängengebliebenen Container weg. Das `-` vor dem Pfad ignoriert Fehler, wenn keiner existiert.
- `docker stop -t 30` gibt Radiance 30 Sekunden zum sauberen Beenden.
- `Restart=on-failure` startet nach einem Absturz nach 15 Sekunden neu.

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now radiance
journalctl -u radiance -f
```

`daemon-reload` liest die neue Unit ein, `enable --now` aktiviert den Autostart und startet sofort, `journalctl -f` folgt dem Log live.

**5.5 Modelle wechseln**

Du musst nichts umschalten: Eine Anfrage mit `"model":"qwen38"` lädt Qwen3.8-27B, eine mit `"model":"qwen4"` wieder Qwen4. Ein Wechsel dauert grob 20 Sekunden, im Praxistest dauerte allein das Laden der Qwen4-Tabelle 17,9 Sekunden ([Quelle](https://akougkas.io/journal/2026/serving-qwen4-35b-a3b-on-a-radeon-ai-pro-r9700/)). Damit Agenten nicht ständig hin und her tauschen, gilt in dieser Anleitung:

- Alle Paperclip-Agenten und Research-Agents nutzen `qwen4`.
- `qwen38` wählst du gezielt in interaktiven pi-Sitzungen für schwierige Aufgaben.

Wird der Host-RAM knapp, weil Radiance das gerade inaktive Modell im RAM vorhält, sieh in `docs/MULTIMODEL.md` nach den Schlüsseln `ttl` und `park`. Eine veröffentlichte Single-Card-Konfiguration nutzt zum Beispiel `ttl: 60m` und `park: { ram: never }` ([Beispiel](https://huggingface.co/pvelati/Qwen4-35B-A3B-Uncensored-IQR-V4)).

## Schritt 6: pi als Coding-Agent anbinden

Ziel dieses Schritts: pi läuft im Terminal und kennt Radiance als Anbieter mit beiden Modellen. pi hat kein Flag und keine Umgebungsvariable für eine eigene Basis-URL, eigene Endpunkte kommen deshalb immer in `~/.pi/agent/models.json` ([Paperclip-Doku zu pi](https://docs.paperclip.ing/reference/adapters/pi/)).

**6.1 Node.js 24 installieren**

pi braucht bei Installation über npm Node.js 22.19 oder neuer, Paperclip braucht Node.js ebenfalls. Das Ubuntu-Archiv liefert Node 22 mit einem veralteten npm 9.2 und rund 570 Einzelpaketen ([Quelle](https://computingforgeeks.com/how-to-install-node-js-on-ubuntu-debian/)). NodeSource liefert ein einzelnes Paket:

```bash
curl -fsSL https://deb.nodesource.com/setup_24.x | sudo -E bash -
sudo apt install -y nodejs
node -v && npm -v
```

`sudo -E` behält deine Umgebungsvariablen (z. B. Proxy-Einstellungen) für das Einrichtungsskript.

**6.2 pi installieren**

```bash
curl -fsSL https://pi.dev/install.sh | sh
pi --version
```

Der offizielle Installer pinnt alle Abhängigkeiten ([Quickstart](https://docs.pi.dev/latest/quickstart)). Alternative über npm, ohne gepinnte Abhängigkeiten:

```bash
sudo npm install -g --ignore-scripts @earendil-works/pi-coding-agent
```

- `-g` installiert global, `--ignore-scripts` führt keine Installationsskripte von Abhängigkeiten aus.

**6.3 Radiance als Anbieter eintragen**

```bash
mkdir -p ~/.pi/agent
cat > ~/.pi/agent/models.json <<'EOF'
{
  "$schema": "https://pi.dev/schemas/models.schema.json",
  "providers": {
    "radiance": {
      "name": "Radiance lokal",
      "baseUrl": "http://127.0.0.1:8000/v1",
      "api": "openai-completions",
      "apiKey": "!sed -n 's/^RADIANCE_API_KEY=//p' /opt/radiance/config/radiance.env",
      "compat": {
        "supportsDeveloperRole": false,
        "supportsReasoningEffort": true,
        "maxTokensField": "max_tokens"
      },
      "models": [
        {
          "id": "qwen4",
          "name": "Qwen4 35B-A3B (Radiance)",
          "reasoning": true,
          "input": ["text", "image"],
          "contextWindow": 262144,
          "maxTokens": 32768,
          "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 },
          "thinkingLevelMap": { "minimal": "minimal", "low": "low", "medium": "high", "high": "high", "xhigh": "xhigh" }
        },
        {
          "id": "qwen38",
          "name": "Qwen3.8 27B (Radiance)",
          "reasoning": true,
          "input": ["text", "image"],
          "contextWindow": 200000,
          "maxTokens": 32768,
          "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 },
          "thinkingLevelMap": { "minimal": "minimal", "low": "low", "medium": "high", "high": "high", "xhigh": "xhigh" }
        }
      ]
    }
  }
}
EOF
```

| Feld | Bedeutung |
| --- | --- |
| `$schema` | Aktiviert Prüfung und Autovervollständigung im Editor |
| `baseUrl` | Radiance-Endpunkt inklusive `/v1` |
| `api: openai-completions` | OpenAI Chat Completions, die kompatibelste Variante ([pi-Doku](https://unpkg.com/@earendil-works/pi-coding-agent@0.83.0/docs/models.md)) |
| `apiKey: "!…"` | Ein führendes `!` führt den Rest als Befehl aus und nutzt dessen Ausgabe. Der Schlüssel steht so nur in `radiance.env`. Alternativ geht `"$RADIANCE_API_KEY"` für eine Umgebungsvariable. |
| `supportsDeveloperRole: false` | Schickt den Systemprompt als `system`-Nachricht statt als `developer`-Rolle, die manche OpenAI-kompatiblen Server nicht kennen |
| `supportsReasoningEffort: true` | pi sendet `reasoning_effort` |
| `maxTokensField` | Name des Feldes für die maximale Ausgabelänge |
| `reasoning`, `input` | Denkmodus vorhanden, Bilder als Eingabe erlaubt. Beide Radiance-Container unterstützen Vision ([README](https://codeberg.org/StillDeadcode/radiance)). |
| `contextWindow` | Muss zu `max-model-len` in der `radiance.yaml` passen |
| `maxTokens: 32768` | Ausgabegrenze, mit der Qwen Qwen3.8-27B auf Software-Engineering-Aufgaben evaluiert hat ([Modellkarte](https://huggingface.co/Qwen/Qwen3.8-27B)) |
| `thinkingLevelMap` | Übersetzt pi-Denkstufen in Radiance-Werte. Radiance kennt `low`, `high` und `xhigh`, aber kein `medium`, und `minimal` schaltet das Denken ab ([doug.sh](https://doug.sh/posts/qwen4-35b-a3b-r9700-benchmarks/)). |

**6.4 Modelle prüfen und auswählen**

```bash
pi --list-models | grep radiance
```

Erwartet: `radiance/qwen4` und `radiance/qwen38`. Dann in einem Projektordner:

```bash
cd ~/projekte/mein-projekt
pi
```

In pi `/model` eingeben, `radiance/qwen4` wählen und mit `Strg+S` als Standard für neue Sitzungen speichern ([pi-Doku](https://docs.pi.dev/latest/models)). Die Datei `models.json` wird bei jedem `/model` neu gelesen, Änderungen brauchen keinen Neustart.

**6.5 Arbeitsweise mit zwei Modellen**

- **Standard:** `radiance/qwen4` für Implementierung, Tests und schnelle Iterationen.
- **Eskalation:** Mit `/model` auf `radiance/qwen38` wechseln, wenn ein Bug hartnäckig ist, ein Refactoring über viele Dateien geht oder ein Review ansteht. Der erste Aufruf lädt das Modell, rechne mit rund 20 Sekunden.
- **Fortsetzen:** `pi --continue` setzt die letzte Sitzung fort, `/resume` wählt eine ältere.
- **Achtung:** pi fragt nicht vor jedem Werkzeugaufruf nach ([Quickstart](https://docs.pi.dev/latest/quickstart)). Arbeite in Git-Repositories und committe vor größeren autonomen Läufen.

## Schritt 7: Paperclip installieren und pi-Agenten anbinden

Ziel dieses Schritts: Paperclip läuft als Benutzerdienst auf `127.0.0.1:3100` und startet pi-Agenten über den Adapter `pi_local`, die alle `radiance/qwen4` nutzen. Paperclip orchestriert nur, es ersetzt weder Agenten noch Modell-Anbieter ([dev.to](https://dev.to/apilover/paperclip-the-free-tool-that-turns-ai-agents-into-a-software-team-hp)).

**7.1 Paperclip global installieren**

```bash
sudo npm install -g paperclipai
paperclipai --help
```

Eine globale Installation statt `npx` sorgt dafür, dass der Dienst immer dieselbe Version startet.

**7.2 Ersteinrichtung**

```bash
paperclipai onboard --yes
```

- `--yes` übernimmt alle Standardwerte. Der Schnellstart nutzt den vertrauenswürdigen Loopback-Modus, also nur lokal erreichbar ([Paperclip-README](https://bestofjs.org/projects/paperclip)).
- Für Zugriff aus dem LAN mit Anmeldung: `paperclipai onboard --yes --bind lan`.
- Paperclip bringt eine eingebettete PostgreSQL-Datenbank mit, die Daten liegen unter `~/.paperclip` ([Umgebungsvariablen](https://docs.paperclip.ing/reference/deploy/environment-variables/)).

**7.3 Radiance als pi-Anbieter für Paperclip hinterlegen**

Bei Agenten-Läufen ersetzt Paperclip das Verzeichnis `~/.pi/agent` durch ein verwaltetes Verzeichnis. Eigene Anbieter kommen deshalb über die Server-Variable `PAPERCLIP_PI_PROVIDERS`, im selben Format wie der `providers`-Block der `models.json` ([Paperclip-Doku zu pi](https://docs.paperclip.ing/reference/adapters/pi/)).

```bash
cat > /opt/radiance/config/paperclip.env <<'EOF'
PAPERCLIP_PI_PROVIDERS='{"radiance":{"baseUrl":"http://127.0.0.1:8000/v1","api":"openai-completions","apiKey":"{env:RADIANCE_API_KEY}","compat":{"supportsDeveloperRole":false,"supportsReasoningEffort":true,"maxTokensField":"max_tokens"},"models":[{"id":"qwen4","name":"Qwen4 35B-A3B (Radiance)","reasoning":true,"input":["text","image"],"contextWindow":262144,"maxTokens":32768,"cost":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0}}]}}'
PAPERCLIP_ADAPTER_MODELS='{"pi_local":[{"id":"radiance/qwen4"}]}'
EOF
chmod 600 /opt/radiance/config/paperclip.env
```

- `{env:RADIANCE_API_KEY}` ersetzt Paperclip serverseitig durch den Wert aus der Prozessumgebung, der Schlüssel steht also nicht im JSON.
- Die äußeren einfachen Anführungszeichen sorgen dafür, dass systemd die inneren doppelten unverändert lässt.
- `PAPERCLIP_ADAPTER_MODELS` macht `radiance/qwen4` in der Modellauswahl der Oberfläche sichtbar ([PR #16148](https://github.com/paperclipai/paperclip/pull/16148)).
- Qwen3.8-27B steht hier bewusst nicht drin, damit Agenten das Modell nicht hin und her tauschen.

**7.4 Paperclip als Benutzerdienst einrichten**

```bash
mkdir -p ~/.config/systemd/user
cat > ~/.config/systemd/user/paperclip.service <<'EOF'
[Unit]
Description=Paperclip Agent-Orchestrierung
After=network-online.target

[Service]
EnvironmentFile=/opt/radiance/config/radiance.env
EnvironmentFile=/opt/radiance/config/paperclip.env
ExecStart=/usr/bin/paperclipai run
Restart=on-failure
RestartSec=10

[Install]
WantedBy=default.target
EOF
```

```bash
systemctl --user daemon-reload
systemctl --user enable --now paperclip
loginctl enable-linger "$USER"
```

- `--user` verwaltet Dienste deines Benutzers, Paperclip läuft so mit deinen Rechten und findet `pi` sowie deine Repositories.
- `paperclipai run` richtet bei fehlender Konfiguration automatisch ein und prüft das System vor dem Start ([DEVELOPING.md](https://raw.githubusercontent.com/paperclipai/paperclip/HEAD/doc/DEVELOPING.md)).
- `enable-linger` startet deine Benutzerdienste schon beim Booten, ohne dass du angemeldet sein musst.
- Prüfen mit `systemctl --user status paperclip` und `journalctl --user -u paperclip -f`. Die Oberfläche öffnest du unter `http://127.0.0.1:3100`.

**7.5 Firma und Agenten anlegen**

In der Oberfläche legst du zuerst eine Firma mit Mission an, dann Agenten mit dem Adapter „Pi Local“. Eine schlanke Startbesetzung für eine Karte:

| Agent | Aufgabe | Modell | Denkstufe |
| --- | --- | --- | --- |
| Tech Lead | Zerlegt Ziele in Tickets, schreibt Specs, prüft Ergebnisse | `radiance/qwen4` | `high` |
| Engineer | Implementiert Tickets testgetrieben im Projekt-Workspace | `radiance/qwen4` | `high` |
| Researcher | Recherchiert und schreibt Berichte (Schritt 8) | `radiance/qwen4` | `low` |

Beispiel für die Adapter-Konfiguration eines Agenten:

```json
{
  "adapterType": "pi_local",
  "adapterConfig": {
    "model": "radiance/qwen4",
    "thinking": "high",
    "instructionsFilePath": "/home/DEINNAME/paperclip/rollen/engineer.md",
    "timeoutSec": 3600,
    "graceSec": 30
  }
}
```

| Feld | Bedeutung ([Paperclip-Doku](https://docs.paperclip.ing/reference/adapters/pi/)) |
| --- | --- |
| `model` | Pflichtfeld im Format `anbieter/modell` |
| `thinking` | `off`, `minimal`, `low`, `medium`, `high` oder `xhigh`. pi übersetzt das über die `thinkingLevelMap` aus Schritt 6. |
| `instructionsFilePath` | Absoluter Pfad zu einer Markdown-Datei, die als zusätzlicher Systemprompt angehängt wird. Hier gehören deine Regeln für Spec-Driven und Test-Driven Development hinein. |
| `timeoutSec` | Maximale Laufzeit eines Laufs, `0` heißt unbegrenzt. Lokale Modelle brauchen länger als Cloud-Modelle. |
| `graceSec` | Wartezeit nach SIGTERM, bevor der Lauf hart beendet wird |

Der Arbeitsordner kommt aus dem Projekt-Workspace in Paperclip, das Feld `cwd` ist veraltet. pi-Sitzungen liegen unter `~/.pi/paperclips/` und werden beim nächsten Heartbeat mit `--session` fortgesetzt.

**7.6 Last auf die GPU begrenzen**

Radiance bedient mit `max-num-seqs: 4` vier Sequenzen gleichzeitig. Mehr gleichzeitig aktive Agenten stauen sich in der Warteschlange. Starte mit höchstens drei aktiven Agenten und großzügigen Heartbeat-Intervallen, und erhöhe erst, wenn `nvtop` und das Radiance-Dashboard Luft zeigen.

## Schritt 8: Research-Agents einrichten

Ziel dieses Schritts: Agenten können ohne API-Schlüssel im Web suchen, Seiten lesen und Daten auswerten. Die Basis sind eine lokale SearXNG-Instanz und zwei kleine Shell-Werkzeuge, die pi über sein Bash-Werkzeug aufruft. Das funktioniert interaktiv und in Paperclip-Läufen gleichermaßen, weil Paperclip bei Läufen ein eigenes pi-Verzeichnis nutzt und Erweiterungen aus `~/.pi/agent` dort nicht sicher verfügbar sind.

**8.1 SearXNG starten**

```bash
sudo mkdir -p /opt/searxng
docker run -d --name searxng --restart unless-stopped \
  -p 127.0.0.1:8888:8080 \
  -v /opt/searxng:/etc/searxng \
  searxng/searxng
```

- `-d` startet im Hintergrund, `--restart unless-stopped` startet den Container nach jedem Boot neu, außer du stoppst ihn selbst.
- `-p 127.0.0.1:8888:8080` veröffentlicht den Port nur auf dem Loopback-Interface.
- `-v /opt/searxng:/etc/searxng` legt die Konfiguration auf dem Host ab. Beim ersten Start schreibt der Container dort eine `settings.yml`.

**8.2 JSON-Ausgabe freischalten**

Such-Erweiterungen und Skripte brauchen das JSON-Format unter `search.formats` ([pi-Paket-Doku](https://pi.dev/packages/@blazer2k/pi-searxng?name=web&page=6)).

```bash
sudo nano /opt/searxng/settings.yml
```

Suche den Block `formats:` unter `search:` und ergänze `- json`:

```yaml
search:
  formats:
    - html
    - json
```

```bash
docker restart searxng
curl -s 'http://127.0.0.1:8888/search?q=rdna4&format=json' | jq '.results[0].url'
```

Erwartet: eine URL. Beachte: Deine Suchanfragen gehen über SearXNG an öffentliche Suchmaschinen, alles andere bleibt lokal.

**8.3 Werkzeuge für Suche und Lesen**

```bash
sudo apt install -y python3-venv
pipx install trafilatura
```

`trafilatura` zieht den Haupttext einer Webseite ohne Menüs und Werbung heraus.

```bash
cat > ~/.local/bin/websearch <<'EOF'
#!/usr/bin/env bash
# websearch "suchbegriff" [anzahl]  -> Titel, URL, Auszug
q="$1"; n="${2:-8}"
curl -s --get 'http://127.0.0.1:8888/search' \
  --data-urlencode "q=$q" --data 'format=json' \
  | jq -r --argjson n "$n" '.results[:$n][] | "\(.title)\n\(.url)\n\(.content // "")\n"'
EOF

cat > ~/.local/bin/webread <<'EOF'
#!/usr/bin/env bash
# webread URL  -> Haupttext der Seite als Markdown
trafilatura --markdown --links -u "$1"
EOF

chmod +x ~/.local/bin/websearch ~/.local/bin/webread
websearch "Radeon AI PRO R9700" 3
```

- `curl --get --data-urlencode` hängt den Suchbegriff korrekt kodiert an die URL.
- `jq --argjson n` übergibt die Trefferzahl als Zahl, `.results[:$n]` schneidet die Liste ab.
- Falls deine trafilatura-Version `--markdown` nicht kennt, zeigt `trafilatura --help` die verfügbaren Ausgabeformate.

**8.4 Umgebung für Datenanalysen**

```bash
mkdir -p ~/research
python3 -m venv ~/research/.venv
~/research/.venv/bin/pip install pandas duckdb matplotlib
```

Agenten rufen für Analysen `~/research/.venv/bin/python` auf und speichern Diagramme und Zwischenergebnisse als Dateien im Projektordner.

**8.5 Rollenanweisung für Research-Agents**

```bash
mkdir -p ~/paperclip/rollen
cat > ~/paperclip/rollen/researcher.md <<'EOF'
# Rolle: Research-Agent

Werkzeuge (über Bash):
- `websearch "begriff" [anzahl]` sucht im Web.
- `webread URL` liest eine Seite als Markdown.
- `~/research/.venv/bin/python` für Auswertungen mit pandas und duckdb.

Arbeitsregeln:
1. Formuliere zuerst 3 bis 6 Teilfragen.
2. Suche je Teilfrage mit mehreren Begriffen und lies die Quellen selbst, nicht nur die Auszüge.
3. Nenne zu jeder Aussage die URL. Trenne belegte Fakten von eigenen Schlüssen.
4. Notiere bei Zahlen und Ereignissen das Datum der Quelle.
5. Schreibe das Ergebnis nach `reports/JJJJ-MM-TT-thema.md`: Kurzfazit, Befunde, offene Fragen, Quellenliste.
EOF
```

Diese Datei trägst du beim Paperclip-Agenten „Researcher“ als `instructionsFilePath` ein.

**8.6 Research interaktiv oder als Einzelauftrag**

Interaktiv:

```bash
mkdir -p ~/research/thema-x && cd ~/research/thema-x
pi --append-system-prompt ~/paperclip/rollen/researcher.md
```

Als Einzelauftrag ohne Dialog:

```bash
pi --provider radiance --model qwen4 \
  --append-system-prompt ~/paperclip/rollen/researcher.md \
  -p "Recherchiere den aktuellen Stand von ROCm auf RDNA4 und schreibe einen Bericht."
```

- `--provider` und `--model` wählen Anbieter und Modell, `-p` übergibt den Auftrag direkt. Paperclip ruft pi auf dieselbe Weise auf ([Paperclip-Doku zu pi](https://docs.paperclip.ing/reference/adapters/pi/)).
- `--append-system-prompt` hängt die Rollendatei an den Systemprompt an. Prüfe mit `pi --help`, ob deine pi-Version dort einen Dateipfad oder Text erwartet.

**Optional: Such-Erweiterung für interaktives pi.** Wer Suche als eigenes Werkzeug statt über Bash möchte, installiert eine SearXNG-Erweiterung, zum Beispiel `pi install npm:@amartinr/pi-searxng` mit `export SEARXNG_URL=http://127.0.0.1:8888` ([Paketseite](https://pi.dev/packages/@amartinr/pi-searxng?page=18)). pi-Pakete können Code ausführen, lies den Quelltext vor der Installation.

## Schritt 9: Benchmark, Tuning und Betrieb

Ziel dieses Schritts: Du kennst die tatsächliche Geschwindigkeit deines Systems, weißt, an welchen Stellschrauben du drehen kannst, und aktualisierst ohne Risiko.

**9.1 Referenzwerte von einer einzelnen R9700**

| Messung | Wert | Bedingungen |
| --- | --- | --- |
| Qwen4 Decode, ein Stream | 212 bis 219 tok/s | Radiance 2.5.0, IQR-V4, 262K Kontext, i8-KV ([Quelle](https://akougkas.io/journal/2026/serving-qwen4-35b-a3b-on-a-radeon-ai-pro-r9700/)) |
| Qwen4 Decode, vier Streams gesamt | 508 bis 532 tok/s | wie oben |
| Qwen4 Decode bei 94K Kontext | 175 bis 200 tok/s | wie oben |
| Qwen4 Prefill, 14K Prompt | 1,4 bis 1,6 s bis zum ersten Token | wie oben |
| Qwen4 Prefill, 259,5K Prompt | 29,3 s (8.862 tok/s) | wie oben |
| Qwen4 im Vergleich zu llama.cpp | Prefill 4- bis 5-mal, Decode etwa 2-mal schneller | gleiche Karte, Messung desselben Autors |

Für Qwen3.8-27B auf nur einer Karte fand ich keine veröffentlichten Messwerte. Miss selbst mit 9.2.

**9.2 Eigener Schnelltest**

```bash
sudo apt install -y bc
set -a; . /opt/radiance/config/radiance.env; set +a

for m in qwen4 qwen38; do
  start=$(date +%s.%N)
  out=$(curl -s http://127.0.0.1:8000/v1/chat/completions \
    -H "Authorization: Bearer $RADIANCE_API_KEY" -H "Content-Type: application/json" \
    -d "{\"model\":\"$m\",\"messages\":[{\"role\":\"user\",\"content\":\"Schreibe eine Python-Klasse für einen LRU-Cache mit Tests.\"}],\"max_tokens\":4096,\"reasoning_effort\":\"low\"}")
  end=$(date +%s.%N)
  toks=$(echo "$out" | jq '.usage.completion_tokens')
  echo "$m: $toks Tokens, $(echo "scale=1; $toks/($end-$start)" | bc) tok/s inkl. Prefill"
done
```

- `date +%s.%N` liefert Sekunden mit Nanosekunden, `bc` rechnet mit Nachkommastellen.
- Der erste Durchlauf pro Modell enthält die Ladezeit. Führe die Schleife zweimal aus und werte den zweiten Lauf aus.

**9.3 Stellschrauben**

| Schlüssel | Wirkung | Empfehlung |
| --- | --- | --- |
| `num-speculative-tokens` | Tiefe des Drafters. Mehr bringt bei Code oft mehr Tempo, bei freiem Text weniger. | 0, 3 und 5 vergleichen. Im Agenten-Test akzeptierte Qwen4 41,7 bis 42,7 % der Entwürfe ([Quelle](https://akougkas.io/journal/2026/serving-qwen4-35b-a3b-on-a-radeon-ai-pro-r9700/)). |
| `max-num-seqs` | Parallelität gegen KV-Cache pro Sequenz | 1 für eine einzelne sehr lange Sitzung, 4 für mehrere Agenten |
| `max-model-len` | Höchstkontext | Qwen4 kann bis 1.048.576 Tokens. Mehr als 262K kostet viel Prefill-Zeit und Speicher. |
| `ngram-placement` | Qwen4-Tabelle im RAM oder von der SSD | `ram` bei 64 GB, `disk` falls der Host-RAM knapp wird |
| Quantisierung | Qualität gegen VRAM | Bei Qwen4 auf `iq5r-v4-df2` wechseln, wenn du mit zwei parallelen Sequenzen auskommst |

Nach jeder Änderung: `sudo systemctl restart radiance` und Test 9.2 wiederholen.

**9.4 Überwachen**

```bash
nvtop
journalctl -u radiance -f
systemctl --user status paperclip
```

Dazu das Radiance-Dashboard unter `http://127.0.0.1:8000/`.

**9.5 Sicher aktualisieren**

Radiance:

```bash
docker pull stilldeadcode/radiance:latest
docker tag radiance:stable radiance:previous
docker tag stilldeadcode/radiance:latest radiance:stable
sudo systemctl restart radiance
```

Zurück zur alten Version:

```bash
docker tag radiance:previous radiance:stable
sudo systemctl restart radiance
```

Vor einem Update die Versionshinweise lesen. Neue Container-Formate setzen oft eine Mindestversion voraus, und alte Versionen lehnen neue Dateien ab (Qwen3.8-IQR-V4 läuft z. B. erst nach Radiance 1.16.0).

pi und Paperclip:

```bash
pi update
sudo npm install -g paperclipai@latest
systemctl --user restart paperclip
```

SearXNG:

```bash
docker pull searxng/searxng
docker rm -f searxng
```

Danach den `docker run`-Befehl aus 8.1 erneut ausführen. Die Einstellungen in `/opt/searxng` bleiben erhalten.

**9.6 Sichern**

Sichere regelmäßig `~/.paperclip` (Datenbank, Firmen, Tickets), `~/.pi/agent`, `~/paperclip/rollen` und `/opt/radiance/config`. Die Modelle musst du nicht sichern, sie lassen sich neu laden.

## Fehlerbehebung

Die häufigsten Fehler lassen sich an Log-Zeilen oder HTTP-Codes erkennen. Erste Anlaufstellen sind immer `journalctl -u radiance -n 100`, `docker logs searxng` und `journalctl --user -u paperclip -n 100`.

| Symptom | Ursache | Lösung |
| --- | --- | --- |
| `/dev/kfd` fehlt | amdgpu ist nicht geladen | `lspci -nnk` und `sudo dmesg \| grep -i amdgpu` prüfen, `linux-firmware` aktualisieren, neu starten |
| `libavx: cannot make a ring` | Zu wenig gesperrter Speicher für io\_uring | `--ulimit memlock=-1` im `docker run` setzen ([Level1Techs](https://forum.level1techs.com/t/ultimate-2x-r9700-guide-for-qwen-3-8-27b-mxfp4-200t-s-c-1-500t-s-at-c-8/257789)) |
| Container beendet sich sofort | Fehler in Konfiguration oder Pfad | `--check` aus 5.3 ausführen, Modellpfade mit `ls /opt/radiance/models` vergleichen |
| `unknown option` | Tippfehler oder Schlüssel gibt es in deiner Version nicht | `docker run --rm radiance:stable --help` und `docs/GUIDE.md` prüfen |
| Radiance findet die falsche oder keine GPU | Integrierte Grafik sichtbar oder UUID falsch | UUID mit `rocminfo` prüfen und in `radiance.env` korrigieren |
| Speicherfehler beim Laden | VRAM belegt, z. B. durch den Desktop | Monitor an die integrierte Grafik, `gpu-headroom-mib` erhöhen, `max-num-seqs` oder `max-model-len` senken, kleinere Quantisierung |
| Host-RAM läuft voll | Qwen4-Tabelle, Checkpoints und geparktes Zweitmodell zusammen | `ngram-placement: disk`, weniger `checkpoint-slots`, `park` laut `docs/MULTIMODEL.md` |
| HTTP 400 `invalid_request_error` | Prompt länger als `max-model-len` | `contextWindow` in pi auf denselben Wert setzen, damit pi rechtzeitig kompaktiert |
| HTTP 400 bei `reasoning_effort` | Radiance kennt nur `low`, `high`, `xhigh`, dazu `none`/`minimal` zum Abschalten ([doug.sh](https://doug.sh/posts/qwen4-35b-a3b-r9700-benchmarks/)) | `thinkingLevelMap` aus Schritt 6 nutzen. Radiance hat außerdem eine Option `--reasoning-effort-map` zum Umschreiben von Werten, z. B. `high=xhigh` ([Forum](https://forum.level1techs.com/t/ultimate-2x-r9700-guide-for-qwen-3-8-27b-mxfp4-200t-s-c-1-500t-s-at-c-8/257789)) |
| Leere Antwort | `max_tokens` zu klein, das Modell verbraucht sein Budget beim Nachdenken | `max_tokens` erhöhen oder `reasoning_effort` senken |
| Erste Antwort nach Modellwechsel dauert lange | Radiance lädt das andere Modell, rund 20 s | Agenten auf ein Modell festlegen (Schritt 5.5) |
| Paperclip-Test meldet „Unknown provider“ oder „Pi returned no models“, echte Läufe gehen | Der Umgebungstest sah `PAPERCLIP_PI_PROVIDERS` in manchen Versionen nicht ([PR #23162](https://github.com/paperclipai/paperclip/pull/23162)) | Paperclip aktualisieren. Der Radiance-Eintrag in `~/.pi/agent/models.json` aus Schritt 6 hilft dem Test zusätzlich. |
| pi meldet fehlenden API-Schlüssel | Befehl im `apiKey` liefert nichts | `sed -n 's/^RADIANCE_API_KEY=//p' /opt/radiance/config/radiance.env` von Hand ausführen, Rechte der Datei prüfen |
| `websearch` liefert nichts | JSON-Format in SearXNG nicht aktiv oder Container ohne Schreibrechte auf `/opt/searxng` | `docker logs searxng` lesen, Schritt 8.2 prüfen |

## Quellen

Stand 16.12.2026. Radiance, pi und Paperclip ändern sich wöchentlich. Die Radiance-Dateien `docs/GUIDE.md`, `docs/MULTIMODEL.md` und `docs/DOCKER.md` konnte ich nicht direkt abrufen, die Konfiguration stützt sich deshalb auf README, Modellkarten und veröffentlichte Praxis-Setups. Lies diese Dateien nach Schritt 3.4 lokal gegen.

- [Radiance auf Codeberg (README)](https://codeberg.org/StillDeadcode/radiance)
- [Radiance-Fork mit Beispielkonfiguration](https://github.com/asf0/radiance-strix-egpu)
- [Level1Techs: Radiance auf R9700, Setup-Guide](https://forum.level1techs.com/t/ultimate-2x-r9700-guide-for-qwen-3-8-27b-mxfp4-200t-s-c-1-500t-s-at-c-8/257789)
- [akougkas.io: Qwen4-35B-A3B auf einer R9700, Radiance gegen llama.cpp](https://akougkas.io/journal/2026/serving-qwen4-35b-a3b-on-a-radeon-ai-pro-r9700/)
- [doug.sh: Qwen4-35B-A3B mit Radiance in Docker](https://doug.sh/posts/qwen4-35b-a3b-r9700-benchmarks/)
- [Modellkarte StillDeadcode/qwen4-35b-a3b-iqr-v4](https://huggingface.co/StillDeadcode/qwen4-35b-a3b-iqr-v4)
- [Modellkarte StillDeadcode/qwen3.8-27b-iqr-v4](https://huggingface.co/StillDeadcode/qwen3.8-27b-iqr-v4)
- [Modellkarte Qwen/Qwen3.8-27B](https://huggingface.co/Qwen/Qwen3.8-27B)
- [Beispiel Single-Card-Konfiguration mit ttl und park](https://huggingface.co/pvelati/Qwen4-35B-A3B-Uncensored-IQR-V4)
- [ROCm-Kompatibilitätsmatrix 7.14.1](https://rocm.docs.amd.com/en/docs-7.14.1/compatibility/compatibility-matrix.html)
- [Ubuntu Discourse: amdgpu-Regression in Kernel 7.0.0-28](https://discourse.ubuntu.com/t/amdgpu-performance-regression-in-kernel-7-0-0-28-28/85237)
- [Ubuntu-Blog: ROCm in Ubuntu 26.04](https://ubuntu.com/blog/amd-rocm-on-ubuntu)
- [Docker Engine auf Ubuntu](https://docs.docker.com/engine/install/ubuntu/)
- [Node.js auf Ubuntu 26.04](https://computingforgeeks.com/how-to-install-node-js-on-ubuntu-debian/)
- [pi Quickstart](https://docs.pi.dev/latest/quickstart)
- [pi: Modelle wählen](https://docs.pi.dev/latest/models)
- [pi: Custom Models (models.json)](https://unpkg.com/@earendil-works/pi-coding-agent@0.83.0/docs/models.md)
- [Paperclip: Pi-Adapter](https://docs.paperclip.ing/reference/adapters/pi/)
- [Paperclip: Umgebungsvariablen](https://docs.paperclip.ing/reference/deploy/environment-variables/)
- [Paperclip: DEVELOPING.md](https://raw.githubusercontent.com/paperclipai/paperclip/HEAD/doc/DEVELOPING.md)
- [Paperclip PR #16148 (PAPERCLIP\_ADAPTER\_MODELS)](https://github.com/paperclipai/paperclip/pull/16148)
- [Paperclip PR #23162 (Umgebungstest mit eigenen Anbietern)](https://github.com/paperclipai/paperclip/pull/23162)
- [pi-Paket @blazer2k/pi-searxng](https://pi.dev/packages/@blazer2k/pi-searxng?name=web&page=6)
- [pi-Paket @amartinr/pi-searxng](https://pi.dev/packages/@amartinr/pi-searxng?page=18)
