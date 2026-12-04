# Software Requirements & Architecture Specification: vLLM / Radiance Control Plane (Arbeitstitel: `vllm-deck`)

- **Status:** Draft v1.0 (MVP Linux-First)
- **Entwicklungsmethodik:** Spec-Driven Development (SDD) & Test-Driven Development (TDD)
- **Primäre Zielplattform (MVP):** Linux (x86_64) – Distribution als `.deb` und `AppImage`
- **Ziel-Engines (MVP):** `vLLM` (Upstream) & `Radiance` (AMD/ROCm vLLM-Derivat, u. a. Radeon AI PRO R9700)
- **Lizenz / Betrieb:** Local-First, Privacy-First, keine Telemetrie, kein Cloud-Zwang

---

## 1. Projektvision, Ziele & explizite Nicht-Ziele

### 1.1 Vision
Eine schlanke, native Desktop-Anwendung zur Steuerung von lokalen Inferenz-Engines (`vLLM`, `Radiance`), vergleichbar mit dem Bedienkomfort von LM Studio für `llama.cpp`, jedoch konsequent **lose gekoppelt**. Die Anwendung kapselt keine eigene Engine-Version, sondern inspiziert lokal installierte Engines dynamisch zur Laufzeit, macht deren CLI-Parameter strukturiert und durchsuchbar bedienbar, verwaltet Presets und übernimmt das robuste Prozess-, PTY- und VRAM-Management.

### 1.2 Kernziele (MVP)
1. **Null Engine-Lock-in:** Updates von `vLLM` oder `Radiance` erfordern keinen Patch des Wrappers. Neue oder geänderte Flags werden automatisch erkannt.
2. **Parameter-Beherrschung als Kernfeature:** Über 100 komplexe Engine-Flags werden gruppiert, priorisiert, durchsuchbar und validierbar dargestellt – inklusive bidirektionalem Live-Sync mit der Shell-Kommandozeile.
3. **Native Performance ohne Electron-Bloat:** Kompilierte Backend-Logik, minimaler RAM-Overhead, keine gebündelte Chromium-Runtime.
4. **Sauberes Linux-Prozess- & GPU-Handling:** Keine verwaisten GPU-Worker (VRAM-Leaks), echtes PTY-Log-Streaming, AMD-ROCm- und NVIDIA-Telemetrie.
5. **100 % TDD-fähig ohne GPU:** Vollständige Testbarkeit der gesamten Domänen- und Prozesslogik in CI via Mock-Engine-Binary.

### 1.3 Explizite Nicht-Ziele (Out of Scope)
- **Kein Chat-Frontend:** Kein Multi-Turn-Chat, kein Markdown/LaTeX-Chat-Renderer, kein RAG, keine Agenten-Oberfläche. (Ausnahme: eine minimalistische Ein-Prompt-Smoke-Test-Konsole zur Verifikation laufender Server.)
- **Kein Vulkan-Support / kein `llama.cpp` im MVP:** Fokus liegt strikt auf vLLM-kompatiblen Engines (`vLLM`, `Radiance`).
- **Kein Python-Environment-Installer:** Die App installiert weder CUDA, ROCm noch Python-Pakete. Sie greift auf vorhandene Installationen (`venv`, `uv`, `conda`, System-Pfad) zu.
- **Keine Multi-Node-Cluster-Orchestrierung:** Fokus ist ein lokaler Host (Remote-SSH/Docker folgen nach dem MVP).

---

## 2. Systemarchitektur & Techstack

### 2.1 Techstack-Entscheidung
- **Core & Backend:** **Rust** (Edition 2024, `tokio` Async Runtime).
  - *Begründung:* Speichersicherheit ohne GC-Pausen, deterministische Typisierung für State-Machines/ASTs, exzellentes Linux-System-Ökosystem (`portable-pty`, `nix`, `sysinfo`, `keyring`), direkte Integration in Tauri v2.
