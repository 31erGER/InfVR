# E-013 — Die Steuerschnittstelle über HTTP ist eine dünne Abbildung auf die Befehle des Dienstes

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026)
- **Betrifft:** CTL-001 bis CTL-003; DEV-002, DIST-012, DIST-015; Spec v1.11 §2

## Anlass

Der Steering-Brief nennt eigene HTTP-Adressen für Zustand, Umschalten, Profile, Katalog, Downloads, Protokolle und Kennzahlen (`/api/status`, `/api/switch`, …) mit Server-Sent Events für Fortschritt und Ausgabe. InfVR hat bereits eine Schnittstelle zwischen Oberfläche und Dienst: eine Befehlsadresse (`POST /api/rpc`) und einen Ereigniskanal, dazu das Kommandozeilenprogramm `infvr-ctl`.

## Entscheidung

- Die Logik bleibt an einer Stelle: bei den Befehlen des Dienstes. Die Oberfläche spricht weiter über ihre Transportschnittstelle.
- Die Adressen des Briefs kommen in Phase 11 als **zusätzliche, benannte Adressen** hinzu, die jeweils genau einen vorhandenen Befehl oder Ereignisstrom abbilden. Sie sind für Skripte, andere Werkzeuge und Agenten gedacht.
- In den Phasen 9 und 10 ist jede neue Funktion über die vorhandene Befehlsschnittstelle und `infvr-ctl` bedienbar; das genügt für die Freigabe nach E-003.
- Für alle Adressen gilt der Schutz des Server-Modus unverändert (DIST-015).

## Begründung

- Zwei Schnittstellen mit eigener Logik würden auseinanderlaufen.
- Benannte Adressen mit festem JSON sind von außen leichter zu nutzen als die Befehlsadresse und kosten als reine Abbildung wenig.

## Verworfene Alternativen

- **Oberfläche auf die neuen Adressen umstellen:** bricht die gemeinsame Transportschnittstelle für Browser und Fenster (DEV-002), ohne Nutzen.
- **Keine benannten Adressen:** möglich, aber gegen den Brief; für Agenten, die den Rechner bedienen, sind sie nützlich.

## Folgen

- Priorität SOLL; die Ansichten der Phase 11 hängen nicht davon ab.
- Abweichung von den Namen des Briefs: Die Empfehlungsliste liegt unter `/api/recommendations` statt `/api/catalog`, weil „Katalog" in InfVR der Modellkatalog ist.
