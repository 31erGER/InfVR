# E-021 — Container-Variante von Radiance zurückgestellt

- **Datum:** 13.12.2026
- **Status:** ersetzt durch E-036
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** Spec v1.10 §4; Rezept `radiance-recipe.toml`; ENG-025 bis ENG-028

## Anlass

Spec v1.10 §4 verlangt, die Optionen des Radiance-Containers (Geräte, Gruppen, weitere) aus den Compose-Dateien des Repositories zu übernehmen. Diese waren am 13.12.2026 nicht lesbar; das Repository zu klonen hieße, ohne ausdrückliche Zustimmung etwas aus dem Netz zu laden.

## Entscheidung

Das Rezept von Radiance bekommt in Phase 10 keine Variante `container`. Die Laufzeit „Container“ ist allgemein umgesetzt und an der simulierten Engine sowie an Paiton geprüft; Radiance läuft weiter als lokales Programm (ENG-023). Die Variante folgt, sobald die Compose-Dateien gelesen sind; dann genügt ein Eintrag im Rezept.

## Begründung

- Angaben zu Engines werden nicht geraten (CLAUDE.md); ohne die Compose-Dateien wären Geräte und Optionen geraten.
- Adapter und Laufzeit brauchen für Radiance im Container keinen weiteren Code; dass der Adapter für beide Laufzeiten denselben Befehl liefert, ist getestet (ENG-027/AK4).

## Verworfene Alternativen

- **Optionen von Paiton übernehmen:** Beide nutzen ROCm, aber Einhängepunkte und Konfiguration unterscheiden sich; ungeprüft.

## Folgen

- Spec v1.10 §10 führt den Punkt weiter als offen.
- Der Eintrag `radiance-image` der Empfehlungsliste bleibt beziehbar; ein geladenes Image kann über `engines.register` als Installation eingetragen werden.

## Offen

- Compose-Dateien (`tp1.yaml`) lesen, Variante `container` ins Rezept aufnehmen, Solldatei erzeugen.
