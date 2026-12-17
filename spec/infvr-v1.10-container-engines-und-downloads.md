# Spezifikation InfVR — v1.10: Engines im Container, Rechnerprüfung, Empfehlungsliste und Downloads (Entwurf)

- **Status:** Entwurf vom 13.12.2026. Der Auftraggeber hat am selben Tag die zugrunde liegenden Entscheidungen bestätigt und die Umsetzung freigegeben
- **Bezug:** ergänzt v1.1 (Engines beziehen, Voraussetzungen), v1.2 (Modellkatalog), v1.5 (Engines verwalten); Phase 10; Rahmen in [v1.8](infvr-v1.8-nachsteuerung.md)
- **Anlass:** Steering-Brief vom 13.12.2026, §2 bis §4 und §6 Phase 2
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md): ENG-025 bis ENG-030, START-007, CMD-009, DL-001 bis DL-009; zurückgestellt ENG-031, DL-010
- **Entscheidungen:** E-008 (Wissen in Daten), E-009 (Engines im Container), E-010 (empfohlene Downloads), E-012 (llama.cpp zurückgestellt), E-015 (ungeprüfte Angaben); aus der Umsetzung als Vorschläge E-020 (Images festhalten), E-021 (Radiance-Container zurückgestellt), E-022 (Ablage), E-023 (Vorlagen), E-024 (Kernelversion)
- **Gilt für diese Phase:** keine Ansichten (DEV-006). Angaben zu Paiton und Radiance sind am 13.12.2026 an den Anleitungen gelesen, soweit in v1.8 §6 als bestätigt geführt; alles andere ist ungeprüft.

## 1 — Überblick

```text
Empfehlungsliste ──► Download-Auftrag ──► Image bei der Container-Laufzeit / Modelldatei am Ablageort
        │                                        │                              │
        └─► Preset-Vorlage ──► Preset ◄──────────┴── Installation (Laufzeit „Container") ── Modellkatalog
                                 │
                                 ▼
                 Prüfung vor dem Start (Rechner, Geräte, Platz) ──► docker run … ──► Engine im Container
```

Die Kernlogik kennt weder Paiton noch Radiance. Sie kennt: eine Laufzeit, die Befehle ausführt; Rezepte, die sagen, wie ein Container zu starten ist; Vorlagen, aus denen Presets entstehen; eine Liste, aus der geladen wird.

## 2 — Laufzeit „Container" (ENG-025 bis ENG-028)

### 2.1 Datenmodell

Eine Installation (`EngineInstallation`) bekommt eine Laufzeit:

| Feld | Bedeutung |
|---|---|
| `runtime` | `local` (Vorgabe, wie bisher) oder `container` |
| `container.program` | Kommandozeilenprogramm der Laufzeit, Vorgabe `docker`; wählbar, etwa `podman` |
| `container.image` | Image mit Marke, etwa `stilldeadcode/radiance:latest` |
| `container.digest` | Kennung des Inhalts, festgehalten beim Bezug und nach jeder Aktualisierung |
| `container.options` | Kennung der Rezept-Variante, aus der die Startoptionen stammen |

Bestehende gespeicherte Installationen ohne das Feld sind `local`.

### 2.2 Schnittstelle zur Laufzeit

Die Kernlogik spricht mit einer Schnittstelle „Container-Laufzeit" mit den Operationen: Verfügbarkeit und Version; Image vorhanden und sein Digest; Image laden (Auftrag mit Fortschritt, §8); Container im Vordergrund starten (liefert einen Prozess wie die lokale Laufzeit); Container stoppen; Container entfernen; Container mit einer Marke auflisten; Befehl in einem kurzlebigen Container ausführen und dessen Ausgabe liefern.

Die Umsetzung für Docker ruft das Kommandozeilenprogramm auf, jedes Argument einzeln, ohne Shell:

| Operation | Aufruf |
|---|---|
| verfügbar | `docker version --format {{.Server.Version}}` |
| Image vorhanden | `docker image inspect <image>` (Ausgabe als JSON) |
| Start | `docker run --rm --pull never --name <name> --label infvr.dienst=<kennung> <Optionen> <image@digest> <Argumente>` (E-020) |
| Stopp | `docker stop -t <frist in s> <name>` |
| Entfernen | `docker rm -f <name>` |
| Reste finden | `docker ps -aq --filter label=infvr.dienst=<kennung>` |
| Schema, Version | `docker run --rm --pull never --network none <image@digest> <Schema-Befehl>` |
| Laden | `docker pull <image>` |

Die Form der Ausgaben (`version`, `image inspect`, Fortschritt von `pull`) ist an der eingesetzten Docker-Version zu belegen und in den Tests als hinterlegte Ausgabe geführt.

