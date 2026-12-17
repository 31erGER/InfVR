# E-034 — Jedes Preset ist per Modellname erreichbar, der Endpunkt steht im Mittelpunkt

- **Datum:** 17.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** GW-002, GW-003, GW-004, CMD-008, START-003, UI-006, UI-009; Spec v1.12

## Anlass

Der Auftraggeber sah den Hauptzweck nicht erreicht: Anfragen sollen durch InfVR laufen und mit ihrem Modellnamen bestimmen, welches Template und welche Engine läuft. Die Durchsicht bestätigte das (Spec v1.12 §1).

## Entscheidung

- Jedes Preset hat einen Modellnamen und ist darunter ohne Markierung als Standard erreichbar, auch mehrere je Modell. Fehlt der Name, vergibt ihn das System beim Speichern.
- Die Startseite beginnt mit Adresse, Schalter und Modellnamen. Ein Assistent führt bis zur ersten Antwort über den Endpunkt.
- Der Modell-Endpunkt bleibt in der Vorgabe aus; der Assistent schaltet ihn auf Klick ein.

## Begründung

Der Wechsel je Anfrage ist der Zweck der Anwendung. Eine Markierung, ohne die er nicht wirkt, ist eine Falle; je Modell nur ein Preset zu erlauben, verhindert gerade den Wechsel zwischen Einstellungen.

## Verworfene Alternativen

- **Endpunkt in der Vorgabe ein:** widerspräche dem Grundsatz „in der Vorgabe kein offener Port" (CLAUDE.md, GW-001/AK1).
- **Standard-Preset abschaffen:** Der Katalog braucht es für „Starten", und bei Namen, die nur die Engine vorgibt, entscheidet es.

## Folgen

- Der Abgleich doppelter Namen gilt nur noch eingetragenen Namen; doppelte Namen der Engine löst der Rang auf (Spec v1.12 §2).
- Der feste Name `local-default` bleibt, ist aber nur noch ein Zusatz.