- **App-Shell & Packaging:** **Tauri v2** (nutzt unter Linux System-WebKitGTK, erzeugt native `.deb`- und `AppImage`-Bundles).
- **Frontend:** Schlankes Web-Frontend (TypeScript + **Svelte 5** oder **SolidJS** + Tailwind CSS) ohne schwere Laufzeit-Frameworks; strikt typisierte Kommunikation über generierte Contracts (`ts-rs` oder `specta`).
- **Persistenz:** Lokales **SQLite** (via `sqlx` oder `rusqlite`) für Schema-Caches und Preset-Metadaten + lesbare **TOML/JSON-Dateien** unter `$XDG_CONFIG_HOME/vllm-deck/` für Presets (Git-freundlich).

### 2.2 Hexagonale Architektur (Ports & Adapters)
Die Codebase ist als Rust-Workspace in strikt getrennte Crates aufgeteilt, um schnelles, isoliertes TDD zu erzwingen:

```text
workspace/
├── crates/
│   ├── core/              # Reine Domänenlogik (0 OS-/IO-Abhängigkeiten!)
│   │                      # - FlagSchema, Categorizer, Overlay-Merger
│   │                      # - Bidirectional CLI Parser & Builder (POSIX shlex)
│   │                      # - Preset Validator & Schema-Diff Engine
│   │                      # - Server State Machine (reine Transition-Funktion)
│   │                      # - VRAM & KV-Cache Estimator
│   ├── adapters/          # I/O-Implementierungen der Core-Traits (Ports)
│   │   ├── engine/        # VllmAdapter, RadianceAdapter, PythonIntrospector
│   │   ├── runtime/       # LocalPtyDriver (MVP), [Post-MVP: Docker, SSH, WSL2]
│   │   ├── telemetry/     # AmdSysfs/AmdSmiProvider, NvmlProvider, MockTelemetry
│   │   ├── storage/       # SqliteCache, TomlPresetStore, OsKeyring, HfCacheScanner
│   │   └── smoke_test/    # Minimaler OpenAI-HTTP-Client (/health, /v1/chat/completions)
│   ├── dev-server/        # Eigenständiger HTTP/WS-Server (Axum) für Browser-Dev
│   ├── app-tauri/         # Tauri v2 Binary (IPC-Bindings, Packaging .deb/AppImage)
│   └── mock-engine/       # Deterministische Dummy-CLI für Integrations- & E2E-Tests
└── frontend/              # UI (spricht gegen abstrahierten TransportClient)
```

### 2.3 Dual-Transport-Architektur (Browser-Dev-Server vs. Native Production)
Um im Development ein OS-unabhängiges Debugging im normalen Browser zu ermöglichen, ohne in Production offene TCP-Ports zu hinterlassen:
- **Frontend-Transport-Interface (`ApiTransport`):** Definiert `invoke(cmd, payload)` und `subscribe(event, handler)`.
- **Dev-Modus (`dev-server`):** Rust startet einen lokalen `axum`-Server (`127.0.0.1:8787`) mit JSON-RPC-Endpunkten und WebSocket-Event-Stream (für PTY-Logs, State-Changes, GPU-Telemetrie). Das Frontend läuft parallel über Vite im beliebigen Browser.
- **Production-Modus (`app-tauri`):** Frontend nutzt den `TauriIpcTransport`. Kein lokaler Netzwerk-Port wird geöffnet; sämtliche Kommunikation erfolgt prozessintern über Tauri-IPC.

---

## 3. Domänenmodell & Datenstrukturen

### 3.1 Engine-Profil (`EngineInstallation`)
```rust
pub enum EngineKind {
    Vllm,
    Radiance,
}

pub struct EngineInstallation {
    pub id: Uuid,
    pub name: String,                  // z. B. "Radiance R9700 (uv venv)"
    pub kind: EngineKind,
    pub python_executable: PathBuf,    // Pfad zum Python-Interpreter der venv
    pub entrypoint_cmd: Vec<String>,   // z. B. ["vllm", "serve"] oder ["-m", "vllm.entrypoints.openai.api_server"]
    pub detected_version: String,      // Ausgabe von --version / importlib.metadata
    pub default_env: BTreeMap<String, String>,
}
```

