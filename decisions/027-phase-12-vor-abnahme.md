# E-027 — Phase 12 auf eigenem Zweig vor der Abnahme der Ansichten

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, Übernahme nach `main` am 14.12.2026 freigegeben)
- **Betrifft:** DIST-020, DIST-018/AK4, DIST-006; Spec v1.11 §4; `tools/check-freigabe.sh`, `crates/app-tauri`

## Anlass

Spec v1.11 §4 und DIST-020 ziehen die Desktop-Pakete nach, „sobald die Ansichten der Phase 11 im Server-Modus abgenommen sind“. Diese Abnahme an Bildschirmfotos steht nach E-026 noch aus. Der Auftraggeber ist abwesend und hat angewiesen, nach Phase 11 selbstständig weiterzumachen.

## Entscheidung

- Phase 12 wird auf dem Zweig `phase-12-desktop` umgesetzt und geprüft. Der Zweig wird gepusht, aber erst nach der Abnahme der Ansichten (E-026) in `main` übernommen.
- Auf dem Zweig gilt Phase 12: `tools/test.sh` setzt `PHASE=12`, und `tools/check-freigabe.sh` lässt Änderungen der Hülle ab Phase 12 zu (DIST-018/AK4 gilt „bis Phase 12“).
- Die Hülle bekommt nur, was die Oberfläche der Phasen 9 bis 11 in der Web-Ansicht der Desktop-App braucht und im Browser von selbst hat. Alles Übrige reicht sie schon heute unverändert an den Dienst durch.

## Begründung

- Die Hülle reicht jeden Befehl und jedes Ereignis des Dienstes ohne Liste durch; die neuen Funktionen der Phasen 9 bis 11 laufen deshalb ohne Änderung an ihr. Was Phase 12 bleibt, ist überwiegend Nachweis (Abnahmetests gegen die Hülle, Paketbau, Messung) und hängt nicht vom Ergebnis der Abnahme ab.
- Ändert der Auftraggeber an den Ansichten etwas, betrifft das die Oberfläche, die Hülle und Paketbau unverändert übernehmen; der Zweig wird dann neu auf `main` gesetzt und erneut geprüft.

## Verworfene Alternativen

- **Auf die Abnahme warten:** entspricht der Spec wörtlich, hält aber bis zur Rückkehr des Auftraggebers an.
- **Phase 12 direkt in `main`:** stellte die Desktop-Pakete vor der Abnahme als fertig dar.

## Folgen

- `main` bleibt bei Phase 11; der Zweig `phase-12-desktop` trägt Phase 12.
- Nach der Abnahme: Zweig auf `main` setzen, Gesamtprüfung und `tools/package.ps1`, dann übernehmen.

## Einzelheiten

- 14.12.2026: Ansichten abgenommen (E-026); der Zweig `phase-12-desktop` geht unverändert nach `main`, da `main` seit dem Abzweig nur die Korrektur `2a2f699` enthält, auf der der Zweig schon aufbaut.
