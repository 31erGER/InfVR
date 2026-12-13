# E-016 — Warten auf GPU-Speicher im Zustand „prüft“, Takt 250 ms

- **Datum:** 13.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** PROC-014/AK6, RES-003/AK3, Spec v1.9 §6, `crates/daemon/src/supervisor.rs`, `crates/daemon/src/app/release.rs`

## Anlass

PROC-014/AK6 verlangte während des Wartens auf freien GPU-Speicher den Zustand „startet“ mit einem Vermerk; Spec v1.9 §6 schließt zugleich einen neuen Zustand im Modell nach PROC-003 aus. Der Zustand „startet“ (`Starting`) setzt dort einen laufenden Prozess mit Prozesskennung voraus, den es vor dem Start gerade nicht gibt. Außerdem fragt Spec v1.9 §6 die Telemetrie alle 250 ms ab, RES-003/AK3 erlaubt höchstens eine Abfrage je Sekunde.

## Entscheidung

1. Das Warten ist ein Schritt des Supervisors zwischen der Prüfung vor dem Start (PROC-007) und dem Start des Prozesses. Der Server bleibt dabei im Zustand „prüft“ (`Inspecting`); der Vermerk „wartet auf GPU-Speicher“ und danach Dauer und Werte stehen als Zeilen des Dienstes in der Terminalausgabe. Ein Stopp während des Wartens bricht den Start ab.
2. Während des Wartens fragt der Dienst die Telemetrie alle 250 ms ab; RES-003/AK3 erhält dafür eine Ausnahme wie schon AK7. Die Grundlast liest er bei jedem Start einmal, auch beim ersten.
3. Scheitert ein Start vor dem Prozess (PROC-007, PROC-014), erhalten wartende Anfragen am Modell-Endpunkt die Meldung des Supervisors statt „die Engine hat sich beendet“.
4. Für Tests liest der Dienst die Telemetrie wahlweise aus einer Datei (`--telemetry file:<pfad>`, JSON-Liste mit `index`, `used_mib`, `total_mib`, `busy_pct`), die bei jeder Abfrage neu gelesen wird.

## Begründung

„prüft“ ist bereits der Zustand vor dem Prozess, der Modell-Endpunkt behandelt ihn als „startet, nicht bereit“, und die Oberfläche zeigt ihn als laufend. So entsteht kein neuer Zustand und keine Prozesskennung ohne Prozess. 250 ms halten die Verzögerung eines Wechsels klein; die Abfrage läuft nur während eines Starts und ist bei AMD ein Lesen in sysfs.

## Verworfene Alternativen

- `Starting` mit der Prozesskennung 0 und der Stufe „wartet auf GPU-Speicher“: verletzt die Bedeutung des Zustands; Wächter und Oberfläche würden einen Prozess erwarten.
- Ein neuer Zustand „wartet“: von Spec v1.9 §6 ausgeschlossen, ändert PROC-003 und die Oberfläche.
- Warten vor dem Aufruf des Supervisors: Der Zustand bliebe „untätig“, ein zweiter Start wäre möglich.
- Takt 1 s nach RES-003/AK3: verzögert jeden Wechsel um bis zu eine Sekunde ohne Nutzen.

## Folgen

PROC-014/AK6 und RES-003/AK3 sind angepasst, Spec v1.9 §6 ebenso. Die simulierte Quelle aus einer Datei steht den Tests von GW-022 ebenfalls zur Verfügung.
