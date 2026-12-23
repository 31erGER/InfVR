# E-051 — Flags als Favoriten in der Gruppen-Navigation

- **Datum:** 23.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag, Defaults vom Auftraggeber am 23.12.2026 bestätigt)
- **Betrifft:** `frontend/src/ui/Params.svelte`, `frontend/src/lib/params.ts`, `frontend/src/views/ParamRow.svelte`, `frontend/src/ui/Shell.test.ts`

## Anlass

Die Gruppen-Navigation (E-050) beantwortet „Wo ist das Flag?", aber nicht „Welche Flags will ich immer griffbereit haben?". Der Auftraggeber verlangte am 23.12.2026, dass jedes Flag als Favorit markierbar ist und die Markierten als eigener Abschnitt ganz oben in der Navigation gesammelt werden — als Duplikat der bestehenden Gruppen.

## Entscheidung

- **Nur die neue Oberfläche:** Der Stern steht auf jeder `ParamRow` in `Params.svelte` (flache und Exemplar-Parameter). Der bisherige Editor (`Editor.svelte`) bleibt unverändert; `ParamRow` trägt die Markierung nur, wenn der Aufrufer sie über optionale Props übergibt.
- **Duplikat, kein Ableger:** Die Favoriten-Ansicht rendert dieselben `ParamRow`s mit denselben `editor.set`/`editor.reset`-Schließungen. Werte, Standards und „geändert"-Zählung sind identisch; die Originalgruppen behalten ihre Zähler. Die Kopfzahl „geändert" zählt Favoriten nicht doppelt.
- **Speicherort und Schlüssel:** Browserweit in `localStorage` (`infvr.favorites`), geteilt über alle Templates — wie der „alle"-Umschalter. Schlüssel ist `engineId::flagSchlüssel` mit dem vollen Schlüssel, also gilt eine Markierung nur für ihre Engine und für Exemplare einzeln (`models[qwen].temp` ≠ `models[other].temp`). Beschädigter Speicher gilt als keine Markierungen.
- **Filterwirkung:** Der Abschnitt wird aus den bereits gefilterten Gruppen und Exemplar-Blöcken abgeleitet: Suche, „nur geänderte" und „alle" wirken wie auf jede andere Gruppe; ohne sichtbare Markierung taucht der Abschnitt nicht auf. Er übernimmt beim Öffnen nicht die Auswahl, sondern steht nur ganz oben.
- **Umsetzung:** Reine Helfer und der synthetische Abschnitt in `buildGroupNav()` (`frontend/src/lib/params.ts`, mit Unit-Tests); Zustand und Persistenz in `Params.svelte`; UI-Test in `Shell.test.ts`.

## Begründung

- Der Favoriten-Abschnitt beantwortet „Was schaue ich immer zuerst?" ohne die Gruppenordnung (E-048) anzutasten; Duplikat statt Verschieben hält die Zuordnung ehrlich.
- Ableitung aus den gefilterten Eingaben vermeidet eine zweite Filterlogik und garantiert, dass Favoriten niemals Experten-Flags durch die Stufung hindurch zeigen.
- Engine- und Exemplar-Schlüssel verhindern, dass eine Markierung an einer Engine oder einem Modell-Exemplar an der falschen Stelle auftaucht.

## Verworfene Alternativen

- **Markierungen im Preset speichern:** Die Favoriten wären dann je Template verschieden und müssten über das Dateiformat laufen; verworfen, weil der Wunsch browserweite Bequemlichkeit ist, keine Preset-Eigenschaft.
- **Favoriten umstufen (Staging umgehen):** Markierte Experten-Flags ohne „alle" zu zeigen, würde die Stufung (FLAG-013) unterlaufen; verworfen.
- **Auch im alten Editor:** Er hat keine Navigation, in die die Favoriten gehört hätten; verworfen (Bestätigung durch den Auftraggeber).

## Folgen

- Neuer UI-Test `E-051` in `Shell.test.ts` prüft Markieren, Duplikat-Edit, Engine-Scope und Entfernen.
- Keine Änderung an Preset-Format, Rust-Code oder Overlay-Daten.

## Offen

- Bestätigung des Auftraggebers, ob der alte Editor (`Editor.svelte`) später ebenfalls Favoriten erhalten soll.