### 3.2 Parameter-Schema (`FlagSchema`)
```rust
pub enum FlagValueType {
    Bool,                              // --flag / --no-flag
    String,
    Integer,
    Float,
    Enum(Vec<String>),                 // argparse choices
    StringList,                        // nargs='+' oder wiederholtes Flag
    JsonObject,                        // z. B. --override-generation-config
}

pub enum FlagCategory {
    Essential,                         // Modell, Host, Port, Served-Model-Name
    MemoryAndKvCache,                  // gpu-memory-utilization, max-model-len, kv-cache-dtype
    QuantizationAndPrecision,          // dtype, quantization, load-format
    ParallelismAndHardware,            // tensor-parallel-size, pipeline-parallel-size, enforce-eager
    PerformanceAndBatching,            // max-num-seqs, enable-prefix-caching, enable-chunked-prefill
    ApiAndCapabilities,                // tool-call-parser, reasoning-parser, chat-template
    LoggingAndDebug,
    Uncategorized,                     // Neue, noch nicht im Overlay gemappte Flags
}

pub struct FlagDefinition {
    pub canonical_name: String,        // z. B. "--gpu-memory-utilization"
    pub aliases: Vec<String>,          // z. B. ["-tp"]
    pub dest: String,                  // Interner argparse-Name
    pub value_type: FlagValueType,
    pub default_value: Option<serde_json::Value>,
    pub description: String,
    pub category: FlagCategory,
    pub priority: u16,                 // Sortierreihenfolge innerhalb der Kategorie
    pub is_advanced: bool,             // Für Progressive Disclosure
    pub deprecated: bool,
}
```

### 3.3 Modell-Preset (`ServerPreset`)
```rust
pub struct ServerPreset {
    pub id: Uuid,
    pub name: String,                  // z. B. "Qwen3-32B-AWQ (R9700 32GB)"
    pub engine_id: Uuid,
    pub model_ref: String,             // HF-Repo-ID oder lokaler Pfad
    pub flags: BTreeMap<String, serde_json::Value>, // Strukturierte UI-Werte
    pub env_vars: BTreeMap<String, String>,         // z. B. HIP_VISIBLE_DEVICES=0
    pub raw_extra_args: Vec<String>,   // Unbekannte/manuelle Flags ohne Datenverlust
    pub schema_version_snapshot: String,
    pub updated_at: DateTime<Utc>,
}
```

### 3.4 Prozess-State-Machine (`ServerState`)
```rust
pub enum ServerState {
    Idle,
    Inspecting,                        // Schema-Scan / Pre-Flight-Check läuft
    Downloading { progress_pct: Option<f32>, current_file: Option<String> },
    Starting { stage: String },        // Modell laden, Weight-Mapping, Graph Capture
    Ready { pid: u32, endpoint_url: String, started_at: DateTime<Utc> },
    Stopping { pid: u32, escalated: bool },
    Crashed { exit_code: Option<i32>, signal: Option<i32>, last_error: String },
}
```

---

## 4. Funktionale Anforderungen (mit Acceptance Criteria)

### FR-01: Native Dev-Server & App-Shell
- **Beschreibung:** Die Anwendung muss im Development über einen eigenständigen lokalen Server im Webbrowser nutzbar sein und in Production als native Linux-Desktop-Anwendung laufen.
- **Acceptance Criteria:**
  - **Given** der Entwickler startet `cargo run -p dev-server` und `npm run dev` im Frontend,
  - **When** er `http://localhost:5173` in Firefox/Chrome öffnet,
  - **Then** sind 100 % der Backend-Funktionen (Schema-Scan, Prozessstart, PTY-Logs, Telemetrie) identisch zur Desktop-App nutzbar.
  - **Given** ein Production-Build (`tauri build`),
  - **When** die App gestartet wird,
  - **Then** öffnet sich kein lokaler TCP-Listener durch die App selbst (verifizierbar via `ss -tulpn`).

### FR-02: Engine-Adapter-Abstraktion (vLLM & Radiance)
- **Beschreibung:** Engine-spezifische Details (Versionsermittlung, Introspection-Einstiegspunkt, Default-Health-Endpoint, ROCm/CUDA-Env-Defaults) sind hinter einem `EngineAdapter`-Trait gekapselt.
- **Acceptance Criteria:**
  - **Given** der Nutzer registriert eine `vLLM`- oder `Radiance`-Installation über den Pfad zur Python-Binary,
  - **When** die App die Installation validiert,
  - **Then** erkennt der passende Adapter Engine-Typ, Version und Start-Entrypoint innerhalb von `< 3s` oder liefert eine klare Fehlerdiagnose (z. B. fehlendes Modul, falsche venv).

