# E-028 — Phase 13 beginnt erst nach Abnahme und Wahl des Auftraggebers

- **Datum:** 13.12.2026
- **Status:** ersetzt durch E-029
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** ENG-010, ENG-031, DIST-007, DL-010; Spec v1.8 §5; E-012, E-026, E-027

## Anlass

Der Auftraggeber hat angewiesen, nach Phase 11 selbstständig mit den folgenden Phasen weiterzumachen. Phase 12 liegt auf dem Zweig `phase-12-desktop` (E-027). Zu prüfen war, ob Phase 13 ebenso ohne ihn beginnen kann.

## Entscheidung

Phase 13 beginnt nicht selbstständig. Sie wartet auf die Abnahme der Ansichten der Phase 11 (E-026), die Übernahme der Phase 12 nach `main` (E-027) und auf die folgenden Wahlen des Auftraggebers:

1. **DIST-007 (macOS, Windows):** Wo die Pakete gebaut werden. Rust läuft in diesem Projekt nur im Linux-Container; ein `.dmg` entsteht nur auf macOS, ein `.msi` nur mit WiX unter Windows. Möglich wären etwa Bau-Rechner bei GitHub Actions; das ist ein Netzdienst außerhalb des Projekts.
2. **ENG-010 (SSH, Linux-Subsystem):** Welche Laufzeitumgebung zuerst und wie die Anmeldung geht (SSH-Agent des Benutzers, Schlüssel im Schlüsselbund), ob GPU-Werte und Freigabe des GPU-Speichers (PROC-014) auch entfernt gelten sollen. Den Container-Weg gibt es seit Phase 10 (ENG-025).
3. **ENG-031 und DL-010 (llama.cpp):** Ob sie überhaupt kommen. Für den Adapter muss eine Installation von `llama-server` geladen werden, um die Hilfeausgabe zu belegen; das ist ein Download, der eine ausdrückliche Zustimmung braucht. „Kein Vulkan im MVP“ (CLAUDE.md) und E-012 stehen dem bis dahin entgegen.

## Begründung

- Jeder Punkt der Phase 13 hängt an etwas, das nur der Auftraggeber geben kann: eine Bauumgebung außerhalb des Containers, eine Wahl mit Folgen für Sicherheit und Datenmodell oder die Zustimmung zu einem Download.
- Phase 13 baute auf zwei noch nicht abgenommenen Ständen auf (E-026, E-027). Ändert der Auftraggeber dort etwas, wäre die Arbeit doppelt.
- DL-010 allein ergäbe nach E-012 Downloads ohne Engine, die sie lädt.

## Verworfene Alternativen

- **DL-010 vorziehen:** ohne Prüfung an Hardware möglich, aber ohne ENG-031 ohne Nutzen (E-012).
- **ENG-010 mit SSH nach eigener Wahl beginnen:** legte Anmeldung und Datenmodell fest, ohne dass der Auftraggeber gewählt hat.

## Folgen

- Die selbstständige Arbeit endet mit Phase 12 auf dem Zweig `phase-12-desktop`.
- Nach Rückkehr des Auftraggebers: Abnahme der Ansichten an den Bildschirmfotos, Übernahme der Phase 12, Wahl zu den drei Punkten oben.

## Einzelheiten

- 14.12.2026: Ansichten abgenommen (E-026), Phase 12 nach `main` übernommen (E-027). Offen bleiben die drei Wahlen oben.

## Offen

- Bauumgebung für DIST-007, erste entfernte Laufzeitumgebung für ENG-010, Zustimmung oder Absage zu ENG-031.
