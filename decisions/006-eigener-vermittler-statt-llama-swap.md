# E-006 — Eigener Vermittler bleibt, llama-swap wird nicht eingebunden

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026)
- **Betrifft:** GW-001 bis GW-022; Spec v1.9 §1; Empfehlungsliste (kein Eintrag „Track 0")

## Anlass

Der Steering-Brief verlangt zu prüfen, ob die Steuerungsebene `mostlygeek/llama-swap` einbinden oder einen eigenen, kleinen Vermittler haben soll.

## Entscheidung

InfVR behält seinen eigenen Vermittler (Modell-Endpunkt, seit Phase 7) und erweitert ihn um festen Modellnamen, Leitplanken und Wächter. llama-swap wird weder eingebunden noch in die Empfehlungsliste aufgenommen.

## Begründung

Geprüft an der Anleitung von llama-swap (GitHub, gelesen am 13.12.2026): ein in Go geschriebenes Programm unter MIT-Lizenz, das anhand des Feldes `model` zwischen Servern wechselt. Die Server stehen in einer YAML-Datei (`cmd`, `cmdStop` für Container, `aliases`, `ttl`, `filters` mit `stripParams`, `setParams`, `setParamsByID`). Es hat eine eigene Oberfläche, Protokoll- und Kennzahlen-Adressen.

- **Zwei Eigentümer für einen Prozess.** llama-swap startet und beendet die Server selbst. In InfVR gehört der Engine-Prozess dem Hintergrunddienst: Zustandsmodell, Terminalausgabe, Schutz vor verwaisten Prozessen, Prüfung vor dem Start (PROC-001 bis PROC-013). Mit llama-swap dazwischen ginge das verloren oder müsste doppelt geführt werden.
- **Der eigene Vermittler ist gebaut und geprüft:** unveränderte Durchleitung, Reihenfolge wartender Anfragen, Abarbeitungs- und Ladefrist, Sperre, Schutz vor fremden Webseiten (GW-001 bis GW-015).
- **Was der Brief zusätzlich verlangt, steht in der Anleitung von llama-swap nicht:** Prüfung, dass der GPU-Speicher frei ist, Stillstandswächter, Abbruch von Endlosschleifen, Abbilden und Begrenzen von Werten. Das müsste ohnehin selbst gebaut werden.
- **Ein weiteres Programm im Anfragepfad**, das bezogen, aktualisiert und dessen Konfiguration aus den Presets erzeugt werden müsste.

## Verworfene Alternativen

- **llama-swap einbinden und InfVR als Oberfläche davor:** siehe oben; passt nicht zum Eigentum des Dienstes am Prozess.
- **llama-swap als wählbare Engine führen:** möglich, löst aber keine der Anforderungen des Briefs.

## Folgen

- Die Anforderungen des Briefs an den Anfragepfad werden als Erweiterungen des Modell-Endpunkts gebaut (GW-016 bis GW-022).
- llama-swap bleibt als Vergleich in dieser Entscheidung festgehalten; sollte der eigene Vermittler später an Grenzen stoßen, wird hier neu entschieden.
