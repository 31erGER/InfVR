# 13 — Kommandozeile (CLI)

Präfix `CLI`. Referenz ist das LM-Studio-Werkzeug `lms`. Befehlsnamen in den Details sind die der Referenz; die eigene Benennung ist eine Spec-Entscheidung.

Quellenbasis: <https://lmstudio.ai/docs/cli> und Repository <https://github.com/lmstudio-ai/lms>. Angaben, die nur im Quellcode (Branch `main`), aber nicht in der Dokumentation belegt sind, tragen den Vermerk *(nur Quellcode)*.

## Allgemeines Verhalten

### CLI-001 — Auslieferung der CLI
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS eine Kommandozeilenschnittstelle bereitstellen, die sowohl mit der Desktop-Anwendung als auch mit dem Headless-Daemon ausgeliefert wird.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine frische Installation der Desktop-Anwendung, die einmal gestartet wurde, WENN der Benutzer die CLI im Terminal aufruft, DANN ist der Befehl ohne weitere Installation verfügbar.
  - AK2: GEGEBEN eine Installation nur des Headless-Daemons, WENN der Benutzer die CLI aufruft, DANN ist sie verfügbar.
- **Quelle:** https://lmstudio.ai/docs/cli

### CLI-002 — Hilfeausgabe
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS zu sich selbst und zu jedem Unterbefehl eine Hilfe mit Beschreibung, Argumenten und Optionen ausgeben.
- **Akzeptanzkriterien:**
  - AK1: WENN die CLI ohne Argumente aufgerufen wird, DANN zeigt sie Version und eine nach Themen gruppierte Befehlsübersicht.
  - AK2: WENN `<befehl> --help` aufgerufen wird, DANN werden alle Optionen dieses Befehls mit Kurzbeschreibung angezeigt.
- **Details:** Gruppen der Referenz: Lokale Modelle, Server, Remote-Instanzen, Runtime, Entwickeln & Veröffentlichen.
- **Quelle:** https://lmstudio.ai/docs/cli

### CLI-003 — Automatischer Start des Backends
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein CLI-Befehl ein laufendes Backend benötigt und keines läuft, MUSS die CLI das Backend selbst starten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN weder Desktop-Anwendung noch Daemon laufen, WENN `ls` ausgeführt wird, DANN wird das Backend gestartet und das Ergebnis ausgegeben.
  - AK2: GEGEBEN kein Backend läuft, WENN ein reiner Statusbefehl (`status`, `server status`) oder `server stop` ausgeführt wird, DANN wird **kein** Backend gestartet.
- **Quelle:** https://lmstudio.ai/docs/app/basics/lmstudio-vs-llmster-vs-lms · https://github.com/lmstudio-ai/lms/blob/main/README.md

### CLI-004 — Zugriff auf entfernte Instanzen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS Befehle zur Modellverwaltung wahlweise gegen eine entfernte Instanz des Systems ausführen können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine erreichbare Instanz auf einem anderen Rechner, WENN `ls --host <adresse>` ausgeführt wird, DANN werden die Modelle der entfernten Instanz aufgelistet.
  - AK2: FALLS der Host ein Protokoll oder einen Port enthält, DANN bricht die CLI mit einer Eingabefehlermeldung ab.
- **Details:** Dokumentiert für `load`, `unload`, `ls`, `ps`. Port-Default 1234 bei entferntem Host. Entfernte Verbindungen sind nicht privilegiert (z. B. kein Veröffentlichen).
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/load

### CLI-005 — Maschinenlesbare Ausgabe
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS für alle auflistenden und statusliefernden Befehle eine JSON-Ausgabe anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN `ls --json`, `ps --json`, `server status --json` oder `daemon status --json` ausgeführt wird, DANN enthält stdout ausschließlich gültiges JSON.
  - AK2: SOLANGE die JSON-Ausgabe aktiv ist, werden Protokollmeldungen ausschließlich auf stderr geschrieben.
  - AK3: WENN der Log-Stream mit JSON-Ausgabe läuft, DANN ist jede Zeile ein eigenständiges JSON-Objekt (NDJSON).
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/ls · https://lmstudio.ai/docs/cli/serve/server-status

