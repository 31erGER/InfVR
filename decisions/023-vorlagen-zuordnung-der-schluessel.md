# E-023 — Vorlagen: Zuordnung der Schlüssel und Wahl der Variante

- **Datum:** 13.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** CMD-009; Spec v1.10 §6; `crates/core/src/template.rs`; Vorlagen unter `crates/adapters/assets/vorlagen/`

## Anlass

Vorlagen nennen Werte unter dem Namen, den die Engine verwendet (`max-model-len`, `--weights`). Das Schema führt Parameter je Abschnitt; bei Radiance gibt es den wiederholbaren Abschnitt je Modell. Offen war, wie ein Name aus der Vorlage einem Parameter zugeordnet wird, ohne dass das Programm Wissen über eine Engine enthält.

## Entscheidung

- Ein Schlüssel der Vorlage wird in dieser Reihenfolge gesucht: oberste Ebene unter dem Namen, dann mit vorangestelltem `--`, dann im wiederholbaren Abschnitt (Exemplar mit dem Modellnamen der Vorlage), dann in den übrigen Abschnitten. Gelingt das nicht, erscheint der Schlüssel als „nicht zugeordnet“ und wird nicht gesetzt.
- Der Platzhalter `{model_path}` wird durch den Pfad der geladenen Datei des zugehörigen Eintrags ersetzt; fehlt sie, bleibt der Wert ungesetzt mit Hinweis.
- Die Variante wird nach dem Bildschirm an der gewählten GPU gewählt (`display_on_gpu`, `gpu_headless`). Die gewählte GPU nennt der Aufruf als Karte des sysfs (`card1`); ohne Angabe gilt die einzige Karte mit Anschlüssen. Ist der Bildschirm nicht ermittelbar, bleiben die Werte, die von der Variante abhängen, ungesetzt; das Ergebnis nennt sie und den Grund (CMD-009/AK3).
- Werte, die die Vorlage als vorläufig nennt, stehen am Preset unter `provisional`; ändert der Benutzer einen solchen Wert, entfällt der Vermerk beim Speichern.

## Begründung

- Die Zuordnung ist allgemein und gilt für jede Engine; das Wissen bleibt in den Vorlagen (E-008).
- Bei Unklarheit nichts zu setzen vermeidet geratene Speicherwerte; der Benutzer sieht, welche Werte fehlen.

## Verworfene Alternativen

- **Pfade im Schema-Format in der Vorlage (`abschnitt.schlüssel`):** genauer, aber die Vorlagen würden vom Aufbau des Schemas einer Engine-Version abhängen.

## Folgen

- Die Vorlagen nennen nur Namen der Engine; Solldateien unter `crates/adapters/tests/fixtures/soll/vorlage-*.txt` halten das Ergebnis fest.
