# E-035 — „Template" statt „Preset", fünf Reiter

- **Datum:** 17.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** UI-010, UI-007; Spec v1.12 §5

## Anlass

Der Auftraggeber spricht von „Templates", die Oberfläche von „Presets" und daneben von „Vorlagen". Sechs Reiter und Begriffe wie Rezept, Bezug oder Ziel muss man lernen, bevor etwas läuft.

## Entscheidung

- In Oberfläche und Meldungen heißt ein Preset „Template"; mitgelieferte Vorlagen heißen „mitgelieferte Templates". Code, Dateien, Befehle und Requirements behalten `preset`.
- Reiter: Start, Templates, Modelle, Engines, Einstellungen. Die Empfehlungsliste wird Teil von „Modelle".
- Kennungen von Requirements, Entscheidungen und Specs erscheinen nie in sichtbarem Text.

## Begründung

Ein Begriff je Sache, und zwar der des Benutzers. Dateien und Befehle umzubenennen, bräche vorhandene Presets und Skripte, ohne dass es jemand sieht.

## Verworfene Alternativen

- **Überall umbenennen, auch in Dateien und Befehlen:** hoher Aufwand, bricht bestehende Dateien.
- **„Preset" behalten:** Der Auftraggeber verwendet den Begriff nicht, und „Vorlage" daneben bleibt verwechselbar.

## Folgen

- Texte in Oberfläche, Dienst und Anleitungen werden angepasst.

## Offen

- Bestätigung durch den Auftraggeber.