### CLI-006 — Steuerung der Protokollausgabe
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS die Ausführlichkeit ihrer eigenen Protokollausgabe einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN `--quiet` gesetzt ist, DANN werden keine Informationsmeldungen ausgegeben.
  - AK2: FALLS mehr als eine der Optionen `--log-level`, `--quiet`, `--verbose` gesetzt ist, DANN bricht die CLI mit einem Eingabefehler ab.
- **Details:** Stufen `debug|info|warn|error|none`, Default `info`.
- **Quelle:** https://lmstudio.ai/docs/cli/serve/server-status

### CLI-007 — Exit-Codes und Fehlermeldungen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS ein Befehl fehlschlägt, MUSS die CLI mit einem Exit-Code ungleich 0 enden und eine verständliche Fehlermeldung ausgeben.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Befehl erfolgreich ist, DANN ist der Exit-Code 0.
  - AK2: FALLS die Eingabe des Benutzers fehlerhaft ist, DANN erscheint die Meldung ohne Stacktrace und der Exit-Code ist 1.
- **Quelle:** https://github.com/lmstudio-ai/lms/blob/main/src/index.ts *(nur Quellcode)*

### CLI-008 — Nicht-interaktiver Betrieb
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS jeden Befehl, der Rückfragen stellt, über eine Option ohne Rückfragen ausführbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Skript ohne TTY, WENN `load <modell> --yes` ausgeführt wird, DANN wird das Modell ohne Eingabeaufforderung geladen.
  - AK2: GEGEBEN mehrere passende Modelle, WENN `--yes` gesetzt ist, DANN wählt die CLI deterministisch den ersten bzw. bevorzugten Treffer.
- **Quelle:** https://lmstudio.ai/docs/developer/core/headless_llmster

## Chat im Terminal

### CLI-010 — Interaktiver Chat
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS eine interaktive Chat-Sitzung mit einem lokalen Modell im Terminal bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: WENN `chat <modell>` ausgeführt wird, DANN wird das Modell bei Bedarf geladen und eine Eingabeaufforderung erscheint.
  - AK2: WENN `chat` ohne Modell aufgerufen wird, DANN bietet die CLI eine Modellauswahl an.
  - AK3: WENN der Benutzer eine Nachricht absendet, DANN wird die Antwort tokenweise gestreamt.
- **Details:** Optionen: Systemprompt (`-s`), Statistik nach jeder Antwort (`--stats`), Verweildauer des Modells nach Sitzungsende (`--ttl`, Default 3600 s).
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/chat

### CLI-011 — Einmal-Prompt und Pipe-Eingabe
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Prompt als Option übergeben wird, MUSS die CLI die Antwort auf stdout ausgeben und sich danach beenden.
- **Akzeptanzkriterien:**
  - AK1: WENN `chat <modell> -p "Frage"` ausgeführt wird, DANN enthält stdout nur die Modellantwort und der Prozess endet mit Exit-Code 0.
  - AK2: GEGEBEN Text auf stdin, WENN `chat -p "Fasse zusammen"` ausgeführt wird, DANN wird der stdin-Inhalt als Kontext an das Modell übergeben.
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/chat

### CLI-012 — Befehle innerhalb der Chat-Sitzung
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE eine interaktive Chat-Sitzung läuft, MUSS die CLI Sitzungsbefehle zum Wechseln des Modells, Leeren des Verlaufs, Setzen des Systemprompts und Beenden annehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN `/model` eingegeben wird, DANN kann ein anderes Modell gewählt werden, ohne die Sitzung zu verlassen.
  - AK2: WENN `/clear` eingegeben wird, DANN ist der Verlauf für die nächste Anfrage leer.
- **Details:** Referenz: `/help`, `/exit`, `/model`, `/clear`, `/system-prompt`, `/stats`, `/reasoning`, `/download`; Option `--reasoning auto|on|off`.
- **Quelle:** https://github.com/lmstudio-ai/lms/blob/main/src/subcommands/chat/react/slashCommands.ts *(nur Quellcode)*