### FR-03: Dynamische Flag-Erkennung (Python-Introspection) & Schema-Caching
- **Beschreibung:** Um robust gegen CLI-Änderungen zu bleiben, extrahiert die App das vollständige Argument-Schema primär über ein eingebettetes Python-Introspection-Skript direkt aus dem `argparse`-Objekt der Engine. Scheitert dies (z. B. nach massiven Upstream-Refactorings), greift automatisch ein `--help`-Fallback-Parser.
- **Acceptance Criteria:**
  - **Given** eine neue Engine-Version (erkannt über abweichenden Versions-String oder geänderten Paket-Hash),
  - **When** die Engine ausgewählt wird,
  - **Then** führt der Adapter das Introspection-Skript aus, validiert das resultierende JSON-Schema und speichert es im lokalen SQLite-Cache.
  - **Given** dieselbe Engine-Version wird beim nächsten App-Start gewählt,
  - **When** das Schema geladen wird,
  - **Then** erfolgt die Auslieferung aus dem Cache in `< 50 ms` ohne Python-Prozessstart.
  - **Given** das Python-Introspection-Skript gibt einen Fehler zurück,
  - **When** der Scan läuft,
  - **Then** schaltet die App transparent auf den `--help`-Parser um und markiert das Schema im UI mit einem Hinweis („Fallback-Parser aktiv“).

### FR-04: Sortierte, gruppierte & durchsuchbare Parameter-UI (Kernfeature)
- **Beschreibung:** Alle erkannten Flags werden mithilfe einer lokalen, versionierbaren **Kuratierten Overlay-Datei** (`metadata_overlay.toml`) in logische Kategorien (`FlagCategory`) sortiert und mit Prioritäten versehen. Unbekannte neue Flags aus Engine-Updates erscheinen automatisch in `Uncategorized` mit Badge `NEW`.
- **Acceptance Criteria:**
  - **Given** ein geladenes Schema mit > 100 Flags,
  - **When** der Nutzer die Konfiguration öffnet,
  - **Then** sind standardmäßig nur die wichtigsten Kategorien/Basis-Flags aufgeklappt (Progressive Disclosure), während Experten-Flags per Toggle eingeblendet werden können.
  - **Given** der Nutzer tippt in die globale Flag-Suche (z. B. `kv` oder `eager`),
  - **When** sich die Eingabe ändert,
  - **Then** filtert das UI in `< 16 ms` über Flag-Name, Alias und Beschreibungstext.
  - **Given** ein Filter-Toggle „Nur geänderte Werte (Diff zu Default)“,
  - **When** aktiviert,
  - **Then** werden ausschließlich Flags angezeigt, die vom Engine-Default abweichen.
  - **Given** ein Flag hat den Typ `Enum`, `Bool`, `Integer` oder `Float`,
  - **Then** rendert das UI automatisch das passende native Widget (Dropdown, Switch, Number-Input mit Validierung) inkl. Tooltip mit dem originalen Engine-Hilfetext und Reset-to-Default-Button.

### FR-05: Live Command Preview & Bidirektionaler Sync
- **Beschreibung:** Eine permanente Preview-Leiste zeigt den exakt auszuführenden Befehl inklusive Umgebungsvariablen (`HIP_VISIBLE_DEVICES=0 vllm serve ...`) an und erlaubt direkte Bearbeitung in beide Richtungen.
- **Acceptance Criteria:**
  - **Given** der Nutzer ändert ein UI-Widget (z. B. `--max-model-len` auf `32768`) oder eine Env-Var,
  - **When** der Wert bestätigt wird,
  - **Then** aktualisiert sich die Shell-Command-Preview deterministisch und POSIX-korrekt gequotet in Echtzeit.
  - **Given** der Nutzer fügt im Command-Editor ein bekanntes Flag (`--enable-prefix-caching`) und ein unbekanntes Flag (`--experimental-radiance-opt=2`) ein,
  - **When** der Command-Editor geparst wird,
  - **Then** aktiviert sich im UI das Widget für `--enable-prefix-caching`, während `--experimental-radiance-opt=2` verlustfrei in `raw_extra_args` übernommen und farblich als „Raw Extra Arg“ gekennzeichnet wird.
  - **Given** der Nutzer gibt eine syntaktisch ungültige Shell-Zeile ein (z. B. ungeschlossenes Anführungszeichen),
  - **When** geparst wird,
  - **Then** werden bestehende UI-Werte **nicht** überschrieben; stattdessen erscheint eine präzise Inline-Fehlermeldung mit Positionsangabe.

