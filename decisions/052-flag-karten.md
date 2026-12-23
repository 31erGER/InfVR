# E-052 — Flag-Karten: kompakt, lesbar, mit ?-Erklärung

- **Datum:** 23.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag, Defaults vom Auftraggeber am 23.12.2026 bestätigt)
- **Betrifft:** `frontend/src/views/ParamRow.svelte`, `frontend/src/lib/params.ts`, `frontend/src/views/ParamRow.test.ts`, `frontend/src/ui/Shell.test.ts`

## Anlass

Die Flag-Einträge in den Gebrauchsfall-Gruppen (`ParamRow`) waren zu hoch: Der volle, oft mehrzeilige Hilftext der Engine stand immer sichtbar unter dem rohen Flag-Namen (`--max-model-len`). Der Auftraggeber verlangte am 23.12.2026 eine kompakte Karte mit lesbarem Namen, Original-Flag, Ein-Satz-Zusammenfassung und einer aufklappbaren Vollerklärung (Beispiele, Wirkung, Empfehlung).

## Entscheidung

- **Karte = `ParamRow`:** Die neue Oberfläche (`Params.svelte`) und der alte Editor (`Editor.svelte`) nutzen dieselbe Komponente; die Änderung wirkt in beiden, ohne dass die Aufrufer etwas ändern müssen.
- **Ableitung statt Erfindung:** Es gibt keine geprüften Daten zu lesbaren Namen, Zusammenfassungen oder Empfehlungen je Flag. Alles wird aus dem bereits geladenen `ParamDef` abgeleitet: Name per mechanischer Token-Titelsetzung (`--max-model-len` → „Max Model Len"), Zusammenfassung als erster Satz des Hilftexts (typbezogene Angabe ohne Hilftext), Beispiele aus Werttyp und Standard. `recommendation` ist immer `null`; ohne Empfehlung nennt die Karte den Standard der Engine mit seiner Wirkung. Keine Übersetzung, keine erfundenen Wertebereiche.
- **`?`-Button statt Hover:** Die Vollerklärung öffnet per Klick (×, Esc, Klick von außen schließen, Fokus zurück), nicht per Hover — tastatur- und berührungstauglich. Der Hilftext erscheint weiterhin wörtlich (FLAG-004/AK1), nur nicht mehr immer sichtbar; der Test wurde entsprechend verschoben, nicht gelöscht.
- **Layout:** Kopfzeile mit lesbarem Namen, kopierbarem Original-Flag, Badges, `Standard:` und `?`; darunter die Zusammenfassung auf eine Zeile gekappt. Bedienelement, Stern, Zurücksetzen, Geheime Werte und Filterwirkung bleiben unverändert.
- **Umsetzung:** Reine Helfer `humanizeFlagName`, `flagSummary`, `flagExamples`, `flagInfo` in `frontend/src/lib/params.ts` mit Unit-Tests; Komponente und Popover-Zustand lokal in `ParamRow.svelte` (kein neuer Store, kein `localStorage`).

## Begründung

- Ableitung aus dem `ParamDef` hält jede Flag-Karte ehrlich: Was die Engine nicht sagt, wird nicht behauptet; die Standard-zu-Empfehlung-Alternative wurde vom Auftraggeber ausdrücklich als Rückfall akzeptiert.
- Klick statt Hover vermeidet, dass Tastatur- und Touch-Benutzer die Erklärung nicht erreichen; der Fokus-Rücksprung hält die Tastaturführung vorhersehbar.
- Lokaler Popover-Zustand vermeidet neue globale Zustände für eine reine Anzeige-Funktion.

## Verworfene Alternativen

- **Kurierte Texte in den Overlay-Daten:** Sprachlich besser, aber Hunderte Einträge je Engine ohne geprüfte Quelle — gegen die Projektregel „nicht raten" und als eigenes Vorhaben mit Quellenprüfung sinnvoller (offen, s. u.).
- **Hover-Popover:** Verworfen wegen fehlender Tastatur-/Touch-Unterstützung und ungewolltem Aufklappen.
- **Deutsche Übersetzung der Flag-Namen:** Keine Übersetzungsquelle; verworfen. Das Original-Flag bleibt die kopierbare Identifikation.

## Folgen

- `FLAG-004/AK1` prüft den Hilftext jetzt nach dem Öffnen des `?`-Popovers.
- Neue Tests `E-052` in `params.test.ts`, `ParamRow.test.ts` und `Shell.test.ts`.
- Keine Änderung an Preset-Format, Rust-Code oder Overlay-Daten.

## Offen

- Geprüfte Kuratierung von Zusammenfassungen und Empfehlungen je Flag in den Overlay-Daten (mit Quelle je Eintrag), falls der Auftraggeber sie beauftragt.
- Bestätigung des Auftraggebers, ob die `?`-Erklärung auch im alten Editor (`Editor.svelte`) gewünscht ist (sie ist dort durch die gemeinsame Komponente bereits sichtbar).