## Modelle suchen und herunterladen

### CLI-014 — Modellsuche und Download
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS Modelle im Online-Katalog suchen und in das Modellverzeichnis herunterladen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `get <suchbegriff>` ausgeführt wird, DANN werden passende Modelle zur Auswahl angezeigt und das gewählte Modell wird mit Fortschrittsanzeige heruntergeladen.
  - AK2: WENN `get` ohne Argument ausgeführt wird, DANN werden kuratierte Empfehlungen angezeigt.
  - AK3: WENN der Download abgeschlossen ist, DANN erscheint das Modell in `ls`.
- **Abhängigkeiten:** DISC-001, MOD-001
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/get

### CLI-015 — Auswahl der Modellvariante
- **Priorität:** MUSS  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** WENN der Modellname eine Variantenangabe enthält, MUSS die CLI genau diese Variante herunterladen.
- **Akzeptanzkriterien:**
  - AK1: WENN `get <name>@q4_k_m` ausgeführt wird, DANN wird die Quantisierung Q4_K_M ohne Rückfrage zur Variante gewählt.
  - AK2: FALLS die angegebene Variante nicht existiert, DANN meldet die CLI dies und listet die verfügbaren Varianten.
- **Details:** In der Referenz sind Varianten Quantisierungsstufen von GGUF-Dateien.
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/get

### CLI-016 — Filter nach Modellformat
- **Priorität:** SOLL  ·  **Engine-Bezug:** llama.cpp, MLX  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS die Modellsuche auf ein Modellformat einschränken können.
- **Akzeptanzkriterien:**
  - AK1: WENN `get <begriff> --gguf` bzw. `--mlx` ausgeführt wird, DANN enthalten die Treffer nur Modelle dieses Formats.
  - AK2: WENN kein Formatfilter gesetzt ist, DANN werden nur Formate angezeigt, für die eine Runtime installiert ist.
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/get

### CLI-017 — Download per Repository-URL
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine vollständige Hugging-Face-Repository-URL übergeben wird, MUSS die CLI dieses Repository als Downloadquelle verwenden.
- **Akzeptanzkriterien:**
  - AK1: WENN `get https://huggingface.co/<owner>/<repo>` ausgeführt wird, DANN werden die Downloadoptionen dieses Repositories angeboten.
  - AK2: FALLS die URL auf einen anderen Host zeigt, DANN wird sie mit Fehlermeldung abgelehnt.
- **Quelle:** https://github.com/lmstudio-ai/lms/blob/main/src/subcommands/get.ts *(nur Quellcode)*

### CLI-018 — Bezug von Hub-Artefakten
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Artefakt-Bezeichner der Form `owner/name` übergeben wird, MUSS die CLI das zugehörige Hub-Artefakt (Preset, virtuelles Modell) herunterladen und installieren.
- **Akzeptanzkriterien:**
  - AK1: WENN `get <owner>/<preset>` ausgeführt wird, DANN steht das Preset anschließend in der Anwendung zur Auswahl.
  - AK2: WENN das Artefakt öffentlich ist, DANN ist keine Anmeldung nötig.
- **Abhängigkeiten:** HUB-001
- **Quelle:** https://lmstudio.ai/docs/app/presets/import

## Modelle laden, entladen, auflisten

### CLI-019 — Modell laden
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS ein heruntergeladenes Modell in den Speicher laden können.
- **Akzeptanzkriterien:**
  - AK1: WENN `load <modellschlüssel>` ausgeführt wird, DANN ist das Modell danach in `ps` aufgeführt und über die API ansprechbar.
  - AK2: WENN `load` ohne Schlüssel ausgeführt wird, DANN erscheint eine interaktive Auswahl der heruntergeladenen Modelle.
  - AK3: SOLANGE das Laden läuft, zeigt die CLI den Fortschritt.
- **Abhängigkeiten:** LOAD-001
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/load

