# E-001 — Weboberfläche zuerst, native Anwendung später

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** DIST-018, DIST-019, DIST-020; DIST-001, DIST-002, DIST-009, DIST-010 (nachrangig); Spec v1.8 §3; CLAUDE.md

## Anlass

Der Auftraggeber am 13.12.2026: „Ich bin mittlerweile eher davon überzeugt, dass wir uns beim Frontend auf ein Webfrontend konzentrieren sollten und erst später eine native App daraus machen sollten. Schon alleine, damit ich Änderungen schneller sehe und wir etwas unabhängiger sind. Langfristig bleibt die Anforderung aus Performancegründen aber bestehen."

## Entscheidung

Neue Funktionen werden zuerst für den Server-Modus gebaut und dort abgenommen: ein Programm ohne Fenster (`infvr-server`), die Oberfläche läuft im Browser. Die Desktop-Pakete (`.deb`, AppImage, Hülle `crates/app-tauri`) bleiben im Projekt, werden bis zu einer eigenen Phase aber nicht erweitert und sind keine Bedingung für die Abnahme einer Phase. Die native Anwendung bleibt ein Ziel und wird in Phase 12 nachgezogen.

## Begründung

- Änderungen sind im Browser sofort sichtbar; der Bau der Pakete und ihre Prüfung unter Xvfb kosten je Durchlauf viel Zeit.
- Die Oberfläche ist schon heute dieselbe für Browser und Fenster (DEV-002); der Server-Modus ist seit Phase 5 vorhanden (DIST-012).
- Das Projekt hängt für den Fortschritt nicht mehr an WebKitGTK und Tauri.

## Verworfene Alternativen

- **Desktop-Pakete in jeder Phase mitziehen:** verdoppelt den Prüfaufwand, ohne dass der Auftraggeber sie derzeit nutzt.
- **Hülle aus dem Projekt entfernen:** widerspricht dem langfristigen Ziel; der spätere Wiedereinstieg wäre teurer als das Mitbauen.

## Folgen

- Die Oberfläche bleibt eine Codebasis und spricht weiter nur über die Transportschnittstelle mit dem Dienst (DEV-002/AK1). Die Hülle baut weiter mit und ihre Tests ohne Fenster laufen in Stufe 1, damit sie nicht verfällt.
- `tools/package.ps1` läuft nur noch auf Wunsch und in Phase 12.
- Der Server-Modus wird auch ohne Container als eigenständiges Programm ausgeliefert (DIST-019), weil Engines im Container vom Rechner aus gestartet werden müssen (E-009).
- Die Leistungsziele (DIST-006) werden in Phase 12 für beide Wege gemessen.