Für Tests gibt es ein **simuliertes Laufzeitprogramm** (zweites Programm im Paket der simulierten Engine): Es versteht dieselben Aufrufe, schreibt jeden Aufruf in eine Datei, startet für `run` die simulierte Engine als „Container", beendet sie auf `stop` und gibt für `pull` einen hinterlegten Fortschritt aus. Kein Test braucht Docker.

### 2.3 Start, Stopp, Reste

- **Name:** `infvr-engine`. Es gibt höchstens einen Server (PROC-003/AK5), also höchstens einen Container dieses Namens. Vor jedem Start entfernt der Dienst einen Container gleichen Namens.
- **Marke:** `infvr.dienst=<Kennung des Datenverzeichnisses>`, damit zwei Dienste mit getrennten Datenverzeichnissen (Entwicklung und Betrieb) einander nicht stören. Dann trägt der Name die Kennung als Anhang.
- **Start:** Der `run`-Prozess läuft im Vordergrund und ist der überwachte Prozess. Seine Ausgabe ist die Terminalausgabe. Bereitschaft prüft der Adapter wie bei lokalem Start an der Adresse des Presets.
- **Stopp:** `docker stop -t <Frist>`; die Laufzeit sendet das Beenden-Signal und nach der Frist das harte Ende (PROC-002). Danach endet der `run`-Prozess; wegen `--rm` ist der Container entfernt. Bleibt er, entfernt ihn der Dienst.
- **Dienst endet unerwartet:** Der bestehende Schutz beendet den `run`-Prozess (PROC-008). Ob die Laufzeit das Signal an den Container weitergibt, ist zu belegen (E-009, „Offen"). Unabhängig davon entfernt der Dienst bei seinem nächsten Start alle Container mit seiner Marke, bevor er Befehle annimmt.
- **Adresse:** Der Port der Engine wird nur an der Adresse des Presets veröffentlicht, in der Vorgabe 127.0.0.1 (PROC-009). Eine Veröffentlichung an allen Adressen verlangt dieselbe ausdrückliche Wahl wie bei lokalem Start.

### 2.4 Startoptionen aus dem Rezept (ENG-026)

Eine Variante eines Rezepts (`[[variants]]`) kann einen Abschnitt `container` tragen. Beispiel für Paiton, gebildet nach dem Startskript des Anbieters (v1.8 §6):

```toml
[[variants]]
id = "qwen4-35b"
title = "Paiton: Qwen4-35B-A3B"
runtime = "container"
source = "ghcr.io/eliovp/paiton-vllm-plugin"
checked = "Startskript models/Qwen4-35B-A3B/run-qwen4-35b.sh, gelesen 13.12.2026"

[variants.container]
image = "ghcr.io/eliovp/paiton-vllm-plugin:{version}"
devices = ["/dev/kfd", "{render}"]
group_add = ["{gid:/dev/kfd}", "{gid:{render}}"]
ipc = "host"
container_port = 8000
volumes = ["{cache}:/models/cache"]          # beschreibbar: hierhin lädt die Engine ihre Gewichte
schema_command = ["--help"]                  # an das Startprogramm des Images; zu belegen
needs_space = [{ path = "{cache}", bytes = 45000000000, why = "Gewichte beim ersten Start" }]

[[variants.inputs]]
id = "cache"
title = "Zwischenspeicher für Gewichte"
default = "{home}/paiton-models/qwen4-35b"
```

**Platzhalter** (zusätzlich zu `{dir}`, `{version}` und den Eingaben der Variante):

| Platzhalter | Wert |
|---|---|
| `{render}` | Render-Gerät der im Preset gewählten GPU, etwa `/dev/dri/renderD128` |
| `{gid:<Pfad>}` | Gruppennummer der Gerätedatei |
| `{listen}`, `{port}` | Adresse und Port des Presets |
| `{home}` | Benutzerverzeichnis |

Werte der Platzhalter prüft die vorhandene Prüfung der Rezepte (`safe_value`); kein Wert kann ein weiteres Argument einschleusen.

**Gebildeter Befehl**, in dieser festen Reihenfolge (Solldatei je mitgeliefertem Rezept, ENG-026/AK5):

```text
docker run --rm --pull never --name infvr-engine-<kennung> --label infvr.dienst=<kennung>
  --device /dev/kfd --device /dev/dri/renderD128
  --group-add 993 --group-add 992
  --ipc host
  -p 127.0.0.1:8000:8000
  -v /home/u/paiton-models/qwen4-35b:/models/cache
  -e HF_TOKEN
  ghcr.io/eliovp/paiton-vllm-plugin:qwen4-35b-a3b-rocm10-vllm029-20261211-r2.3
  --weights 4bit --vision --prefix-cache
```

- **Einhängen von Pfaden des Presets.** Jeder Parameter, den das Schema als Pfad oder Modellangabe führt und der auf dem Rechner existiert, wird nur lesend unter demselben Pfad eingehängt (`-v /srv/modelle/x.rad:/srv/modelle/x.rad:ro`). So gelten die Werte des Presets unverändert; es wird nichts umgeschrieben. Dasselbe gilt für die erzeugte Konfigurationsdatei (ENG-012).
- **Beschreibbar** ist nur, was das Rezept unter `volumes` nennt.
- **Geheimnisse** gehen als `-e NAME` ohne Wert in den Befehl; den Wert bekommt der `run`-Prozess in seiner Umgebung. In Vorschau, Ausgabe und Protokollen erscheint er nicht (FLAG-011).
- **Vorschau** (FLAG-006) zeigt genau diesen Befehl.
- **Prüfung vor dem Start** (PROC-007): Laufzeit erreichbar, Image vorhanden, Gerätedateien vorhanden und für den Benutzer zugänglich, Platz nach `needs_space`, Voraussetzungen nach §5.
- **Warnung** bei Optionen, die den Container weit öffnen (`privileged`, Einhängen des Sockets der Laufzeit); die mitgelieferten Rezepte enthalten keine davon.

### 2.5 Schema und Version aus dem Image (ENG-027)

Der Adapter liefert wie bisher Schema-Befehl und Auswertung; die Laufzeit führt ihn aus: bei `local` als Programm, bei `container` in einem kurzlebigen Container ohne Geräte und ohne Netz. Das Schema wird unter dem Digest des Images zwischengespeichert (ENG-011). Fehlt das Image, nennt die Meldung den Bezug; geladen wird nichts von selbst.

### 2.6 Beziehen, aktualisieren, zurückgehen (ENG-028)

Der Bezug einer Container-Variante ist ein Download-Auftrag der Art `docker_pull` (§8) und trägt danach die Installation ein (Befehl `engines.install` mit einer Variante der Laufzeit `container`; die Antwort ist der Auftrag). Die Suche nach einer neueren Marke nutzt den Mechanismus `latest` der Rezepte (ENG-018). Nach einer Aktualisierung bleibt das vorige Image bei der Laufzeit liegen und ist als Vorversion wählbar (ENG-021); das Entfernen ist eine eigene Aktion. Umsetzung: `engines.upgrade { id, version? }` lädt als Auftrag (mit `version` die neue Marke, sonst dieselbe), danach stellt der Dienst auf die neue Kennung um und hält die vorige mit Version und Größe unter `container.previous`; `engines.rollback` tauscht, `engines.previous.remove` entfernt die Vorversion bei der Laufzeit (E-020).

## 3 — Paiton (ENG-029)

Geprüft am 13.12.2026 an Anleitung und Startskript des Repositories `Eliovp-BV/paiton-vllm-plugin`:

- Paiton ist ein Container-Image mit eigenem Startprogramm. Dessen Argumente: `--weights 3bit|4bit|3bit-lowrefusal|4bit-lowrefusal` (Vorgabe `3bit`), `--kv fp8|bf16`, `--max-model-len N`, `--max-num-seqs N` (Vorgabe 8), `--thinking off|on`, `--api-key KEY`, `--fast-prefill`, `--prefix-cache`, `--vision`, `--low-ram`, `--vision-max-pixels N`.
- Das Startskript bildet den `docker run`-Befehl aus §2.4 und kennt `--dry-run`.
- Die Gewichte lädt das Image beim ersten Start in den Zwischenspeicher (41,2 GB bei 3 Bit, 44,6 GB bei 4 Bit) und prüft ihre Prüfsummen; das Image hat rund 42 GB.
- Geprüfter Stand des Anbieters: eine R9700, Linux 6.17, amdgpu 7.1.3, Docker mit Zugriff auf `/dev/kfd` und `/dev/dri`.

**Einbindung.** InfVR führt das Image selbst aus (E-009), mit dem mitgelieferten Rezept `paiton`. Die Argumente des Startprogramms sind die Parameter der Engine:

1. Hauptweg: Hilfeausgabe des Startprogramms (`schema_command`), ausgewertet mit dem vorhandenen Zerleger für Hilfeausgaben. Ob das Startprogramm `--help` kennt und in welcher Form, ist am Image zu belegen (rund 42 GB; am Zielrechner).
2. Rückfall: eine Parameterliste im Rezept (`[[variants.parameters]]` mit Name, Typ, Werten, Vorgabe, Beschreibung und Stand). Die Abfrage kennzeichnet solche Parameter als „aus dem Rezept, nicht aus der Engine ermittelt".
3. Freitext-Argumente sind immer möglich (FLAG-008).

**Nachweis der Übereinstimmung** (ENG-029/AK5): Ein Test vergleicht den gebildeten Befehl mit einer hinterlegten Ausgabe von `run-qwen4-35b.sh --dry-run`; abweichen dürfen der Name, die Marke `infvr.dienst`, die Terminal-Option und die Reihenfolge gleichartiger Optionen. Die hinterlegte Ausgabe wird am Zielrechner erzeugt (E-004); bis dahin gilt die Solldatei aus dem gelesenen Skript.

**Erster Start.** Die Engine lädt selbst; der Zustand „lädt herunter" folgt PROC-010. Die Prüfung vor dem Start nennt Platzbedarf und freien Platz des Zwischenspeichers.

## 4 — Radiance im Container

Radiance ist seit Phase 6 als lokales Programm beziehbar (vorgebaut aus dem Image entpackt oder aus dem Quellcode gebaut, ENG-023). Hinzu kommt eine Variante `container` desselben Rezepts: Image `stilldeadcode/radiance`, erzeugte `radiance.yaml` nur lesend eingehängt, Start mit `--config`. Die Optionen des Containers (Geräte, Gruppen, weitere) werden aus den Compose-Dateien des Repositories (`tp1.yaml`) übernommen; diese waren am 13.12.2026 nicht lesbar und sind vor der Umsetzung zu lesen. Der Adapter (`crates/adapters/src/engines/radiance.rs`) bleibt unverändert; Schema und Prüfung der Konfiguration (`--check`) laufen im kurzlebigen Container.

Welcher Weg auf dem Zielrechner der bessere ist (lokal entpackt oder Container), entscheidet die Messung bei der Abnahme (ENG-016/AK4).

**Stand der Umsetzung:** zurückgestellt, bis die Compose-Dateien gelesen sind (E-021). Ein geladenes Image (`radiance-image`) lässt sich über `engines.register` eintragen; Adapter und Laufzeit sind dafür vorbereitet (ENG-027/AK4).

## 5 — Prüfungen des Rechners (ENG-030, START-007)

### 5.1 Prüfarten im Rezept

Eine Voraussetzung (`[[prerequisites]]`) bekommt die Felder `kind`, `severity`, `checked`, `source`. Ohne `kind` gilt wie bisher der Prüfbefehl.

| `kind` | Felder | Erfüllt, wenn |
|---|---|---|
| `command` (Vorgabe) | `check`, `minimum`, `below` | wie bisher (ENG-015) |
| `file` | `path`, `expect` (Liste erlaubter Inhalte, ohne Leerraum am Rand) | die Datei lesbar ist und ihr Inhalt in der Liste steht |
| `kernel` | `minimum`, `below`, `avoid` (Liste von Bereichen `{ minimum, below }`) | die Version im erlaubten Bereich und in keinem `avoid`-Bereich liegt; verglichen werden die führenden Zahlen (`7.0.3-12-generic` → 7.0.3) |
| `device` | `path` | die Gerätedatei existiert und für den Benutzer les- und schreibbar ist |
| `group` | `name` | der Benutzer des Dienstes der Gruppe angehört |

`severity`: `block` (Start und Bezug werden mit Meldung verweigert) oder `hint` (Meldung, nichts wird verweigert). Mit `checked = false` wird `block` wie `hint` behandelt (ENG-030/AK3). Nicht prüfbar bleibt „nicht prüfbar" und blockiert nichts (ENG-015/AK6).

```toml
[[prerequisites]]
id = "cwsr"
title = "amdgpu: Modulparameter cwsr_enable"
kind = "file"
path = "/sys/module/amdgpu/parameters/cwsr_enable"
expect = ["1", "Y"]
severity = "block"
checked = false                      # in der Anleitung von Radiance nicht belegt → wirkt als Hinweis
source = "Steering-Brief vom 13.12.2026, §3 B"
needed_for = ["start"]
variants = ["container"]

[prerequisites.hints]
default = "Modulparameter beim Laden des Treibers setzen (amdgpu.cwsr_enable=1) und neu starten; Einzelheiten in der Anleitung der Distribution."
```

`needed_for` bekommt den Wert `start` (bisher Registrieren und Bezug): Solche Voraussetzungen prüft auch die Prüfung vor dem Start. Den Abhilfetext für `cwsr_enable` gibt es erst, wenn er an einer Quelle belegt ist.

### 5.2 Tatsachen des Rechners

Die Systemprüfung (START-005) erhält weitere eingespeiste Tatsachen. Jede hat eine Umsetzung für den Rechner und eine für Tests (DEV-007/AK1).

| Tatsache | Quelle auf dem Rechner |
|---|---|
| Kernelversion | Datei `/proc/sys/kernel/osrelease`, gleich dem Feld `release` von `uname` (E-024) |
| Container-Laufzeit | §2.2 „verfügbar"; dazu Name des Betriebssystems der Laufzeit, um Docker Desktop zu erkennen (`docker info --format {{.OperatingSystem}}`) |
| Gerätedateien und Gruppen | `/dev/kfd`, `/dev/dri/renderD*`; Gruppen des Benutzers |
| Bildschirme je GPU | Einträge `/sys/class/drm/card<N>-<Anschluss>/status` mit Inhalt `connected`; am Zielrechner zu belegen |
| Modulparameter | Dateien unter `/sys/module/<Modul>/parameters/`, soweit ein Rezept sie nennt |
| freier Platz | je Verzeichnis: Ablageort der Downloads, Datenverzeichnis, Ablage der Laufzeit (`docker info --format {{.DockerRootDir}}`) |
| Dienst läuft im Container | wie bisher (START-005/AK2) |

Die Ausgabe der Systemprüfung enthält Kernelversion, die Modulparameter der Rezepte und die Bildschirme je GPU als kopierbaren Text; das ersetzt die drei Befehle aus E-004. Läuft der Dienst selbst im Container, nennt sie, dass Engine-Container dort nicht gestartet werden, und verweist auf den Server-Modus ohne Container.

## 6 — Preset-Vorlagen (CMD-009)

Eine Vorlage ist eine TOML-Datei, mitgeliefert bei den Rezepten (`crates/adapters/assets/vorlagen/`), eigene im Datenverzeichnis unter `vorlagen/`.

```toml
id = "radiance-qwen4-iq4r"
title = "Qwen4-35B-A3B IQ4R v4 mit Radiance"
engine = "radiance"                  # Art der Engine (Adapter)
entry = "radiance-qwen4-iq4r-v4"     # Eintrag der Empfehlungsliste, dessen Datei das Modell ist
guard = "qwen4-denken"               # Regelsatz der Leitplanken; wird eingetragen, aber nicht angewandt
default_target = true                # wahlweise: Preset wird Ziel von local-default, solange keins gewählt ist (CMD-009/AK9, E-030)
checked = false
source = "Steering-Brief vom 13.12.2026, §3 B"
provisional = ["max-num-seqs", "max-model-len"]

[values]                             # Schlüssel wie im Schema der installierten Engine
model = "{model_path}"
max-model-len = 131072
num-speculative-tokens = 3
ngram-placement = "disk"
checkpoint-slots = 0
tp = 1

[[variants]]
when = "display_on_gpu"              # an der gewählten GPU hängt ein Bildschirm
values = { max-num-seqs = 4 }

[[variants]]
when = "gpu_headless"
values = { max-num-seqs = 8 }
```

- **Anlegen.** Der Benutzer wählt Vorlage und Installation; das Modell kommt aus dem Katalogeintrag der geladenen Datei (`{model_path}`). Das System bildet die Werte, wählt nach den Tatsachen des Rechners die passende Fassung und prüft alles gegen das Schema der Installation (FLAG-009). Unbekannte Schlüssel und unzulässige Werte werden am Preset gekennzeichnet, nicht verworfen.
- **Zuordnung im Schema.** Wo die Engine Parameter je Modell in wiederholbaren Abschnitten führt (ENG-013), gelten die Werte für den Abschnitt des Modells; der Adapter ordnet zu.
- **Bedingungen** (`when`): `display_on_gpu`, `gpu_headless`. Das Ergebnis nennt, welche Tatsache den Ausschlag gab. Ist die Tatsache nicht ermittelbar, gilt die Fassung ohne Bedingung und die betroffenen Werte bleiben ungesetzt.
- **Vorläufig.** Werte unter `provisional` trägt das Preset mit dem Vermerk „vorläufig", bis der Benutzer sie bestätigt oder ändert (DEV-007/AK2).
- **Regelsatz.** Der unter `guard` genannte Regelsatz wird am Preset eingetragen, bleibt aber abgeschaltet; die unveränderte Durchleitung ist die Vorgabe (GW-018/AK1).
- **Danach** ist das Preset ein gewöhnliches Preset. Änderungen an der Vorlage wirken nicht darauf.
- **Zweck und weitere Fassungen** (seit 17.12.2026, E-041). `purpose` sagt in einem Satz, wofür die Werte gedacht sind. `[[alternatives]]` mit `id`, `title`, `purpose`, wahlweise `model_name`, und `values` ergibt je eine weitere Vorlage `<id>-<id der Fassung>`: alles wie die Vorlage, nur die genannten Werte gehen vor, auch denen aus `variants`.
- **Ohne `entry`** gilt eine Vorlage für jedes Modell, das die Engine lesen kann.
- **Standard-Templates** (CMD-010): Aus Vorlage, Installation und Modell bildet der Dienst bei jeder Abfrage unveränderliche Presets; `presets.list` liefert sie unter `standards`.
- **Solldateien.** Für jede mitgelieferte Vorlage vergleicht ein Test die erzeugte Konfigurationsdatei oder den erzeugten Befehl mit einer hinterlegten Datei, gegen das hinterlegte Schema der Engine (für Radiance die Hilfeausgabe 2.7.0).

Mitgeliefert in Phase 10, alle `checked = false`: je eine Vorlage für die drei Radiance-Dateien der Empfehlungsliste und zwei für Paiton (`--weights 4bit` mit 262 144 Token Kontext; `--weights 3bit` mit 499 712). Der Wert `fp16` aus dem Brief für `kv-cache-dtype` wird nicht übernommen (v1.8 §6). Auf dem Zielrechner hängen die Bildschirme an der GPU (E-004); dort greift die Fassung `display_on_gpu`.

## 7 — Empfehlungsliste (DL-001, DL-002, DL-009)

Eine TOML-Datei, mitgeliefert als `crates/adapters/assets/empfehlungen.toml`, eigene Fassung im Datenverzeichnis; die eigene geht vor, die Vorlage ist wiederherstellbar.

```toml
version = 1

# Befehle der Werkzeuge je Art; jedes Argument einzeln, kein Shell-Aufruf
[actions.docker_pull]
tool = "container"                   # das Programm der Container-Laufzeit
run = ["pull", "{image}"]

[actions.hf_download]
tool = "hf"
run = ["download", "{repo}", "{file}", "--local-dir", "{target}"]
secret_env = { HF_TOKEN = "huggingface" }     # Name im Schlüsselbund (MDL-002); wahlweise

[actions.git_clone]
tool = "git"
run = ["clone", "--depth", "1", "{url}", "{target}"]

[[entries]]
id = "radiance-qwen4-iq4r-v4"
group = "B"
title = "Qwen4-35B-A3B IQ4R v4 (Radiance)"
action = "hf_download"
repo = "StillDeadcode/qwen4-35b-a3b-iqr-v4"
file = "qwen4-35b-a3b-iq4r-v4-df2.rad"
source_url = "https://huggingface.co/StillDeadcode/qwen4-35b-a3b-iqr-v4"
engine = "radiance"
tier = "empfohlen"
disk_bytes = 40520000000
vram_mib = 22016
why = "Vorgabe des Briefs für die R9700: kleinster Speicherbedarf der drei Fassungen."
checked = []                         # Felder, die an der Quelle belegt sind
```

Pflicht je Eintrag: `id`, `group`, `title`, `action`, `source_url`, `engine`, `why` und die Felder der Art (`image` | `repo` und `file` | `url`); für alle Arten außer `manual_only` auch `disk_bytes`. Die Form des Befehls von `hf` ist an der installierten Version zu belegen.

**Mitgelieferte Einträge.** Angaben aus dem Brief; „belegt" nach v1.8 §6.

| `id` | Gruppe | Art | Was | Größe | GPU-Speicher | Belegt |
|---|---|---|---|---|---|---|
| `paiton-image-qwen4` | A | `docker_pull` | `ghcr.io/eliovp/paiton-vllm-plugin:qwen4-35b-a3b-rocm10-vllm029-20261211-r2.3` | rund 42 GB | – | Image, Marke, Größe |
| `paiton-repository` | A | `manual_only` | `https://github.com/Eliovp-BV/paiton-vllm-plugin` (Startskripte, Anleitung) | – | – | Adresse |
| `radiance-image` | B | `docker_pull` | `stilldeadcode/radiance:latest` | rund 410 MB | – | Image |
| `radiance-qwen4-iq4r-v4` | B | `hf_download` | `StillDeadcode/qwen4-35b-a3b-iqr-v4`, `qwen4-35b-a3b-iq4r-v4-df2.rad` | 40,52 GB | rund 21,5 GiB | – |
| `radiance-qwen4-iq4r-l-v4` | B | `hf_download` | dasselbe Repository, `qwen4-35b-a3b-iq4r-l-v4-df2.rad` | 41,77 GB | rund 22,7 GiB | – |
| `radiance-qwen4-iq5r-s-v4` | B | `hf_download` | dasselbe Repository, `qwen4-35b-a3b-iq5r-s-v4-df2.rad` | 43,02 GB | rund 24,0 GiB | – |
| `radiance-qwen4-iq4r-rkcth` | B | `hf_download` | `rkcth/Qwen4-35B-A3B-Radiance-IQ4R-v4`, `qwen4-35b-a3b-iq4r-v4-df2.rad` | rund 40,5 GB | rund 21,5 GiB | – |

Abweichungen vom Brief: Die Gewichte von Paiton sind kein Eintrag, weil das Image sie selbst lädt (§3). Das Repository von Paiton ist nur ein Verweis, weil InfVR das Image selbst startet. Einträge für llama-swap und llama.cpp fehlen (E-006, E-012). Weitere Angaben des Briefs zu den Einträgen (Abweichungsmaße, Trefferquoten) stehen in `why` und gelten als ungeprüft.

**Zustand je Eintrag** (DL-002), ermittelt ohne Netz:

| Zustand | Schnittstelle | Bedingung |
|---|---|---|
| nicht vorhanden | `not_installed` | nichts am Ziel |
| lädt | `downloading` | ein Auftrag für den Eintrag läuft oder wartet |
| unvollständig | `partial` | ein Auftrag wurde abgebrochen oder ist gescheitert und Teile liegen vor |
| vorhanden | `installed` | Datei liegt am Ablageort und kein unvollständiger Auftrag ist vermerkt; Image ist bei der Laufzeit vorhanden; Verzeichnis des Repositories existiert |
| Fehler | `error` | der letzte Auftrag ist gescheitert; mit Grund |

Welche Einträge unvollständig sind, vermerkt der Dienst in einer Datei im Datenverzeichnis; so überlebt der Zustand einen Neustart. Die Abfrage liefert je Eintrag zusätzlich den lokalen Pfad und den freien Platz des Ziels.

## 8 — Downloads (DL-003 bis DL-008)

### 8.1 Auftrag

| Feld | Bedeutung |
|---|---|
| `id` | Kennung des Auftrags |
| `entry` | Eintrag der Empfehlungsliste |
| `state` | `queued`, `running`, `done`, `failed`, `cancelled` |
| `bytes_done`, `bytes_total` | für Dateien und Repositories; `bytes_total` aus `disk_bytes` |
| `layers_done`, `layers_total` | für Images |
| `speed_bps`, `eta_s` | gleitendes Mittel über 10 s; `eta_s` leer, wenn unbekannt |
| `message` | letzter Fehler oder letzte Zeile des Werkzeugs |

Höchstens ein Auftrag läuft; weitere warten in der Reihenfolge ihres Eingangs. Aufträge gehören dem Dienst und laufen weiter, wenn keine Oberfläche verbunden ist. Ein laufender Engine-Server bleibt unberührt.

### 8.2 Ablauf

1. **Rückfrage** (in dieser Phase: der Befehl verlangt `confirm: true` und liefert sonst Quelle, Größe und Ziel zurück), DIST-005/AK5.
2. **Werkzeug vorhanden?** Sonst Fehler mit Installationshinweis nach dem Muster der Voraussetzungen (ENG-015). Für `hf`: Hinweis auf die Kommandozeile von Hugging Face; InfVR installiert sie nicht.
3. **Platz** (DL-004): freier Platz des Ziels ≥ `disk_bytes` − schon vorhandene Teile + Reserve (Vorgabe 10 GB, Einstellung `download_reserve_gb`). Für Images das Verzeichnis der Laufzeit; ist es nicht ermittelbar, ein Hinweis statt einer Sperre. Geprüft wird beim Beginn des Auftrags.
4. **Start** des Werkzeugs als Kindprozess des Dienstes in eigener Prozessgruppe, Ausgabe in einen begrenzten Zwischenspeicher (die letzten 200 Zeilen, RES-001). Zugangstoken aus dem Schlüsselbund in die Umgebung des Werkzeugs (DL-008/AK2).
5. **Fortschritt** (DL-005), höchstens ein Ereignis `download` je Sekunde:
   - Dateien und Repositories: Summe der Dateigrößen unter dem Ziel des Eintrags, einschließlich Teildateien des Werkzeugs, gegen `bytes_total`. Unabhängig von der Ausgabe des Werkzeugs.
   - Images: aus den Zeilen der Laufzeit je Schicht (abgeschlossen gegen alle). Ist die Ausgabe nicht lesbar, bleibt der Fortschritt unbestimmt.
6. **Ende:** Erfolg bei Rückgabewert 0 → `done`; für Images wird der Digest festgehalten. Sonst `failed` mit den letzten Zeilen; kein selbsttätiger Wiederholversuch.
7. **Abbruch** (DL-006): Beenden-Signal an die Prozessgruppe, nach 10 s das harte Ende → `cancelled`, Zustand des Eintrags „unvollständig". Ein neuer Auftrag setzt fort, wo das Werkzeug das kann. Teile entfernt nur die eigene Aktion `download_remove_partial`, die den frei werdenden Platz nennt.
8. **Ende des Dienstes:** Der laufende Auftrag endet mit dem Dienst (kein verwaistes Werkzeug); danach ist der Eintrag „unvollständig".

### 8.3 Ablage (DL-007)

- Einstellung `download_dir`, Vorgabe `<Datenverzeichnis>/modelle`; Reserve beim Platz `download_reserve_gb`, Vorgabe 10 (E-022).
- Eigene Fassung der Liste `<Datenverzeichnis>/empfehlungen.toml`, Vermerke je Eintrag `<Datenverzeichnis>/downloads.json`, eigene Vorlagen `<Datenverzeichnis>/vorlagen/*.toml` (E-022).
- Modelle: `<download_dir>/<Herausgeber>/<Repository>/<Datei>`; Repositories: `<download_dir>/_quellen/<Name>`; Images liegen bei der Laufzeit.
- `download_dir` ist von selbst eine Quelle des Modellkatalogs (MDL-004). Ein geladenes Modell erscheint dort mit dem Verweis auf seinen Eintrag; danach bietet der Dienst die zugehörige Vorlage an (§6).
- Innerhalb von `download_dir` schreibt und löscht der Dienst nur, was er selbst geladen hat; für alle anderen Orte gilt weiter der nur lesende Zugriff (MDL-015). Ein geladenes Modell löscht nur eine eigene Aktion mit Rückfrage, und nicht, solange das laufende Preset es nutzt.

### 8.4 Befehle und Ereignisse

Befehle in Punktschreibweise wie die vorhandenen (E-017):

| Befehl | Wirkung | `infvr-ctl` |
|---|---|---|
| `recommendations.list` | Liste mit Zustand, Pfad, freiem Platz, Vermerken | `infvr-ctl empfehlungen` |
| `downloads.start { entry, confirm }` | ohne `confirm` nur Quelle, Größe, Ziel und Befehl; mit `confirm` Auftrag anlegen | `infvr-ctl laden <eintrag> [--ja]` |
| `downloads.cancel { id }` | abbrechen | `infvr-ctl laden --abbrechen <auftrag>` |
| `downloads.remove_partial { entry }`, `downloads.delete { entry, confirm }` | Teile entfernen; geladenes Modell löschen (ohne `confirm` nur Pfad und Größe) | `infvr-ctl call …` |
| `downloads.list` | Aufträge mit Fortschritt und letzten Zeilen | `infvr-ctl laden --stand` |
| `recommendations.get`, `recommendations.save { text }`, `recommendations.reset` | Liste lesen, als eigene Fassung speichern (mit Prüfung), zurücksetzen (DL-009) | `infvr-ctl call …` |
| `templates.list`, `templates.preset { template, installation, entry?, card?, name? }` | Vorlagen; Preset anlegen (§6) | `infvr-ctl vorlagen`, `infvr-ctl vorlage <vorlage> --installation <id> [--eintrag …] [--karte cardN] [--name …]` |

Ereignisse `download` gehen über den bestehenden Ereigniskanal.

## 9 — Tests

Alle ohne Docker, ohne Netz, ohne GPU.

| Requirement | Kern der Tests |
|---|---|
| ENG-025 | Start, Bereitschaft, Ausgabe, Stopp gegen das simulierte Laufzeitprogramm; aufgezeichnete Aufrufe; Reste eines früheren Laufs werden entfernt; nie zwei Container |
| ENG-026 | Solldateien für die Befehle der mitgelieferten Rezepte; Einhängen der Pfade; Geheimnis nur als Name; Platzhalter mit unzulässigem Wert; fehlende Gerätedatei |
| ENG-027 | Schema aus dem kurzlebigen Container; Zwischenspeicher je Digest; fehlendes Image |
| ENG-029 | Vergleich mit der hinterlegten Ausgabe von `--dry-run`; Rückfall auf die Parameterliste mit Kennzeichnung |
| ENG-030, START-007 | je Prüfart erfüllt, verletzt, nicht prüfbar; `checked = false` blockiert nie; Zerlegen von Kernelversionen; hinterlegte sysfs-Bäume mit und ohne Bildschirm |
| CMD-009 | Solldateien je Vorlage; Wahl der Fassung; unbekannter Schlüssel wird gekennzeichnet |
| DL-001, DL-009 | gültige und fehlerhafte Listen; eigene Fassung vor Vorlage |
| DL-002 bis DL-008 | Zustände aus einem hinterlegten Verzeichnisbaum; Auftrag gegen simulierte Werkzeuge (schreibt langsam eine Datei; gibt Schichtzeilen aus; scheitert; hängt); Platzprüfung mit eingespeistem freien Platz; Abbruch beendet die Prozessgruppe; Token erscheint in keiner Ausgabe; Reihenfolge wartender Aufträge |

## 10 — Offene Punkte

1. Startprogramm von Paiton: Hilfeausgabe und deren Form (§3). Bis dahin gilt die Parameterliste des Rezepts (ENG-029/AK3; Lücke für AK2 in `tools/ak-luecken.txt`).
2. Optionen des Radiance-Containers aus den Compose-Dateien (§4; E-021).
3. Verhalten der Laufzeit beim Signal an den `run`-Prozess (§2.3).
4. Form der Fortschrittszeilen von `docker pull` ohne Terminal und Befehlsform von `hf download` (§7, §8).
5. Größen, Dateinamen und Speicherbedarf der Radiance-Modelle (§7).
6. Erkennung der Bildschirme über sysfs auf der R9700 (§5.2).
7. `cwsr_enable` und der Kernelhinweis für Paiton (§5.1, v1.8 §6). Der Kernelhinweis steht als ungeprüfter Hinweis im Rezept von Paiton; `cwsr_enable` gehört zur zurückgestellten Container-Variante von Radiance.

## 11 — llama.cpp (ENG-031) und geteilte Downloads (DL-010)

llama.cpp war nach E-012 zurückgestellt und ist seit dem 17.12.2026 Teil der Phase 13 (E-040); beschrieben in [Spec v1.12](infvr-v1.12-umbau-auf-den-hauptzweck.md) §8. Einträge der Gruppe C in der Empfehlungsliste und die Verknüpfung der zweiten Teildatei (DL-010) bleiben zurückgestellt.
