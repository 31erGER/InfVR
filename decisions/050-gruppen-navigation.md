# E-050 — Gruppen als Navigation mit Filterwirkung

- **Datum:** 23.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** `frontend/src/ui/Params.svelte`, `frontend/src/lib/params.ts`, `frontend/src/ui/Shell.test.ts`

## Anlass

Die einklappbaren Gruppenkarten (UI-012/AK8) zeigten alle Gruppen übereinander; man musste scrollen und einklappen, um zu finden, was wohin gehört. Der Auftraggeber verlangte am 23.12.2026 die Gruppen als Objekt einer Navigationsleiste: Links die Gruppen, rechts nur die Flags der angeklickten Gruppe — wie ein Filter.

## Entscheidung

- **Zwei Abschnitte in der Navigation:** „Server" (nur die Gruppe `server` aus E-049) und „Modell" (alle übrigen Gruppen). Die Modell-Gruppen bündeln flache Parameter und die Gruppen der Modell-Exemplare (`models[...]`) gleicher Kennung; die Zähler zeigen die Summe, die „geändert"-Marke die Summe der abweichenden Werte.
- **Rechte Seite zeigt genau eine Gruppe:** Titel, Hinweis und Zähler als Kopf, darunter die Parameterzeilen. Bei Modell-Gruppen mit Exemplaren steht je Exemplar eine Kopfzeile mit Kennung und Entfernen-Knopf; flache Parameter der Gruppe stehen vor den Exemplaren.
- **Filter wirken auf die Navigation:** Suche, „nur geänderte" und „alle" filtern wie bisher; Gruppen ohne sichtbare Parameter fallen aus der Navigation, und die Auswahl fällt auf die erste verbliebene Gruppe zurück. Die erste Gruppe ist beim Öffnen gewählt.
- **Verworfen:** Die einklappbaren Karten, „Alle aufklappen/zuklappen" und die Ausklapp-Zustände. Der bisherige Editor (`Editor.svelte`) bleibt unverändert.
- **Umsetzung:** `buildGroupNav()` in `frontend/src/lib/params.ts` baut die Abschnitte als reine Funktion (mit Tests); `Params.svelte` rendert Navigation und Detail. Unter 900 px breite Fenster stehen die Abschnitte horizontal über der Detailansicht.

## Begründung

- Die Navigation beantwortet „Wo ist das Flag?" in einem Blick, ohne Scrollen; die Abschnitte Server/Modell beantworten „Gilt das für den Prozess oder für das Modell?" — genau die Unterscheidung, die E-049 eingeführt hat.
- Eine gewählte Gruppe statt vieler offener Karten reduziert die sichtbare Fläche auf das, was gerade bearbeitet wird, und macht den „geändert"-Zähler je Gruppe zum einzigen Orientierungspunkt.

## Verworfene Alternativen

- **Karten behalten, nur links eine Sprungleiste:** Die Sprungleiste würde weiterhin alle Gruppen zeigen; verworfen, weil der Filter (nur eine Gruppe sichtbar) der eigentliche Wunsch war.
- **Exemplare als eigene Navigationsebene:** Würde die Navigation um eine Ebene tiefer ziehen; verworfen, weil die Kennung im Detailkopf ausreicht.

## Folgen

- UI-012/AK8-Test in `Shell.test.ts` prüft jetzt die Navigation statt der Ausklapp-Zustände.
- Die neue Oberfläche ist die einzige mit der Navigation; der alte Editor behält die Karten.

## Offen

- Bestätigung des Auftraggebers, ob der alte Editor (`Editor.svelte`) dieselbe Navigation erhalten soll.