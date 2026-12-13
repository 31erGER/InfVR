# E-008 — Wissen über Engines und Modelle steht in Datendateien, nicht im Programm

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026); führt den Grundsatz „lose Kopplung" aus CLAUDE.md fort
- **Betrifft:** ENG-026, ENG-029, ENG-030, CMD-009, GW-018, DL-001; Spec v1.9 §3, Spec v1.10 §2 bis §7

## Anlass

Der Steering-Brief nennt sehr viel Wissen über bestimmte Engines und ein bestimmtes Modell: Docker-Optionen für Paiton und Radiance, Werte für `radiance.yaml`, Sampling-Vorgaben für Qwen4, die Abbildung der Denkstufe, Kernel- und Modulprüfungen. CLAUDE.md verlangt dagegen, dass die App keinen Engine-Code enthält und nicht auf jedes Engine-Update gepatcht werden muss.

## Entscheidung

Das Programm setzt nur allgemeine Mechanismen um. Alles, was eine bestimmte Engine, ein bestimmtes Modell oder einen bestimmten Rechner betrifft, steht in Textdateien, die mitgeliefert, vom Benutzer kopierbar und änderbar sind:

| Wissen | Datei | Mechanismus im Programm |
|---|---|---|
| Optionen des Containerstarts, Image, Befehl im Container | Rezept der Engine (ENG-026) | Befehl aus Vorlage und Platzhaltern bilden |
| Prüfungen des Rechners (Kernel, Modulparameter, Geräte, Gruppen) | Rezept der Engine (ENG-030) | Datei lesen, Version vergleichen, Gerät prüfen |
| Parameterwerte je Modell und Engine | Preset-Vorlage (CMD-009) | Preset aus Vorlage anlegen, gegen Schema prüfen |
| Vorgaben, Grenzen und Abbildungen für Anfragen, Schwellen der Wächter | Regelsatz der Leitplanken (GW-018) | Feld ergänzen, begrenzen, abbilden; Strom beobachten |
| empfohlene Images und Modelle, Befehle der Download-Werkzeuge | Empfehlungsliste (DL-001) | Auftrag ausführen, Fortschritt messen |

Jede Angabe in diesen Dateien nennt ihre Quelle und ob sie geprüft ist.

## Begründung

- Ändert eine Engine ihre Optionen oder erscheint ein neues Modell, genügt eine geänderte Datei; kein neues Programm.
- Der Benutzer kann jede Vorgabe sehen und ändern. Das entspricht dem Kern des Produkts: nichts ist versteckt.
- Die Mechanismen sind ohne Engine prüfbar; die Daten werden mit Solldateien geprüft.

## Verworfene Alternativen

- **Je Engine ein Adapter mit fest eingebauten Optionen und Werten**, wie es der Brief nahelegt: schneller gebaut, aber jede Änderung bei Paiton oder Radiance verlangt eine neue Version von InfVR.

## Folgen

- Mehr Dateiformate, die beschrieben und geprüft werden müssen (Spec v1.9 und v1.10).
- Parameter werden weiterhin aus der installierten Engine ermittelt. Nur wo ein Image keine auswertbare Hilfe ausgibt, darf ein Rezept eine Parameterliste tragen; die Oberfläche kennzeichnet sie als nicht aus der Engine ermittelt (ENG-029/AK3).
