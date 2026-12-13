# E-010 — Empfohlene Downloads heben das Nicht-Ziel „kein Modell-Download" teilweise auf

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Steering-Brief §4)
- **Betrifft:** DL-001 bis DL-009, UI-007; DIST-005, PROC-010; CLAUDE.md („Nicht-Ziele", „Lokal und privat"); `req/19`; Spec v1.10 §7, §8

## Anlass

Der Brief verlangt eine gepflegte Liste empfohlener Images, Repositories und Modelldateien samt Download-Verwaltung mit Fortschritt und Abbruch. Bisher gilt als Nicht-Ziel: keine Modellsuche, kein Modell-Download durch die App; Modelle lädt höchstens die Engine selbst.

## Entscheidung

- Die App führt eine **Empfehlungsliste** und lädt deren Einträge auf ausdrückliche Aktion des Benutzers.
- Das Nicht-Ziel **„keine Modellsuche" bleibt**: Es gibt keine Suche in fremden Verzeichnissen und keinen Download beliebiger Modelle.
- Geladen wird mit vorhandenen Werkzeugen (Container-Laufzeit, `hf`, `git`), nicht mit eigenem Code.

## Begründung

Der Weg vom leeren Rechner zum laufenden Modell besteht sonst aus Befehlen, die der Benutzer aus mehreren Anleitungen zusammensuchen muss. Die Liste ist klein, gepflegt und nennt zu jedem Eintrag die Quelle.

## Verworfene Alternativen

- **Nur Verweise anzeigen, nichts laden:** erfüllt den Brief nicht; als Art `manual_only` bleibt es für einzelne Einträge möglich.
- **Vollwertige Modellsuche wie in LM Studio:** bleibt ausgeschlossen.

## Folgen

- Der Grundsatz „lokal und privat" gilt weiter: keine Verbindung ohne Aktion des Benutzers, vor dem Bezug werden Quelle, Größe und Ziel genannt, Zugangstoken kommen aus dem Schlüsselbund (DL-008).
- Um Verwechslung mit dem bestehenden Modellkatalog (Modelle auf dem Datenträger, MDL-003 bis MDL-017) zu vermeiden, heißt die neue Liste **Empfehlungsliste**, die Ansicht „Empfehlungen".

## Einzelheiten

Vorschläge von Claude, vom Auftraggeber am 13.12.2026 bestätigt:

- Die Liste ist eine TOML-Datei wie die Rezepte, nicht JSON; der Brief nennt `catalog/recommended.json` als Beispiel.
- Der Fortschritt von Dateien wird aus der Größe am Zielort gemessen, nicht aus der Ausgabe des Werkzeugs gelesen.
- Höchstens ein Download läuft gleichzeitig.
- Einträge für llama.cpp und llama-swap fehlen in der mitgelieferten Liste (E-012, E-006).
