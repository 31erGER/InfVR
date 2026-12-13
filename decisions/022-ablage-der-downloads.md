# E-022 — Ablage von Empfehlungsliste, Vermerken, Vorlagen und Modellen

- **Datum:** 13.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** DL-002, DL-003/AK4, DL-004, DL-007, DL-009, CMD-009; Spec v1.10 §6 bis §8; Einstellungen `download_dir`, `download_reserve_gb`

## Anlass

Spec v1.10 legt fest, dass es eine eigene Fassung der Liste, Vermerke je Eintrag und eigene Vorlagen gibt, aber nicht, wo sie liegen und wie groß die Reserve beim Platz ist.

## Entscheidung

- Eigene Fassung der Empfehlungsliste: `<Datenverzeichnis>/empfehlungen.toml`. Vermerke je Eintrag (unvollständig, Fehler, läuft, selbst geladen, Digest): `<Datenverzeichnis>/downloads.json`. Eigene Vorlagen: `<Datenverzeichnis>/vorlagen/*.toml`; eine eigene mit gleicher Kennung geht der mitgelieferten vor.
- Modelle: `download_dir`, Vorgabe `<Datenverzeichnis>/modelle`. Der Ordner ist von selbst eine Quelle des Modellkatalogs (Art „Adapter“, Engine `downloads`); geladene Modelle tragen dort den Verweis auf ihren Eintrag (`recommendation`).
- Reserve beim Platz: Einstellung `download_reserve_gb`, Vorgabe 10 GB.
- Läuft oder wartet ein Auftrag, beendet sich der Dienst nicht nach der Leerlaufzeit (DL-003/AK4).

## Begründung

- Das Datenverzeichnis enthält schon die übrigen Daten des Dienstes und wird im Container-Weg eingehängt.
- Ein fester Name je Datei hält die Pflege nach DL-009 einfach und ohne Oberfläche bedienbar.

## Verworfene Alternativen

- **Eigene Liste im Konfigurationsverzeichnis:** wäre bei Rezepten folgerichtig, trennt aber die Liste von ihren Vermerken.

## Folgen

- Zwei neue Einstellungen (`download_dir`, `download_reserve_gb`).
- `CatalogItem` erhält das Feld `recommendation`.
