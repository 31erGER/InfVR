# vllm-deck

**Eine schlanke Desktop-Oberfläche für lokale Inferenz-Engines – alle Parameter sichtbar, ohne sie auswendig zu kennen.**

vllm-deck startet, überwacht und beendet eine installierte Engine wie [vLLM](https://github.com/vllm-project/vllm) und zeigt ihre Terminalausgabe – ähnlich wie LM Studio für llama.cpp, aber ohne die Engine selbst mitzubringen. Der Mehrwert liegt in der Parameter-Oberfläche: Die App liest **alle** Einstellungen zur Laufzeit aus der installierten Engine, gruppiert sie, macht sie durchsuchbar und über Bedienelemente setzbar und speichert sie je Modell als Preset.

> **Stand:** in Entwicklung (Phase 3 von 4). Kernfunktionen sind fertig und getestet – gegen eine simulierte Engine und gegen ein echtes vLLM im Container, aber **noch nicht auf echter GPU-Hardware abgenommen**. Linux zuerst; macOS und Windows folgen später.

## Funktionen

- **Alle Parameter der Engine** – zur Laufzeit ermittelt, nie fest einprogrammiert. Nach einem Engine-Update erkennt die App neue, geänderte und entfallene Parameter und zeigt die Unterschiede.
- **Modellkatalog** – Modelle auf dem Datenträger einzeln aufnehmen oder ganze Modellordner als Quelle hinterlegen; der Hugging-Face-Cache ist eingebaut. Angezeigt wird, was die Dateien hergeben (Format, Größe, Architektur, Kontextlänge, Datentyp, Quantisierung), dazu die Verwendbarkeit je Engine und eine Speicherschätzung. Presets hängen am Katalogeintrag; zieht ein Modell um, genügt es, den Pfad einmal neu zuzuweisen. Der Katalog verweist nur – er kopiert, ändert oder lädt keine Modelldateien.
- **Presets je Modell** mit Prüfung gegen das aktuelle Schema, Befehlsvorschau in Echtzeit und Rückweg vom Befehl in die Bedienelemente.
- **Server überlebt die Oberfläche** – ein Hintergrunddienst besitzt den Engine-Prozess. Fenster schließen, später wieder öffnen: dieselbe Instanz mit ihrer Ausgabe. Beim Schließen fragt die App nach, ob der Server weiterlaufen soll.
- **Terminal wie im Terminal** – Farben, Fortschrittsbalken, Suche; der Verlauf ist begrenzt, damit lange Sitzungen den Arbeitsspeicher nicht füllen.
- **GPU-Telemetrie** (AMD über sysfs, NVIDIA über `nvidia-smi`) und **Abschätzung des GPU-Speicherbedarfs** vor dem Start: Gewichte, KV-Cache und Grundbedarf, eingeordnet als unkritisch, knapp oder voraussichtlich zu groß.
- **Engines beziehen und aktualisieren** nach anpassbaren Rezepten – mit Ausgabe wie im Terminal, abbrechbar; scheitert eine Aktualisierung, bleibt die bisherige Installation nutzbar.
- **Smoke-Test** mit einem einzelnen Prompt: Zeit bis zum ersten Token, Zeit je Token, Tokens pro Sekunde.
- **Geheimnisse im Schlüsselbund des Betriebssystems**, nie in Presets oder Exporten; Export als Shell-Skript, systemd-Dienst oder vLLM-Konfigurationsdatei.
- **Lokal und privat** – keine Telemetrie, keine selbsttätigen Netzwerkzugriffe, kein offener Netzwerkport.

Bewusst **nicht** enthalten: Chat, RAG, Agenten, Modellsuche und Modell-Download.

## Unterstützte Engines

| Engine | Stand |
|---|---|
| vLLM (ab 0.34) | unterstützt; Parameter über Introspektion, ersatzweise über `--help` |
| Radiance (ab 2.0) | geplant (Adapter mit YAML-Konfigurationsdatei) |

Unterschiedliche Rechen-Backends (CUDA, ROCm, CPU) werden als getrennte Installationen geführt.

## Installation

Pakete für Linux (x86_64) entstehen mit dem Paketbau (siehe unten):

- **`.deb`** für Debian 13 und Ubuntu 24.04 oder neuer – nutzt die WebKitGTK-Bibliothek des Systems.
- **AppImage** – läuft ohne Installation auf einer Desktop-Installation mit GTK 3.

Die Engine bringt die App nicht mit. Zwei Wege:

- **Über die App beziehen:** Unter „Engines“ eine Variante wählen (vLLM für CUDA, ROCm oder nur CPU). Die App prüft die Voraussetzungen, zeigt die Schritte, wie sie ausgeführt werden, und installiert in ein eigenes Verzeichnis, das sich später vollständig entfernen lässt. Voraussetzung ist [uv](https://docs.astral.sh/uv/); Systempakete und Treiber installiert die App nie. Die Schritte stehen in einem Rezept, das du in der App anpassen kannst.
- **Selbst installieren** und in der App über den Pfad zum Programm registrieren (z. B. `~/venvs/vllm/bin/vllm`).

## Aufbau

```
Oberfläche (Svelte, System-Web-Ansicht über Tauri v2)
        │  lokaler Unix-Socket, nur für den eigenen Benutzer
Hintergrunddienst (Rust) ── besitzt Engine-Prozess, Pseudo-Terminal, Ausgabepuffer
        │
Adapter je Engine ── Erkennung, Schema-Ermittlung, Befehlsbau
```

| Paket | Inhalt |
|---|---|
| `crates/core` | reine Kernlogik ohne Betriebssystem-Abhängigkeit: Schema, Presets, Befehlsbau, Zustandsmaschine, VRAM-Schätzung |
| `crates/adapters` | Engine-Adapter, Prozesse im Pseudo-Terminal, Ablagen, Telemetrie |
| `crates/daemon` | Hintergrunddienst und gemeinsame Anwendungslogik |
| `crates/dev-server` | dieselbe Logik über HTTP/WebSocket für den Entwicklungsmodus |
| `crates/app-tauri` | Desktop-Hülle: dünner Client des Dienstes |
| `crates/mock-engine` | simulierte Engine für Tests ohne GPU |
| `frontend` | Oberfläche (Svelte 5, TypeScript) |

## Entwicklung

Gebraucht werden **Docker** und **PowerShell 7** (`pwsh`); für die Oberfläche zusätzlich **Node.js**. Rust ist auf dem Rechner nicht nötig – gebaut und getestet wird im Container, auch von Windows aus.

```sh
# Gesamtprüfung: Formatierung, Clippy, Build, alle Tests, Abdeckung der Akzeptanzkriterien
pwsh tools/test-container.ps1

# Einzelner Befehl im Container
pwsh tools/test-container.ps1 cargo test -p deck-core

# Tests gegen ein echtes vLLM (ohne GPU)
pwsh tools/test-vllm.ps1

# Echter Bezug von vLLM nach der mitgelieferten Vorlage (lädt aus dem Netz)
pwsh tools/test-vllm.ps1 bezug

# Desktop-Pakete bauen und Ende zu Ende prüfen (Ergebnis in dist/)
pwsh tools/package.ps1
```

**Entwicklungsmodus:** Der Dienst läuft im Container, die Oberfläche in einem beliebigen Browser.

```sh
pwsh tools/dev-server.ps1          # Dienst auf 127.0.0.1:8787, mit simulierter GPU
pwsh tools/dev-server.ps1 -Modelle /daten/modelle   # Modellordner nur lesend unter /modelle/<name> einhängen
cd frontend && npm install && npm run dev
# dann http://127.0.0.1:5173 öffnen; die simulierte Engine liegt unter /work/target/debug/mock-engine
# Der Hugging-Face-Cache des Rechners (~/.cache/huggingface) wird, falls vorhanden, nur lesend eingehängt.
```

### Vorgehen

Das Projekt ist **spec-getrieben und testgetrieben**:

- Maßgeblich sind die Requirements in [`req/18-zielprodukt-engine-launcher.md`](req/18-zielprodukt-engine-launcher.md), jedes mit Akzeptanzkriterien und Phase. Die Architektur steht in [`spec/`](spec/), die Oberflächenentwürfe in [`design/`](design/).
- Jeder Test trägt die Kennung seines Akzeptanzkriteriums (z. B. `PROC-013/AK2`); `tools/check-ak.ps1` prüft, dass jedes Kriterium der umgesetzten Phasen einen Test hat oder als Lücke begründet ist.
- Die Schnittstellentypen der Oberfläche werden aus den Rust-Typen erzeugt (`frontend/src/lib/generated`, nie von Hand ändern).

Projektdokumente sind auf Deutsch.

## Lizenz

MIT oder Apache-2.0, nach Wahl (laut `Cargo.toml`).
