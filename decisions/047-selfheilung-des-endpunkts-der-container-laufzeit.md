# E-047 — Selbstheilung des Endpunkts der Container-Laufzeit

- **Datum:** 22.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** req/18 (ENG-033), `crates/core/src/container.rs`, `crates/adapters/src/container.rs`, `crates/daemon/src/app/container.rs`, `crates/daemon/src/supervisor.rs`, `crates/mock-engine/src/bin/mock-container.rs`

## Anlass

Nach einem Neustart zeigte der Rechner mit Docker Desktop das llama.cpp-Image in der Engine der Distribution, während die Docker-CLI auf den Kontext `desktop-linux` (virtuelle Maschine) zeigte. Der Start scheiterte mit „Image nicht vorhanden“, obwohl das Image auf dem Rechner vorhanden war und die Systemprüfung (E-044) den Mangel schon benannte. Der Auftraggeber verlangte ein robustes, selbstheilendes Verhalten ohne neue Abhängigkeiten (Antrag vom 22.12.2026).

## Entscheidung

- **Neuer Requirement ENG-033** (MUSS, Phase 13): Wenn das Image im aktiven Endpunkt fehlt, sucht das System es in den übrigen lokalen Endpunkten derselben Laufzeit und startet dort, wenn es es findet; die Konfiguration des Benutzers wird nie verändert.
- **Endpunkte als Kontexte, nur bei `docker`:** Kandidaten sind der Kontext `default` (Engine der Distribution) und die Kontexte, die Docker unter `~/.docker/contexts/meta` als `meta.json` ablegt (Feld `Name`; die Datei wird nur gelesen). Der aktive Kontext (`docker context show`) ist kein Kandidat. Andere Laufzeitprogramme (z. B. `podman`) haben keine Kontexte und bleiben unverändert.
- **Reihenfolge:** Zuerst `default`, dann die übrigen Kontexte alphabetisch. Geprüft wird per `image inspect` (lokale Abfrage, kein Netz); der erste Treffer gewinnt. Erreichbarkeit eines Endpunkts scheitert still (`Err` wird ignoriert), damit ein ausgefallener Endpunkt nicht den Start über einen anderen verhindert.
- **Übertragung des Endpunkts:** Der gewählte Endpunkt wird als Argument `--context <name>` vor `run`, `stop`, `rm` und `ps` an das Laufzeitprogramm übergeben und in der Befehlsvorschau sichtbar. Die Umgebung des Engine-Prozesses bleibt unverändert. Gespeichert wird der Endpunkt nur im laufenden Startvorgang (Protokollfeld `context` der Container-Steuerung), nicht in `installations.toml`; jeder Start entscheidet neu, damit ein später umgestellter Kontext ohne Eingriff des Benutzers greift.
- **Wirkungsbereich:** Start (Prüfung vor dem Start), Registrierung eines Images, Stopp, Entfernen des Engine-Containers und das Entfernen verbliebener Container beim Dienststart (alle Endpunkte). Aktualisieren (Pull) zielt weiterhin auf den aktiven Endpunkt; ein dort neu geladenes Image wird beim nächsten Start wie jedes vorhandene Image behandelt.
- **Transparenz:** Startet das System auf einem anderen Endpunkt als dem aktiven, nennt die Startmeldung und die Befehlsvorschau den Endpunkt; es entsteht kein Blocker und kein Warnhinweis im Feld der Voraussetzungen.

## Begründung

- Der Fehlerfall ist ein reiner Umgebungswechsel (Kontext), kein fehlendes Image: Das Image ist geprüft und vorhanden. Ein Hinweis genügt nicht, weil der Start sonst jedes Mal manuell behoben werden muss; ein Schreiben des Kontexts zurück wäre eine Konfigurationsänderung des Benutzers (ENG-025/AK8 verbietet dem Produkt, die Laufzeit zu ändern).
- `--context` ist die vom Laufzeitprogramm vorgesehene Art, einen bestimmten Endpunkt auszuwählen; sie braucht keine Socket-Zugriffe und keine neuen Abhängigkeiten.
- `default` zuerst, weil die Engine der Distribution der normale Fall ist (GPU-Durchreichung; Docker Desktop kann sie für Radiance nicht nutzen, START-007).
- Der Endpunkt wird pro Start neu ermittelt: Persistierte Endpunkte veralten (Kontexte werden umbenannt oder entfernt), die Nachprüfung kostet eine lokale `image inspect`.

## Verworfene Alternativen

- **Aktiven Kontext zurücksetzen (`docker context use default`):** Ändert die Konfiguration des Benutzers; der Rechner nutzt Docker Desktop bewusst, und die Umstellung könnte andere Werkzeuge stören. Die Systemprüfung (E-044) bietet die Umstellung weiterhin als vom Benutzer bestätigte Abhilfe an.
- **Image in den aktiven Endpunkt kopieren (`docker save`/`load`):** Langsam, verschwendet Speicherplatz, erzeugt Duplikate, die beim Update auseinanderlaufen.
- **Nur eine Warnung anzeigen (keine Selbstheilung):** Löst den Mangel nicht; der Start bleibt manuell blockiert.
- **`DOCKER_HOST` als Umgebung des Engine-Prozesses:** Wirkt auch auf Kindprozesse und erscheint in der Befehlszeile nicht; `--context` ist expliziter und pro Aufruf begrenzt.
- **Endpunkt in `installations.toml` speichern:** Veraltet mit der Umgebung des Rechners und würde das Produkt an einen Zustand fesseln, den es selbst nie gesetzt hat.

## Folgen

- Neu in `req/18`: `ENG-033` mit sechs Akzeptanzkriterien; `decisions/index.md` und `req/index.md` werden neu erzeugt.
- `infvr-core`: `RuntimeEndpoint`, `parse_context_meta`, `fallback_endpoints`; `plan_container_launch` bekommt den Kontext; das `ContainerRuntime`-Interface erhält Endpunkt-Varianten der Aufrufe; `remove_leftovers` fragt einen Endpunkt an.
- `infvr-adapters`: `CliRuntime` führt die Aufrufe mit `--context` aus und ermittelt den aktiven Kontext; `InImage` startet in einem Kontext; `SystemEnv` nennt den Ort der Kontext-Meta-Dateien.
- `infvr-daemon`: `ContainerControl` trägt den Kontext; Prüfung vor dem Start, Registrierung, Stopp, Entfernen und Reste verwenden ihn; die Prüfung vor dem Start findet das Image im anderen Endpunkt und benennt ihn.
- `mock-container` versteht `--context <name>` und `context show`, damit die Tests ohne Docker zwei Endpunkte simulieren (ENG-025/AK7 bleibt bestehen).

## Offen

- Test auf dem Zielrechner: `docker context show` und die Meta-Dateien in der dort eingesetzten Docker-Version (Form der Ausgabe, `Endpoints.docker.Host` statt `Endpoint.Host` in neueren Versionen — die Auswertung liest nur `Name`).
- Ob der Auftraggeber bei Update-Ablauf (Pull auf den aktiven Endpunkt) eine Anzeige wünscht, wenn der Server auf einem anderen Endpunkt läuft.
