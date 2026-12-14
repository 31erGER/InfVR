# E-031 — Protokoll des Server-Modus im Terminal

- **Datum:** 14.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude, auf Wunsch des Auftraggebers
- **Betrifft:** DIST-021; `crates/dev-server` (`infvr-server`)

## Anlass

Der Auftraggeber wünscht Server-Logs im Terminal: Nach dem Start meldete `infvr-server` nichts mehr, auch nicht beim Start oder Absturz einer Engine.

## Entscheidung

- **Quelle:** Das Protokoll abonniert denselben Ereignisstrom wie die Oberfläche (PROC-011) und übersetzt Ereignisse in Zeilen. Am Ablauf von Dienst und Engine ändert sich nichts.
- **Form:** `HH:MM:SS [bereich] Text` auf der Standardfehlerausgabe, eine Zeile je Ereignis. Keine Farben, keine Stufen wie INFO oder WARN; Fehler nennen sich im Text. Systemd und Docker fügen bei Bedarf eigene Zeitstempel hinzu.
- **Umfang:** Zustandswechsel und Ergebnisse, kein laufender Fortschritt. Die Ausgabe der Engine erscheint nur mit `--ausgabe` (`INFVR_AUSGABE=1`), denn die Oberfläche zeigt sie ohnehin, und sie würde die übrigen Zeilen verdrängen.
- **Kein neues Paket:** Keine Bibliothek für Protokolle (etwa `tracing`). Wenige feste Ereignisse brauchen keinen Rahmen, und das Programm bleibt schlank.

## Begründung

Der Ereignisstrom enthält schon alles Wichtige, und Geheimnisse sind dort durch Platzhalter ersetzt (FLAG-011). Ein eigener Strang je Abonnent sorgt dafür, dass ein langsames Terminal nichts aufhält.

## Verworfene Alternativen

- **Ausgabe der Engine immer spiegeln:** Wäre beim Laden eines Modells laut und verdrängte die Zustandszeilen.
- **Jede Anfrage an den Modell-Endpunkt protokollieren:** Wäre bei Agenten-Clients sehr laut; dafür gibt es die Sitzungsaufzeichnung.

## Folgen

- DIST-021 in `req/18`.
- Der Hintergrunddienst der Desktop-App bekommt das Protokoll vorerst nicht (Web zuerst, E-029).

## Offen

- Bestätigung durch den Auftraggeber, insbesondere: Engine-Ausgabe nur auf Wunsch.
