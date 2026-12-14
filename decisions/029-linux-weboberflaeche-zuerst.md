# E-029 — Linux, Weboberfläche und volle Funktion des Dienstes zuerst; Übriges ins Backlog

- **Datum:** 14.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** DIST-007, ENG-031, DL-010, ENG-010, DIST-020 (native Anwendung); E-028; `backlog.md`, CLAUDE.md

## Anlass

E-028 hielt fest, dass Phase 13 auf drei Wahlen des Auftraggebers wartet: Bauumgebung für macOS und Windows, erste entfernte Laufzeitumgebung, llama.cpp ja oder nein.

## Entscheidung

- **Absolute Priorität:** Linux, eine benutzbare Weboberfläche (Server-Modus) und die volle Funktion des Dienstes. Ziel des nächsten Stands: Der Auftraggeber holt ihn auf seinen Linux-Rechner und startet dort einen Server mit vLLM und Paiton und einen mit Radiance.
- **Ins Backlog**, später nachgezogen:
  - macOS und Windows (DIST-007),
  - die native Desktop-Anwendung über die Hülle hinaus (DIST-020, Details) und native Anwendungen für weitere Betriebssysteme,
  - llama.cpp als weitere Engine (ENG-031) samt geteilter GGUF-Dateien (DL-010).
- Die Desktop-Pakete für Linux (`.deb`, AppImage) bleiben, wie sie sind, und laufen in der Gesamtprüfung weiter mit.

## Begründung

Aussage des Auftraggebers vom 14.12.2026: Erst wenn Linux, Weboberfläche und Funktion tragen, wird weiter iteriert.

## Verworfene Alternativen

- **Phase 13 wie geplant:** vom Auftraggeber zurückgestellt.

## Folgen

- DIST-007, ENG-031 und DL-010 erhalten in `req/18` den Status „zurückgestellt“ und stehen in `backlog.md`.
- E-028 ist damit erledigt: Phase 13 entfällt vorerst.
- Vor den Tests des Auftraggebers wird geprüft, welche Funktionen des Dienstes noch keine Bedienung in der Weboberfläche haben, und der Weg „Server mit Paiton und mit Radiance starten“ unter Linux wird durchgegangen.

## Offen

- ENG-010 (Laufzeitumgebungen über SSH und im Linux-Subsystem von Windows) hat der Auftraggeber nicht genannt. Claude ordnet es ebenfalls dem Backlog zu: Das Linux-Subsystem gehört zu Windows, und für den Test mit vLLM, Paiton und Radiance auf dem eigenen Rechner ist keine entfernte Laufzeitumgebung nötig. Bestätigung offen.
