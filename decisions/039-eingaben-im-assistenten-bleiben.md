# E-039 — Eingaben im Assistenten bleiben erhalten

- **Datum:** 17.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Grundsatz); Einzelheiten von Claude
- **Betrifft:** START-003/AK10

## Anlass

„Ändern“ verwarf die Auswahl des Schritts und aller folgenden. Der Auftraggeber musste nach jedem Blick zurück alles neu eingeben.

## Entscheidung

Auswahl und Eingaben bleiben erhalten, bis der Benutzer ein weiteres Modell einrichtet oder die Seite neu lädt.

Einzelheiten (Claude):

- Ein Schritt lässt sich öffnen und ohne Änderung wieder verlassen. Spätere Schritte sind nur dann wieder offen, wenn ihr Ergebnis nicht mehr gilt: Eine andere Engine oder ein anderes Modell öffnet den Schritt „Template“.
- Ein Template aus demselben Durchgang wird geändert, nicht verdoppelt. Seine Einstellungen werden nur ersetzt, wenn andere Startwerte oder eine andere Engine gewählt sind.
- Was der Benutzer selbst eingetragen hat, bleibt auch nach einem anderen Modell stehen; nur unveränderte Vorschläge folgen dem Modell.

## Begründung

Wer zurückgeht, will etwas nachsehen oder eine Angabe ändern, nicht von vorn anfangen. Eine verworfene Auswahl macht den Blick zurück zur Falle.

## Verworfene Alternativen

- **Nach dem Speichern immer ein neues Template anlegen:** Der Modellname ist dann schon vergeben, und halbfertige Templates sammeln sich an.
- **Eingaben über das Neuladen der Seite hinweg behalten:** Engine, Modellordner und Templates sind dann ohnehin gespeichert; verloren geht höchstens eine Auswahl.

## Folgen

- Neues Akzeptanzkriterium START-003/AK10; Spec v1.12 §4 nennt es.
- Der Zustand des Assistenten liegt in der Oberfläche und geht beim Neuladen der Seite verloren.
