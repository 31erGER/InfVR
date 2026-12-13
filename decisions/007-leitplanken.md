# E-007 — Leitplanken sind eine abschaltbare Ausnahme von der unveränderten Durchleitung

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026); der Wunsch nach den Leitplanken stammt aus dem Steering-Brief §5
- **Betrifft:** GW-018 bis GW-021; GW-007, GW-014; CLAUDE.md („Ein Modell zur Zeit"); Spec v1.9 §3, §4

## Anlass

Der Brief verlangt, dass die Steuerungsebene Anfragen korrigiert (Vorgaben und Grenzen für Sampling-Werte, Abbilden der Denkstufe) und gestreamte Antworten abbricht, die in eine Endlosschleife geraten. Bisher gilt: Der Modell-Endpunkt liest nur den Modellnamen und reicht alles andere Byte für Byte durch (GW-007); CLAUDE.md sagt „Die App leitet Anfragen nur unverändert durch".

## Entscheidung

- Die unveränderte Durchleitung bleibt die Vorgabe. Ohne zugeschalteten Regelsatz kommt weiterhin jedes Byte gleich an.
- Je Preset kann der Benutzer einen **Regelsatz** zuschalten. Nur dann prüft und ändert der Endpunkt Anfragen an dieses Preset, und nur in den Feldern, die der Regelsatz nennt.
- Jede Änderung ist sichtbar: als Ereignis im Dienst und als Kopfzeile in der Antwort.
- Der Endpunkt speichert weiterhin keine Inhalte (GW-014). Der Schleifenwächter liest den Strom nur im Arbeitsspeicher und nur bis zum Ende der Anfrage.

## Begründung

Der Brief hat einen echten Grund: Ein Client mit unpassenden Werten oder ein Modell in einer Schleife blockiert die einzige GPU. Zugleich ist die unveränderte Durchleitung das, was den Endpunkt vertrauenswürdig und fehlerarm macht. Beides geht zusammen, wenn das Ändern ausdrücklich eingeschaltet wird und nachvollziehbar bleibt.

## Verworfene Alternativen

- **Leitplanken immer an:** ändert das Verhalten bestehender Presets und widerspricht GW-007 ohne Zutun des Benutzers.
- **Leitplanken global statt je Preset:** Die Regeln hängen am Modell (Qwen4 verlangt andere Werte als ein anderes Modell).
- **Nur warnen, nie ändern:** erfüllt die Forderung des Briefs nach Begrenzen und Abbilden nicht; als Verhalten einer einzelnen Regel bleibt es möglich.

## Folgen

- GW-007/AK1 nennt die Leitplanken als Ausnahme; CLAUDE.md ebenso.
- Regelsätze sind Daten, kein Code (E-008).
- Ein fehlerhafter Regelsatz verhindert den Start des Presets, statt stillschweigend nicht zu wirken (GW-018/AK6).
