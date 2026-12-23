# E-053 — ?-Erklärung: ausführlich und strukturiert

- **Datum:** 23.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag, Defaults vom Auftraggeber am 23.12.2026 bestätigt)
- **Betrifft:** `frontend/src/views/ParamRow.svelte`, `frontend/src/lib/params.ts`, `frontend/src/ui/Params.svelte`, `frontend/src/views/Editor.svelte`, `frontend/src/views/ParamRow.test.ts`, `frontend/src/ui/Shell.test.ts`

## Anlass

Die `?`-Erklärung aus E-052 war noch dünn: ein roher Hilftext-Absatz, eine nackte Beispiel-Liste und zwei Wertzeilen. Der Auftraggeber verlangte am 23.12.2026 eine deutlich ausführlichere und besser strukturierte Beschreibung beim Anklicken von `?`.

## Entscheidung

- **Struktur statt Erfindung:** Die Erklärung ist in sieben Abschnitte gegliedert — *Auf einen Blick*, *Gebrauchsfall*, *Was es bewirkt*, *So wird es verwendet*, *Standard & aktueller Wert*, *Hinweise*, *Empfehlung* — aber jeder Satz wird weiterhin nur aus dem geladenen `ParamDef` (Name, Aliasse, Werttyp, Standard, Hilftext) und dem Gebrauchsfall-Hinweis der Gruppe abgeleitet. Beispielhinweise ordnen Werte nur dem Standard oder dem Werttyp zu („doppelt so groß wie der Standard“, „gültiger Auswahlwert“); sie behaupten nie, ein Wert sei besser.
- **Gebrauchsfall als Kontext:** `ParamRow` erhält die optionalen Props `contextTitle`/`contextHint`. Die neue Oberfläche übergibt den Titel und den Hinweis der gewählten Gruppe (bei Exemplar-Blöcken der Untergruppe, bei Favoriten nichts), der alte Editor den Gruppentitel und den Hinweis bzw. nur den Abschnittsnamen. Der Abschnitt erscheint nur, wenn Kontext vorhanden ist.
- **Absätze wörtlich:** Der Hilftext wird an Leerzeilen in Absätze zerlegt; der Wortlaut jedes Absatzes bleibt unverändert (FLAG-004/AK1). Ohne Hilftext steht die Angabe, dass die Engine das Flag nicht beschreibt.
- **Komprimierte Karte unverändert:** Kopfzeile, Ein-Satz-Zusammenfassung, Bedienelement, Stern, Zurücksetzen und das Schließen über ×, Esc oder Klick von außen bleiben wie in E-052. Das Panel bleibt eine inline ausklappende Fläche (UI-002/AK3 verbietet Schatten in Ansichten).
- **Umsetzung:** Reine Helfer `flagTypeLabel`, `flagInputHint`, `flagHelpParagraphs`, `flagExampleNotes` und ein erweitertes `flagInfo` in `frontend/src/lib/params.ts` mit Unit-Tests; Darstellung in `ParamRow.svelte`; Kontextübergabe in `Params.svelte` und `Editor.svelte`.

## Begründung

- Struktur macht die Erklärung scannbar, ohne neue Wissensquellen zu erfinden: Wer mehr will als Typ, Standard und Hilftext, braucht kuratierte Daten (offen, s. u.).
- Der Gebrauchsfall-Hinweis liegt bereits in der Zuordnungsdatei vor und beantwortet „Wozu gehört dieses Flag?“ ohne Duplikation.
- Beispielhinweise relativ zum Standard zeigen die Größenordnung eines Beispiels, ohne es zu einer Empfehlung aufzuwerten.

## Verworfene Alternativen

- **Pro-Flag-Erläuterungen aus dem Modellwissen:** Verworfen — sie wären unprüfbare Behauptungen über Engines und Modelle; das Projekt verlangt Quellen je Angabe.
- **Schwebendes Popover mit Schatten:** Verworfen (UI-002/AK3), wie schon in E-052.
- **Gebrauchsfall auch bei Favoriten:** Verworfen — der synthetische Favoriten-Abschnitt hat keinen echten Gebrauchsfall; dort entfällt der Abschnitt.

## Folgen

- Neue Tests `E-053` in `params.test.ts`, `ParamRow.test.ts` und `Shell.test.ts`.
- Keine Änderung an Preset-Format, Rust-Code oder Overlay-Daten.

## Offen

- Geprüfte Kuratierung von Zusammenfassungen, Wirkungen und Empfehlungen je Flag in den Overlay-Daten (mit Quelle je Eintrag), falls der Auftraggeber sie beauftragt — dann könnte `flagInfo.recommendation` befüllt werden.