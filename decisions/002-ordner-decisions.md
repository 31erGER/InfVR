# E-002 — Entscheidungen werden im Ordner `decisions` geführt

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** DEV-008; `decisions/README.md`, `decisions/_tools/build-index.ps1`; CLAUDE.md

## Anlass

Der Auftraggeber am 13.12.2026: „Außerdem muss ab jetzt ein decisions-Ordner geführt werden, wo alle Entscheidungen dokumentiert werden."

## Entscheidung

Jede Entscheidung zu Umfang, Architektur, Technik und Vorgehen steht als eigene Datei in `decisions/`, nach der Vorlage und den Regeln der dortigen README. Ein Skript prüft die Dateien und erzeugt den Index.

## Begründung

Bisher standen Entscheidungen verstreut in `req/18` (Präzisierungen, Abweichungen), in den Specs und in Commit-Nachrichten. Wer wissen wollte, warum etwas so ist, musste suchen. Mit der Nachsteuerung kommen viele Entscheidungen auf einmal hinzu, ein Teil davon als Vorschlag, der noch bestätigt werden muss; das braucht einen Ort mit Status.

## Verworfene Alternativen

- **Weiter in `req/18` führen:** Die Datei ist schon sehr lang; ein Status je Entscheidung und eine Liste offener Bestätigungen passen dort nicht hinein.
- **Ältere Entscheidungen nachtragen:** Viel Aufwand ohne neuen Inhalt; „ab jetzt" genügt. Die README verweist auf die alten Stellen.

## Folgen

- Claude legt eine Datei an, sobald eine Wahl mit Folgen getroffen wird, auch für eigene Vorschläge (Status `vorgeschlagen`).
- Nach jeder Änderung im Ordner läuft `pwsh decisions/_tools/build-index.ps1`.
- CLAUDE.md nennt die Regel unter „Arbeitsregeln für Claude".
