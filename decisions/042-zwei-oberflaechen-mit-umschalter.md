# E-042 — Neue Oberfläche neben der bisherigen, mit Umschalter

- **Datum:** 17.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (neue Oberfläche, Umschalter in den Einstellungen); Einzelheiten von Claude
- **Betrifft:** UI-011, UI-012, UI-013; schränkt UI-002, UI-003 und UI-010/AK3 auf die bisherige Oberfläche ein; Spec v1.13

## Anlass

Auftraggeber am 17.12.2026: Die Oberfläche wirkt zusammengewürfelt. Gewünscht sind ein neuer Bedienablauf und ein neues Aussehen nach einem mitgelieferten Beispielbild, in Hell und Dunkel, dazu in den Einstellungen ein Umschalter zwischen aktuellem und neuem Frontend.

## Entscheidung

- Beide Oberflächen liegen im selben Paket. Die Wahl ist eine Einstellung des Dienstes (`interface`, Werte `new` und `classic`), wie das Erscheinungsbild.

Einzelheiten (Claude):

- Vorgabe ist die neue Oberfläche.
- Beide nutzen dieselbe Schnittstelle, denselben Zustand (`store`) und dieselben kleinen Bausteine (Dialoge, Parameterzeile, Schritte des Assistenten). Neu sind Rahmen, Ansichten und Farbdefinition.
- Die bisherige Oberfläche wird nicht weiterentwickelt, außer um Fehler zu beheben oder eine neue Funktion des Dienstes erreichbar zu halten. Nach der Abnahme der neuen fällt sie weg, samt Umschalter.

## Begründung

Der Umschalter erlaubt den Vergleich am laufenden System, ohne dass ein Server endet. Läge die Wahl nur im Browser, zeigten Desktop-App und Browser desselben Dienstes Verschiedenes; das Erscheinungsbild ist aus demselben Grund beim Dienst gespeichert (UI-001/AK4).

## Verworfene Alternativen

- **Nur ein neues Farbschema über dem alten Aufbau:** Der Ablauf war der größere Teil der Kritik.
- **Zwei getrennt gebaute Oberflächen:** doppelter Bau, doppelte Schnittstelle, kein Wechsel ohne Neuladen.

## Folgen

Bis zum Wegfall der bisherigen Oberfläche braucht eine neue Funktion unter Umständen zwei Stellen. Die Einstellung und ihre Tests verschwinden mit ihr.