### CLI-020 — Ladeparameter per Option
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS beim Laden Kontextlänge, GPU-Nutzung, Verweildauer und API-Bezeichner als Optionen annehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN `--context-length <n>` gesetzt ist, DANN wird das Modell mit genau dieser Kontextlänge geladen.
  - AK2: WENN `--identifier <id>` gesetzt ist, DANN ist das Modell in der API unter `<id>` ansprechbar.
  - AK3: WENN `--ttl <sekunden>` gesetzt ist, DANN wird das Modell nach dieser Leerlaufzeit entladen; ohne die Option hat ein per CLI geladenes Modell keine TTL.
  - AK4: WENN `--gpu off|max|<0..1>` gesetzt ist, DANN wird der entsprechende Anteil des Modells auf die GPU ausgelagert.
- **Details:** `--gpu` als Anteil ist llama.cpp-spezifisch (Layer-Offload). Default: automatische Wahl.
- **Abhängigkeiten:** LOAD-002, LOAD-010, SRV-020
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/load · https://lmstudio.ai/docs/developer/core/ttl-and-auto-evict

### CLI-021 — Speicherabschätzung ohne Laden
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS den voraussichtlichen Speicherbedarf eines Modells für eine gegebene Ladekonfiguration ausgeben können, ohne das Modell zu laden.
- **Akzeptanzkriterien:**
  - AK1: WENN `load <modell> --estimate-only` ausgeführt wird, DANN werden geschätzter GPU-Speicher, geschätzter Gesamtspeicher und das Urteil der Speicherschutzprüfung ausgegeben, und `ps` bleibt unverändert.
  - AK2: WENN zusätzlich `--context-length` oder `--gpu` gesetzt ist, DANN berücksichtigt die Schätzung diese Werte.
- **Abhängigkeiten:** LOAD-020
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/load

### CLI-022 — Parallelität und Auto-Fit beim Laden
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS beim Laden die maximale Zahl paralleler Vorhersagen sowie eine automatische Anpassung von Kontextlänge und Platzierung an die Hardware als Optionen annehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN `--parallel <n>` gesetzt ist, DANN verarbeitet die Modellinstanz bis zu n Anfragen gleichzeitig.
  - AK2: FALLS `--auto` zusammen mit `--gpu` oder `--context-length` gesetzt ist, DANN bricht die CLI mit einem Eingabefehler ab.
- **Abhängigkeiten:** SRV-030
- **Quelle:** https://github.com/lmstudio-ai/lms/blob/main/src/subcommands/load.ts *(nur Quellcode)*

### CLI-023 — Modell entladen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS ein geladenes Modell oder alle geladenen Modelle entladen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `unload <bezeichner>` ausgeführt wird, DANN ist das Modell nicht mehr in `ps` aufgeführt und sein Speicher freigegeben.
  - AK2: WENN `unload --all` ausgeführt wird, DANN ist `ps` leer.
  - AK3: WENN `unload` ohne Bezeichner ausgeführt wird und mehrere Modelle geladen sind, DANN erscheint eine Auswahl.
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/load

### CLI-025 — Heruntergeladene Modelle auflisten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS alle im Modellverzeichnis vorhandenen Modelle mit Kenndaten auflisten.
- **Akzeptanzkriterien:**
  - AK1: WENN `ls` ausgeführt wird, DANN werden Anzahl, Gesamtgröße auf dem Datenträger und je Modell Parameterzahl, Architektur und Größe angezeigt, getrennt nach LLMs und Embedding-Modellen.
  - AK2: WENN `ls --llm` bzw. `--embedding` ausgeführt wird, DANN wird nur der jeweilige Typ angezeigt.
  - AK3: WENN `ls <modellschlüssel>` ausgeführt wird, DANN werden die Varianten dieses Modells angezeigt.
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/ls

### CLI-026 — Geladene Modelle auflisten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS alle aktuell geladenen Modellinstanzen auflisten.
- **Akzeptanzkriterien:**
  - AK1: WENN `ps` ausgeführt wird, DANN werden je Instanz Bezeichner, Typ, Pfad, Größe und Architektur angezeigt.
  - AK2: GEGEBEN kein Modell ist geladen, WENN `ps` ausgeführt wird, DANN wird dies ausdrücklich gemeldet und der Exit-Code ist 0.
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/ps