### FR-06: Prozess-Lifecycle, PTY-Terminal, State-Machine & Orphan-Schutz
- **Beschreibung:** Engines laufen in einem echten Pseudo-Terminal (PTY) innerhalb einer eigenen Linux-Prozessgruppe.
- **Acceptance Criteria:**
  - **Given** ein laufender Engine-Prozess mit Kind-Workern (`EngineCore`, Multiprocessing-Worker),
  - **When** der Nutzer auf „Stop“ klickt,
  - **Then** sendet der Driver `SIGTERM` an die gesamte Prozessgruppe (`-pgid`). Beenden sich nicht alle Prozesse innerhalb von 10 s (konfigurierbar), eskaliert der Driver automatisch auf `SIGKILL` an `-pgid`.
  - **Given** die GUI-Anwendung selbst stürzt unerwartet ab,
  - **When** der Elternprozess terminiert,
  - **Then** sorgt der gesetzte Linux-Mechanismus (`PR_SET_PDEATHSIG`) bzw. ein sauberer Supervisor-Guard dafür, dass keine verwaisten GPU-Prozesse im VRAM hängen bleiben.
  - **Given** die Engine startet und gibt ANSI-farbige Logs sowie tqdm-Fortschrittsbalken aus,
  - **When** die Ausgabe im Terminal-Tab angezeigt wird,
  - **Then** rendert das UI ANSI-Farben und Carriage-Return-Updates (`\r`) korrekt und erkennt den Übergang von `Starting` zu `Ready` ausschließlich über einen erfolgreichen HTTP `200 OK` auf `/health`.

### FR-07: Preset-Management, Schema-Migrations-Diff & Export
- **Beschreibung:** Konfigurationen werden pro Modell als wiederverwendbare Presets gespeichert und beim Laden gegen das aktuelle Engine-Schema geprüft.
- **Acceptance Criteria:**
  - **Given** ein gespeichertes Preset enthält ein Flag (`--old-flag`), das nach einem vLLM/Radiance-Update im neuen Schema nicht mehr existiert,
  - **When** das Preset geladen wird,
  - **Then** verhindert die App keinen stillen Crash, sondern zeigt ein **Migrations-Banner** mit Diff (entfernte/geänderte Flags) und bietet Ein-Klick-Aktionen („Entfernen“, „In Raw Args verschieben“).
  - **Given** ein beliebiges Preset,
  - **When** der Nutzer „Export“ wählt,
  - **Then** erzeugt die App wahlweise ein ausführbares `.sh`-Skript oder eine `systemd`-User-Unit (`.service`) – komplett ohne Abhängigkeit zur GUI.

### FR-08: Hardware-Telemetrie (AMD First-Class & NVIDIA) & Pre-Flight VRAM-Check
- **Beschreibung:** Live-Anzeige von GPU-Metriken und Vorab-Abschätzung des VRAM-Bedarfs vor dem Start.
- **Acceptance Criteria:**
  - **Given** ein Linux-System mit AMD-GPU (z. B. Radeon AI PRO R9700 unter `amdgpu`/ROCm),
  - **When** die Telemetrie aktiv ist,
  - **Then** liest der Provider VRAM-Belegung (Used/Total), GPU-Auslastung, Temperatur und Leistungsaufnahme primär über `amdsmi` oder direkt über Linux-`sysfs` (`/sys/class/drm/card*/device/...`) mit maximal 1 Hz Polling-Rate aus – ohne Root-Rechte. (Analog über NVML für NVIDIA-GPUs.)
  - **Given** ein ausgewähltes Modell mit lesbarer `config.json` (lokal oder HF-Cache),
  - **When** der Nutzer Parameter wie `max-model-len`, `dtype`/`quantization`, `kv-cache-dtype` oder `gpu-memory-utilization` ändert,
  - **Then** berechnet der Core deterministisch eine transparente VRAM-Schätzung (Gewichte + KV-Cache + Overhead) und zeigt eine Ampel-Warnung (Grün/Gelb/Rot) bei absehbarem OOM an.

