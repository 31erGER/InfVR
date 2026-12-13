# E-014 — Phasenplan der Nachsteuerung: Phasen 9 bis 13

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026)
- **Betrifft:** `req/18` (Tabelle der Phasen, Phase von ENG-010, DIST-007, PROC-004, TERM-004); Spec v1.8 §5; `tools/test.sh`

## Anlass

Der Steering-Brief gliedert seine Arbeit in drei Phasen. Im Projekt sind die Phasen 1 bis 8 vergeben und umgesetzt; Phase 9 war bisher der Sammelplatz für alles nach dem MVP.

## Entscheidung

| Phase | Inhalt | Brief | Spec |
|---|---|---|---|
| 9 | Steuerungsebene ohne Oberfläche: fester Modellname, Leitplanken, Freigabe des GPU-Speichers, Stillstandswächter; Server-Modus ohne Container; Regeln des Vorgehens | Phase 1 | v1.8, v1.9 |
| 10 | Engines im Container, Paiton, Prüfungen des Rechners, Preset-Vorlagen, Empfehlungsliste und Downloads, ohne Oberfläche | Phase 2 | v1.10 |
| 11 | Steuerschnittstelle über HTTP und Ansichten für die Phasen 9 und 10; erst nach Freigabe (E-003) | Phase 3 | v1.11 |
| 12 | Desktop-Pakete nachziehen | – | v1.11 §4 |
| 13 | Nach dem MVP: weitere Laufzeitumgebungen (SSH, Linux-Subsystem), macOS und Windows, llama.cpp | – | – |

Die bisherige Phase 9 wird zu Phase 13.

## Begründung

- `tools/check-ak.ps1 -Phase <n>` prüft alle Requirements mit Phase ≤ n. Der Sammelplatz muss deshalb immer die höchste Nummer tragen; so wurde schon am 09.12.2026 verfahren (damals von 8 auf 9).
- Die Reihenfolge folgt dem Brief: zuerst der Anfragepfad, dann Engines und Downloads, dann die Oberfläche.
- Phase 12 hält das langfristige Ziel der nativen Anwendung fest (E-001).

## Verworfene Alternativen

- **Die drei Phasen des Briefs als 9a bis 9c:** Die Skripte erwarten ganze Zahlen.
- **Container-Engines vor der Steuerungsebene:** Der Anfragepfad ist ohne Zielrechner vollständig prüfbar und entscheidet über die Freigabe der Oberfläche; er kommt zuerst.

## Folgen

- In `req/18` wechseln ENG-010, DIST-007, PROC-004 und TERM-004 von Phase 9 auf 13.
- `PHASE=8` in `tools/test.sh` bleibt, bis Phase 9 umgesetzt ist.