### CLI-027 — Modelldatei importieren
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS eine außerhalb des Systems bezogene Modelldatei in die Verzeichnisstruktur des Modellverzeichnisses einordnen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `import <datei>` ausgeführt wird, DANN wird die Datei nach `<modellverzeichnis>/<publisher>/<modell>/<datei>` verschoben und erscheint in `ls`.
  - AK2: WENN `--copy`, `--hard-link` oder `--symbolic-link` gesetzt ist, DANN bleibt die Originaldatei erhalten; FALLS mehr als eine dieser Optionen gesetzt ist, DANN wird abgebrochen.
  - AK3: WENN `--dry-run` gesetzt ist, DANN wird nur der Zielpfad ausgegeben und nichts verändert.
  - AK4: WENN `--user-repo <user/repo>` gesetzt ist, DANN entfällt die Rückfrage zur Einordnung.
- **Abhängigkeiten:** MOD-010
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/import

## Server und Protokolle

### CLI-028 — API-Server starten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS den lokalen API-Server starten können.
- **Akzeptanzkriterien:**
  - AK1: WENN `server start` ausgeführt wird, DANN nimmt der Server Anfragen an und die CLI meldet den verwendeten Port.
  - AK2: WENN `--port <n>` gesetzt ist, DANN lauscht der Server auf Port n; ohne Angabe wird der zuletzt verwendete Port, ersatzweise 1234 genutzt.
  - AK3: WENN `--bind <adresse>` gesetzt ist, DANN bindet der Server an diese Adresse; Default ist `127.0.0.1`.
  - AK4: WENN `--cors` gesetzt ist, DANN beantwortet der Server Cross-Origin-Anfragen; ohne die Option ist CORS deaktiviert.
- **Details:** Bind-Adresse auch über Umgebungsvariable (`LMS_SERVER_HOST`); Vorrang Option > Umgebungsvariable > Default.
- **Abhängigkeiten:** SRV-001, SRV-003, SRV-004
- **Quelle:** https://lmstudio.ai/docs/cli/serve/server-start

### CLI-029 — API-Server stoppen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS den laufenden API-Server stoppen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `server stop` ausgeführt wird, DANN nimmt der Port keine Verbindungen mehr an und laufende Anfragen werden beendet.
- **Quelle:** https://lmstudio.ai/docs/cli/serve/server-stop

### CLI-030 — Serverstatus abfragen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS ausgeben, ob der API-Server läuft und auf welchem Port.
- **Akzeptanzkriterien:**
  - AK1: WENN `server status --json` ausgeführt wird, DANN lautet die Ausgabe `{"running":<bool>,"port":<n>}`.
- **Quelle:** https://lmstudio.ai/docs/cli/serve/server-status

### CLI-031 — Log-Stream
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS Ein- und Ausgaben der Modelle sowie Serverereignisse fortlaufend im Terminal ausgeben können.
- **Akzeptanzkriterien:**
  - AK1: WENN `log stream` läuft und eine Anfrage an ein Modell geht, DANN erscheint der vollständig formatierte Prompt, wie er dem Modell übergeben wurde.
  - AK2: WENN `--source server` gesetzt ist, DANN werden die HTTP-Server-Logs gestreamt.
  - AK3: WENN `--filter input|output|input,output` gesetzt ist, DANN werden nur die gewählten Richtungen ausgegeben.
  - AK4: WENN `--stats` gesetzt ist, DANN werden Vorhersagestatistiken (Tokens/s u. a.) mit ausgegeben.
- **Details:** Quelle `model` ist Default; Quelle `server` seit 0.3.26.
- **Quelle:** https://lmstudio.ai/docs/cli/serve/log-stream

## Headless-Daemon