### FR-09: Lokaler Hugging-Face-Cache & OS-Keyring
- **Beschreibung:** Übersicht über lokal gecachte Modelle und sichere Token-Verwaltung.
- **Acceptance Criteria:**
  - **Given** vorhandene Modelle in `$HF_HOME` / `~/.cache/huggingface/hub`,
  - **When** der Nutzer den Modell-Picker öffnet,
  - **Then** listet die App alle lokal verfügbaren Modelle inkl. Speicherplatzverbrauch und erlaubt deren direkte Auswahl (Offline-Betrieb ohne Internetzugriff).
  - **Given** der Nutzer hinterlegt ein `HF_TOKEN` für Gated Models,
  - **When** gespeichert wird,
  - **Then** wird das Token niemals im Klartext in SQLite oder TOML geschrieben, sondern im Linux Secret Service (OS-Keyring) abgelegt und erst beim Prozessstart gezielt in die Prozess-Umgebung injiziert (und in Logs/Previews maskiert).

### FR-10: Minimalistische Smoke-Test-Konsole
- **Beschreibung:** Eingebautes Diagnose-Werkzeug statt Chat-Client.
- **Acceptance Criteria:**
  - **Given** der Server befindet sich im Zustand `Ready`,
  - **When** der Nutzer einen einzelnen Test-Prompt sendet,
  - **Then** führt die App einen Streaming-Request gegen `/v1/chat/completions` aus und zeigt die Antwort-Rohdaten zusammen mit **TTFT** (Time to First Token in ms), **TPOT** (ms/Token) und **Tokens/s** an.

---

## 5. Nicht-funktionale Anforderungen (NFR)

| ID | Kategorie | Anforderung & messbares Ziel |
| :--- | :--- | :--- |
| **NFR-01** | **Speicher-Stabilität** | Der Log-Buffer im RAM ist strikt als Ringbuffer begrenzt (Default: 5.000 Zeilen, max. ~5 MB). Vollständige Session-Logs werden optional rotierend in `$XDG_STATE_HOME/vllm-deck/logs/` geschrieben. Eigener RAM-Verbrauch der App im Betrieb `< 150 MB` RSS. |
| **NFR-02** | **UI-Responsiveness** | Log-Fluten (> 10.000 Zeilen/Sekunde) dürfen den UI-Thread nicht blockieren. Backend bündelt Log-Chunks (Batching alle 50 ms) und wendet Backpressure an; Frontend nutzt virtualisiertes Scrolling. |
| **NFR-03** | **Privacy & Offline** | Keine ausgehenden Netzwerkverbindungen durch die App selbst (keine Analytics, keine automatischen Update-Pings). Vollständige Nutzbarkeit auf einem Air-Gapped-System mit lokalem HF-Cache. |
| **NFR-04** | **Packaging (Linux)** | Automatisierte Build-Pipeline erzeugt reproduzierbare `.deb`-Pakete (Debian/Ubuntu) und universelle `AppImage`-Artefakte ohne Sandbox-Restriktionen für Host-Prozesse und GPU-Device-Nodes (`/dev/kfd`, `/dev/dri`, `/dev/nvidia*`). |
| **NFR-05** | **Fehlertoleranz** | Kein `unwrap()` / `panic!()` in Produktionspfaden für externe Eingaben (CLI-Parsing, JSON-Introspection, GPU-Auslesung, PTY-Read). Alle Fehler werden typisiert (`thiserror`) ans UI propagiert. |

---

## 6. TDD- & Verifikationsstrategie

Die Entwicklung folgt strikt **Red → Green → Refactor**. Kein Feature wird ohne vorherige Spezifikationstests gemerged.

