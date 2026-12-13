# E-003 — Dienst zuerst: Ansichten für neue Funktionen erst nach Freigabe

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Steering-Brief §0, Gate 1)
- **Betrifft:** DEV-006; Phasen 9 bis 11; Spec v1.8 §4

## Anlass

Der Steering-Brief verlangt: keine Ansichten und kein CSS, solange die Steuerungsebene nicht ohne Oberfläche fertig und geprüft ist. Der Dienst ist das Produkt, die Oberfläche eine dünne Haut darüber.

## Entscheidung

Die Funktionen der Phasen 9 und 10 werden vollständig im Hintergrunddienst gebaut und sind über dessen Befehlsschnittstelle und `infvr-ctl` bedienbar. Ansichten dafür entstehen erst in Phase 11. Phase 11 beginnt erst, wenn beide Bedingungen erfüllt sind:

1. Alle Tests der Phasen 9 und 10 bestehen gegen simulierte Gegenstellen: simulierte Engine, simulierte Container-Laufzeit, simulierte Download-Werkzeuge, hinterlegte sysfs-Dateien.
2. Ein echter Pi-Client führt über den Modell-Endpunkt und den festen Modellnamen eine Schleife mit Werkzeugaufruf und gestreamter Antwort vollständig aus.

Die Freigabe wird als eigene Entscheidung mit Datum und Nachweis festgehalten.

**Was als Pi-Schleife zählt** (Vorschlag von Claude, vom Auftraggeber am 13.12.2026 bestätigt): Der echte Pi-Client läuft gegen den Modell-Endpunkt; als Engine genügt die simulierte Engine, die einen hinterlegten Gesprächsverlauf abspielt (erst ein Werkzeugaufruf als Strom, dann die Schlussantwort). Das prüft den Anfragepfad ohne GPU und ist im Container wiederholbar. Der Lauf mit echter Engine auf der Zielhardware gehört zur Abnahme (DEV-004) und ist keine Bedingung für Phase 11.

## Begründung

- Fehler im Anfragepfad (Streaming, Werkzeugschemata, Bildanteile) treffen die Clients unabhängig von jeder Oberfläche und sind ohne sie billiger zu finden.
- Eine Oberfläche, die vor dem Dienst entsteht, legt dessen Schnittstelle vorzeitig fest.

## Verworfene Alternativen

- **Ansichten parallel bauen:** schneller sichtbar, aber gegen den ausdrücklichen Wunsch und mit dem Risiko, sie nach Änderungen am Dienst neu zu bauen.

## Folgen

- In den Phasen 9 und 10 ändert sich unter `frontend/src` nichts außer den erzeugten Schnittstellentypen; ein Skript prüft das (DEV-006/AK2).
- Die bestehende Oberfläche der Phasen 1 bis 8 bleibt, wie sie ist. Fehlerbehebungen dort sind erlaubt.

## Offen

- Installation und Einrichtung von Pi (eigener OpenAI-kompatibler Endpunkt, Aufruf ohne Dialog) sind an dessen Dokumentation zu belegen; nicht geprüft.
