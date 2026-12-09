# InfVR

**Eine schlanke Oberfläche für lokale Inferenz-Engines – alle Parameter sichtbar, ohne sie auswendig zu kennen.**

InfVR startet, überwacht und beendet eine installierte Engine wie [vLLM](https://github.com/vllm-project/vllm) und zeigt ihre Terminalausgabe – ähnlich wie LM Studio für llama.cpp, aber ohne die Engine selbst mitzubringen. Die App liest **alle** Einstellungen zur Laufzeit aus der installierten Engine, gruppiert sie, macht sie durchsuchbar und über Bedienelemente setzbar und speichert sie je Modell als Preset.

> **Stand:** in Entwicklung. Die Funktionen sind gegen eine simulierte Engine und gegen ein echtes vLLM im Container getestet, aber **noch nicht auf echter GPU-Hardware abgenommen**. Eine erste Version ist noch nicht veröffentlicht; bis dahin entstehen die Pakete mit dem Paketbau aus [docs/entwicklung.md](docs/entwicklung.md). Linux (x86_64) zuerst; macOS und Windows folgen später.

## Schnellstart

Drei Wege unter Linux (x86_64). Die Engine bringt InfVR nicht mit: Nach dem ersten Start führt die Ersteinrichtung durch Engine, Modelle und erstes Preset. Optionen, Sonderfälle, Aktualisieren und Entfernen stehen in der [Installationsanleitung](docs/installation.md), Hilfe bei Störungen in der [Fehlersuche](docs/fehlersuche.md).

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

## Funktionen

- **Alle Parameter der Engine** – zur Laufzeit ermittelt, nie fest einprogrammiert. Nach einem Engine-Update erkennt die App neue, geänderte und entfallene Parameter und zeigt die Unterschiede.
- **Modellkatalog** – Modelle auf dem Datenträger einzeln aufnehmen oder ganze Modellordner als Quelle hinterlegen; der Hugging-Face-Cache ist eingebaut. Angezeigt wird, was die Dateien hergeben (Format, Größe, Architektur, Kontextlänge, Datentyp, Quantisierung), dazu die Verwendbarkeit je Engine und eine Speicherschätzung. Presets hängen am Katalogeintrag; zieht ein Modell um, genügt es, den Pfad einmal neu zuzuweisen. Der Katalog verweist nur – er kopiert, ändert oder lädt keine Modelldateien.
- **Presets je Modell** mit Prüfung gegen das aktuelle Schema, Befehlsvorschau in Echtzeit und Rückweg vom Befehl – bei Radiance vom Text der Konfigurationsdatei – in die Bedienelemente.
- **Server überlebt die Oberfläche** – ein Hintergrunddienst besitzt den Engine-Prozess. Fenster schließen, später wieder öffnen: dieselbe Instanz mit ihrer Ausgabe. Beim Schließen fragt die App nach, ob der Server weiterlaufen soll.
- **Terminal wie im Terminal** – Farben, Fortschrittsbalken, Suche; der Verlauf ist begrenzt, damit lange Sitzungen den Arbeitsspeicher nicht füllen.
- **GPU-Telemetrie** (AMD über sysfs, NVIDIA über `nvidia-smi`) und **Abschätzung des GPU-Speicherbedarfs** vor dem Start: Gewichte, KV-Cache und Grundbedarf, eingeordnet als unkritisch, knapp oder voraussichtlich zu groß.
- **Engines beziehen und aktualisieren** nach anpassbaren Rezepten – mit Ausgabe wie im Terminal, abbrechbar; scheitert eine Aktualisierung, bleibt die bisherige Installation nutzbar. Nach Updates sucht die App auf Knopfdruck, selbsttätig nur nach einmaliger Zustimmung; installiert wird nur auf ausdrückliche Aktion. Die vorherige Version bleibt vorgehalten, ein Klick geht zu ihr zurück; wo das Rezept es vorsieht, lässt sich eine bestimmte Version beziehen.
- **Systemprüfung** – zeigt in der Oberfläche und als Befehl, ob GPU, Engines, Voraussetzungen, Verzeichnisse, Ports und Schlüsselbund betriebsbereit sind, und nennt bei einem Mangel die Abhilfe.
- **Modell-Endpunkt mit Modellwechsel auf Anfrage** – auf Wunsch eine feste Adresse (`http://127.0.0.1:8788/v1`) für alle Modelle: Fragt ein Client ein anderes Modell an, beendet die App den laufenden Server und startet das Standard-Preset des angefragten Modells. Anfragen und Antworten gehen unverändert durch; es ist immer höchstens ein Modell geladen. In der Vorgabe aus und nur am eigenen Rechner erreichbar.
- **Smoke-Test** mit einem einzelnen Prompt: Zeit bis zum ersten Token, Zeit je Token, Tokens pro Sekunde.
- **Geheimnisse im Schlüsselbund des Betriebssystems**, nie in Presets oder Exporten; Export als Shell-Skript, systemd-Dienst oder vLLM-Konfigurationsdatei.
- **Lokal und privat** – keine Telemetrie, ohne Zustimmung keine selbsttätigen Netzwerkzugriffe, kein Port, der außerhalb des eigenen Rechners erreichbar ist; in der Vorgabe gar keiner.

Bewusst **nicht** enthalten: Chat, RAG, Agenten, Modellsuche und Modell-Download.

## Unterstützte Engines

| Engine | Stand |
|---|---|
| vLLM (ab 0.34) | unterstützt; Parameter über Introspektion, ersatzweise über `--help` |
| Radiance (ab 2.0) | Adapter mit YAML-Konfigurationsdatei; Bezug vorgebaut (aus dem veröffentlichten Image) oder aus dem Quellcode für die GPU-Familie. Geprüft mit 2.7.0 ohne GPU; auf Zielhardware noch nicht abgenommen |

Unterschiedliche Rechen-Backends (CUDA, ROCm, CPU) werden als getrennte Installationen geführt.

Die Engine kommt auf einem von zwei Wegen dazu:

- **Über die App beziehen:** Unter „Engines“ eine Variante wählen. Die App prüft die Voraussetzungen, zeigt die Schritte, wie sie ausgeführt werden, und installiert in ein eigenes Verzeichnis, das sich später vollständig entfernen lässt. Systempakete und Treiber installiert die App nie. Die Schritte stehen in einem Rezept, das sich in der App anpassen lässt.
- **Selbst installieren** und in der App über den Pfad zum Programm registrieren (z. B. `~/venvs/vllm/bin/vllm`).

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