### CLI-032 — Daemon starten, stoppen, abfragen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS den Headless-Daemon starten, stoppen und seinen Zustand abfragen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `daemon up` ausgeführt wird, DANN läuft der Daemon und seine PID wird ausgegeben; läuft er bereits, wird nur der Status gemeldet.
  - AK2: WENN `daemon down` ausgeführt wird, DANN wird der Daemon beendet, eine laufende Desktop-Anwendung jedoch nicht.
  - AK3: WENN `daemon status --json` ausgeführt wird, DANN enthält die Ausgabe `status` (`running`/`not-running`) und bei laufendem Daemon `pid` und `isDaemon`.
- **Abhängigkeiten:** SRV-040
- **Quelle:** https://lmstudio.ai/docs/cli/daemon/daemon-up · https://lmstudio.ai/docs/developer/core/headless

### CLI-033 — Daemon aktualisieren
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS den Headless-Daemon auf die neueste Version eines wählbaren Release-Kanals aktualisieren können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN der Daemon ist gestoppt, WENN `daemon update` ausgeführt wird, DANN ist danach die neueste stabile Version installiert.
  - AK2: WENN `--beta` gesetzt ist, DANN wird die neueste Beta-Version installiert.
  - AK3: FALLS der Daemon noch läuft, DANN wird die Aktualisierung mit Hinweis abgelehnt.
- **Quelle:** https://lmstudio.ai/docs/cli/daemon/daemon-update

## Runtimes

### CLI-036 — Runtime-Verwaltung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS installierte Inference-Runtimes auflisten, installieren, auswählen, aktualisieren und entfernen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `runtime ls` ausgeführt wird, DANN werden alle installierten Runtimes mit Version und Auswahlstatus angezeigt.
  - AK2: WENN `runtime get <name>[:variante][@version]` ausgeführt wird, DANN wird die passende Runtime heruntergeladen.
  - AK3: WENN `runtime select <name>` ausgeführt wird, DANN wird diese Runtime für ihr Modellformat als Standard verwendet.
  - AK4: WENN `runtime update --all` ausgeführt wird, DANN sind alle Runtimes auf dem neuesten Stand ihres Kanals.
  - AK5: WENN `runtime remove <name>` ausgeführt wird, DANN ist die Runtime nicht mehr in `runtime ls`.
- **Details:** Flags (`--channel`, `--allow-incompatible`, `--dry-run`) sind nur im Quellcode belegt.
- **Abhängigkeiten:** RT-001
- **Quelle:** https://lmstudio.ai/docs/cli/runtime

### CLI-037 — Hardware-Übersicht
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS die erkannte Hardware (CPU, RAM, GPUs mit VRAM) ausgeben können.
- **Akzeptanzkriterien:**
  - AK1: WENN `runtime survey --json` ausgeführt wird, DANN enthält die Ausgabe die erkannten Geräte und deren Speichergrößen.
- **Abhängigkeiten:** HW-001
- **Quelle:** https://github.com/lmstudio-ai/lms/tree/main/src/subcommands/runtime *(nur Quellcode)*

## Konto, Hub und Entwicklung

### CLI-038 — Anmeldung am Hub
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS den Benutzer am Hub an- und abmelden können.
- **Akzeptanzkriterien:**
  - AK1: WENN `login` ausgeführt wird, DANN öffnet sich der Browser zur Anmeldung; FALLS kein Browser geöffnet werden kann, DANN wird die URL ausgegeben.
  - AK2: WENN `logout` ausgeführt wird, DANN sind die lokalen Anmeldedaten entfernt.
  - AK3: WENN `whoami` ausgeführt wird, DANN wird das angemeldete Konto angezeigt.
- **Quelle:** https://lmstudio.ai/docs/cli/develop-and-publish/login

### CLI-039 — Anmeldung in CI-Umgebungen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS eine Anmeldung ohne Browser über vorab ausgestellte Schlüssel unterstützen.
- **Akzeptanzkriterien:**
  - AK1: WENN `login --with-pre-authenticated-keys --key-id … --public-key … --private-key …` ausgeführt wird, DANN ist die CLI ohne Interaktion angemeldet.
- **Quelle:** https://lmstudio.ai/docs/cli/develop-and-publish/login