### 6.1 Test-Pyramide
1. **Unit- & Property-Based Tests (`crates/core`):**
   - **Bidirektionaler Sync (Property Testing mit `proptest`):** Für jedes valide generierte `ServerPreset` muss gelten: `parse(build_command(preset)) == preset` (Round-Trip-Invariante).
   - **State-Machine-Tests:** Exhaustive Matrix aller erlaubten und verbotenen Zustandsübergänge (z. B. darf `Start` im Zustand `Starting` niemals einen zweiten Prozess spawnen).
   - **VRAM-Kalkulator-Tests:** Golden-Master-Tests gegen reale Modell-`config.json`-Dateien (Llama-3, Qwen, DeepSeek, GQA/MLA-Architekturen).
   - **Schema-Migration-Tests:** Diff-Verhalten bei entfernten, umbenannten und typgeänderten Flags.
2. **Adapter-Integrationstests (`crates/adapters` + `crates/mock-engine`):**
   - **Die `mock-engine`-Binary:** Eine kleine, kompilierte Rust-CLI-Binary mit steuerbarem Verhalten über Flags/Env-Vars:
     - `--simulate-introspection <schema.json>`: Gibt gültige oder kaputte Introspection-JSONs aus.
     - `--simulate-startup-ms <n>`: Verzögert den `/health`-Endpoint.
     - `--simulate-children <n>`: Forkt echte Kindprozesse zur Verifikation des Process-Group-Kills (Orphan-Test!).
     - `--simulate-crash <exit_code>`: Stürzt nach `n` ms mit definiertem Exit-Code und Stacktrace ab.
     - `--simulate-log-flood <lines>`: Spuckt zehntausende ANSI-Zeilen inkl. `\r`-Progressbars aus (Ringbuffer-/Backpressure-Test).
   - Alle Tests laufen in `< 10 Sekunden` auf jeder Linux-CI ohne GPU und ohne Python.
3. **Contract-Tests (Backend ↔ Frontend):**
   - Automatische Typ-Generierung aus Rust-Structs nach TypeScript (`specta` / `ts-rs`); CI schlägt fehl, wenn Frontend- und Backend-Schemas driften.
4. **Hardware-Smoke-Tests (Manuell / Self-Hosted Runner):**
   - Reale Test-Matrix gegen `vLLM` und `Radiance` auf der Ziel-Hardware (AMD R9700).

---

## 7. Phasenplan (MVP → Ausbaustufen)

### Phase 1: Fundament & Core (TDD-First)
- Rust-Workspace aufsetzen (`core`, `adapters`, `mock-engine`, `dev-server`).
- Core-Module vollständig testgetrieben implementieren: Flag-Schema, Overlay-Kategorisierung, bidirektionaler CLI-Parser/Builder, State-Machine, Preset-Diff.
- `mock-engine` bauen und PTY + Process-Group-Lifecycle-Tests grün bekommen.

### Phase 2: Engine-Anbindung & Browser-Dev-UI
- `VllmAdapter` und `RadianceAdapter` inkl. Python-Introspection + `--help`-Fallback implementieren.
- `dev-server` (Axum HTTP/WS) + Frontend-Grundgerüst aufsetzen.
- Kern-UI bauen: Gruppierte/durchsuchbare Flag-Liste, Live-Command-Preview (bidirektional), PTY-Terminal-View, Preset-CRUD.

### Phase 3: Hardware, Safety & Linux-MVP-Release
- AMD-Telemetrie (`amdsmi` + `sysfs`-Fallback für R9700) & NVIDIA-NVML-Adapter integrieren.
- Pre-Flight VRAM-Kalkulator, HF-Cache-Scanner, OS-Keyring und Smoke-Test-Konsole ergänzen.
- Tauri-v2-Shell anbinden, `.deb` und `AppImage` bauen und auf frischem Linux testen.

### Phase 4: Post-MVP (Architektonisch vorbereitet)
- `DockerRuntimeDriver` (Container-Orchestrierung via lokalem Socket inkl. `--device=/dev/kfd --device=/dev/dri` für AMD bzw. `--gpus` für NVIDIA).
- `RemoteSshDriver` & `Wsl2Driver` für Windows- und macOS-Clients.
- Packaging für `.dmg` (macOS) und `.msi` (Windows).
