# E-041 — Standard-Templates je Modell, Marketplace

- **Datum:** 17.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Grundsatz und Name „Marketplace“); Einzelheiten von Claude
- **Betrifft:** CMD-004, CMD-009, CMD-010, UI-007, UI-010

## Anlass

Auftraggeber am 17.12.2026: Der Abschnitt „Modelle laden“ soll „Marketplace“ heißen. Dazu eine Art Standard-Kollektion an Templates je Modell, die nicht überschrieben, sondern nur über „Speichern unter“ abgewandelt werden kann. Bisher waren die mitgelieferten Vorlagen nur im Einrichtungsassistenten und nach einem Download sichtbar; was daraus entstand, war sofort ein veränderliches eigenes Template.

## Entscheidung

- Der Dienst bildet aus Vorlage, Installation und Modell bei jeder Abfrage unveränderliche Presets (CMD-010). Sie werden nicht gespeichert; Speichern und Löschen unter ihrer Kennung lehnt der Dienst ab.
- Im Editor darf man ihre Werte ändern und ausprobieren. Behalten lässt sich das nur mit „Speichern unter …“. Dieselbe Aktion ersetzt bei eigenen Templates „Duplizieren“.
- Eine Vorlage kann mehrere Fassungen für ein Modell enthalten und nennt ihren Zweck. Eine Vorlage ohne Eintrag der Empfehlungsliste gilt für jedes Modell der Engine, damit auch andere Modelle mindestens „Vorgaben der Engine“ bekommen.

Einzelheiten (Claude):

- Standard-Templates sind unter ihrem Modellnamen am Modell-Endpunkt erreichbar. Ein eigenes Template mit demselben Namen geht vor. Wer abwandelt und den Namen beibehält, stellt damit seine Clients um, ohne sie anzufassen.
- „Standard“ bezeichnete bisher das vorgezogene Template eines Modells (CMD-008). Das heißt jetzt „bevorzugt“, damit ein Wort nicht zwei Dinge meint.
- Weitere Fassungen nur mit belegten Werten: für Qwen4 die N-Gramm-Tabelle im Arbeitsspeicher, für Qwen4 und Qwen3.8 eine einzelne lange Sitzung; beide aus der Anleitung des Auftraggebers (§5 und §9.3). Alle bleiben ungeprüft, bis sie auf dem Zielrechner liefen.

## Begründung

Was nicht als Datei existiert, kann niemand versehentlich ändern, und es veraltet nicht: Eine neue Fassung der Vorlage oder ein weiteres Modell wirkt sofort. Die Erreichbarkeit per Name folgt dem Hauptzweck (E-034): Ein Modell im Ordner ist ohne weiteren Handgriff anfragbar.

## Verworfene Alternativen

- **Schreibgeschützte Dateien im Ordner der Templates:** Sie wären von Hand änderbar, müssten bei jedem Update nachgezogen werden und lägen zwischen den eigenen.
- **Felder im Editor sperren:** Ausprobieren hieße dann, zuerst eine Kopie anzulegen.
- **Standard-Templates nur per Klick startbar:** Sie sähen aus wie Templates, wären aber per Anfrage nicht erreichbar.

## Folgen

- Die Liste der Modellnamen am Endpunkt wird länger: ein Name je lesbarem Modell und Fassung. Die Startseite zeigt sie eingeklappt.
- Ein Client kann damit jedes lesbare Modell im Modellordner starten, auch eines ohne eigenes Template. Wer das nicht will, entfernt den Modellordner oder blendet das Modell im Katalog aus.
- Der Assistent legt weiterhin ein eigenes Template an.