### CLI-040 — Artefakt klonen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS die Quelldateien eines Hub-Artefakts in einen lokalen Ordner herunterladen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `clone <owner>/<name>` ausgeführt wird, DANN liegen die Dateien in `./<name>`.
  - AK2: FALLS der Zielpfad existiert, DANN bricht die CLI mit Fehler ab.
  - AK3: WENN ein Modell-Artefakt geklont wird, DANN enthält der Ordner Metadaten (`model.yaml`, `manifest.json`, `README.md`), aber keine Gewichte.
- **Abhängigkeiten:** HUB-001
- **Quelle:** https://lmstudio.ai/docs/cli/develop-and-publish/clone

### CLI-041 — Artefakt veröffentlichen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS das Artefakt im aktuellen Ordner als neue Revision im Hub veröffentlichen können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein angemeldeter Benutzer und ein Ordner mit gültigem Manifest, WENN `push` ausgeführt wird, DANN wird eine neue Revision angelegt und ihre Nummer ausgegeben.
  - AK2: WENN `--private` beim ersten Veröffentlichen gesetzt ist, DANN ist das Artefakt nicht öffentlich sichtbar.
  - AK3: WENN `--write-revision` gesetzt ist, DANN wird die Revisionsnummer in das lokale Manifest geschrieben.
  - AK4: WENN ein Plugin veröffentlicht wird, DANN verlangt die CLI eine Bestätigung, sofern nicht `--yes` gesetzt ist.
- **Details:** Weitere Optionen: `--description`, `--overrides '<json>'`. Ignorierregeln aus `.lmsignore`/`.gitignore` *(nur Quellcode)*.
- **Abhängigkeiten:** HUB-002
- **Quelle:** https://lmstudio.ai/docs/cli/develop-and-publish/push

### CLI-042 — Plugin-Entwicklungsserver
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS ein Plugin aus einem lokalen Ordner im Entwicklungsmodus ausführen und bei Dateiänderungen neu laden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Ordner mit gültigem Plugin-Manifest, WENN `dev` ausgeführt wird, DANN ist das Plugin in der Anwendung verfügbar.
  - AK2: WENN eine Quelldatei gespeichert wird, DANN wird das Plugin neu gebaut und neu geladen, ohne dass der Befehl neu gestartet werden muss.
  - AK3: WENN `dev --install` ausgeführt wird, DANN wird das Plugin dauerhaft installiert statt im Entwicklungsmodus gestartet.
  - AK4: FALLS das Manifest ungültig ist, DANN bricht der Befehl mit einer Validierungsmeldung ab.
- **Abhängigkeiten:** PLG-001
- **Quelle:** https://lmstudio.ai/docs/cli/develop-and-publish/dev

### CLI-043 — Projektgerüst erzeugen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS ein lauffähiges SDK-Projektgerüst erzeugen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `create node-typescript` ausgeführt wird, DANN entsteht ein Projektordner, der nach Installation der Abhängigkeiten ohne Änderungen startet.
- **Quelle:** https://lmstudio.ai/docs/typescript/project-setup

### CLI-044 — Remote-Geräteverbund steuern
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS den Geräteverbund (LM Link) aktivieren, deaktivieren und dessen Status anzeigen können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein angemeldeter Benutzer, WENN `link enable` ausgeführt wird, DANN tritt das Gerät dem Verbund bei.
  - AK2: WENN `link status --json` ausgeführt wird, DANN enthält die Ausgabe Gerätename, Verbindungszustand und die Peers mit ihren geladenen Modellen.
  - AK3: WENN `link set-device-name <name>` bzw. `link set-preferred-device` ausgeführt wird, DANN ist der Gerätename bzw. das bevorzugte Gerät geändert.
- **Abhängigkeiten:** LINK-001
- **Quelle:** https://lmstudio.ai/docs/cli/link/link-enable

### CLI-045 — Versionsausgabe
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die CLI MUSS ihre Version ausgeben können.
- **Akzeptanzkriterien:**
  - AK1: WENN `--version` übergeben wird, DANN wird die Version ausgegeben und der Exit-Code ist 0.
- **Quelle:** https://github.com/lmstudio-ai/lms/blob/main/src/index.ts *(nur Quellcode)*
