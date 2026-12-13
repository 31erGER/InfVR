# Entscheidungen

In diesem Ordner steht jede Entscheidung zu Umfang, Architektur, Technik und Vorgehen des Projekts als eigene Datei (DEV-008). Der Ordner wird seit dem 13.12.2026 geführt. Ältere Entscheidungen stehen in [`req/18`](../req/18-zielprodukt-engine-launcher.md) in den Abschnitten „Quellen und ihr Rang" (Präzisierungen) und „Abweichungen, Lücken und Risiken"; sie werden nicht nachgetragen.

Die Liste aller Entscheidungen steht in [`index.md`](index.md). Sie wird erzeugt und nicht von Hand gepflegt:

```powershell
pwsh decisions/_tools/build-index.ps1
```

Das Skript prüft Dateinamen, Pflichtfelder, Status und Verweise und endet bei Verstößen mit Exit-Code 1.

## Regeln

- **Eine Entscheidung, eine Datei.** Dateiname `NNN-kurztitel.md`, Kennung `E-NNN`. Nummern werden fortlaufend vergeben und nie wiederverwendet.
- **Wann schreiben:** sobald zwischen Alternativen gewählt wird und die Wahl Folgen für Requirements, Specs oder Code hat. Auch dann, wenn Claude die Wahl trifft, um weiterarbeiten zu können.
- **Wer entscheidet:** Entscheidungen des Auftraggebers tragen den Status `angenommen`. Wählt Claude selbst, ist der Status `vorgeschlagen`, bis der Auftraggeber zustimmt. Specs und Requirements, die auf einem Vorschlag beruhen, nennen ihn.
- **Nichts löschen.** Eine überholte Entscheidung bekommt den Status `ersetzt durch E-NNN`; eine nicht angenommene `verworfen`. Der Text bleibt stehen.
- **Offene Einzelheiten** einer angenommenen Entscheidung stehen in ihrem Abschnitt „Offen" und erscheinen im Index. Sind sie geklärt, wandern sie mit Datum in die Entscheidung oder in einen Abschnitt „Einzelheiten".
- **Reihenfolge bei Widerspruch:** Es gilt `req/18`. Eine Entscheidung, die ein Requirement ändert, ist erst wirksam, wenn das Requirement geändert ist.

## Status

| Status | Bedeutung |
|---|---|
| `vorgeschlagen` | Von Claude gewählt, Bestätigung des Auftraggebers offen |
| `angenommen` | Vom Auftraggeber entschieden oder bestätigt |
| `ersetzt durch E-NNN` | Durch eine jüngere Entscheidung abgelöst |
| `verworfen` | Vom Auftraggeber abgelehnt |

## Vorlage

```markdown
# E-NNN — Kurztitel

- **Datum:** TT.MM.JJJJ
- **Status:** vorgeschlagen | angenommen | ersetzt durch E-NNN | verworfen
- **Entschieden von:** Auftraggeber | Claude (Vorschlag)
- **Betrifft:** Requirements, Specs, Dateien

## Anlass
Welche Frage stand an, und woher kam sie.

## Entscheidung
Was gilt. So genau, dass man danach handeln kann.

## Begründung
Warum diese Wahl.

## Verworfene Alternativen
Was sonst erwogen wurde und warum nicht. „Keine", wenn es keine gab.

## Folgen
Was sich dadurch ändert: Requirements, Specs, Code, Arbeit.

## Offen
Einzelheiten, die noch zu klären sind. Abschnitt entfällt, wenn nichts offen ist.
```
