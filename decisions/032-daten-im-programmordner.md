# E-032 — Daten des eigenständigen Programms im Programmordner

- **Datum:** 14.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** DIST-019/AK8, DIST-016; `tools/server-archiv.sh`, `crates/daemon/src/cli.rs`

## Anlass

Das eigenständige Programm legte Konfiguration, Daten, Zwischenspeicher und Protokolle nach den XDG-Regeln verteilt unter `~/.config`, `~/.local/share`, `~/.cache` und `~/.local/state` ab. Der Auftraggeber will alles beim Programmordner, und zwar relativ zum Programm, weil er es nicht unter `~/Programme` ablegt.

## Entscheidung

- Das Archiv enthält die leeren Ordner `konfiguration/`, `daten/`, `zwischenspeicher/` und `protokolle/` neben `infvr-server` und `infvr-ctl`.
- Liegt `daten/` neben dem Programm, gelten diese Ordner. Reihenfolge: Schalter, dann Variable, dann Programmordner, dann XDG.
- Das Laufzeitverzeichnis (Socket, Sperre) bleibt unter `XDG_RUNTIME_DIR`, weil es nach einem Neustart leer sein muss.
- Die Regel gilt für jedes Programm von InfVR; nur das Archiv bringt den Ordner `daten/` mit. Desktop-Pakete und Container ändern sich nicht.

## Begründung

Relativ zum Programm braucht es keine Einstellung: Der Ordner lässt sich verschieben und sichern. Eine Einstellung für die Verzeichnisse wäre nur der Ersatz, falls das nicht geht, und könnte die Konfiguration nicht selbst verlegen.

## Verworfene Alternativen

- **Ordner in den Einstellungen wählen:** vom Auftraggeber nur als Ausweg genannt; mit der relativen Regel nicht nötig.
- **Alles in einem einzigen Unterordner `daten/`:** weniger übersichtlich als vier Ordner mit den Namen der Systemprüfung.

## Folgen

- Bestehende Daten unter den XDG-Orten werden nicht verschoben; wer sie weiter nutzen will, verschiebt sie selbst oder setzt die Variablen.
