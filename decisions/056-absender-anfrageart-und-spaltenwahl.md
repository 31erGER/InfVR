# E-056 — Absender und Anfrageart in der Statistik, Spaltenwahl in der letzten Anfragen

- **Datum:** 23.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von pi; in Release 0.8.0, `0a01e73`, freigegeben)
- **Betrifft:** STAT-001/AK1, STAT-004/AK1, `RequestRecord`, `crates/core/src/analytics.rs`, `crates/daemon/src/app/gateway.rs`, Ansicht „Statistik“

## Anlass

Die Statistik protokolliert, was eine Anfrage gekostet hat, aber nicht, von wem sie kam (pi, Paperclip …) und was der Agent wollte (Chat, Werkzeuge, strukturierte Ausgabe). Der Auftraggeber wünscht beides je Anfrage, und die Spalten der Tabelle „Letzte Anfragen“ einzeln abschaltbar über eine Auswahl mit Häkchen.

## Entscheidung

- `RequestRecord` erhält `client` und `request_kind` (`#[serde(default)]`, alte `analytics.jsonl`-Zeilen laden weiterhin).
- **Absender:** zuerst die ausdrückliche Markierung `X-InfVR-Client`, sonst der `User-Agent`. Nur geschlossene Werte (`pi`, `paperclip`, `curl`, `openai`, `anthropic`, `other`) werden übernommen; der Roh-Header wird niemals gespeichert. Paperclip startet pi als Unterprozess — seine Anfragen tragen daher die Kennung `pi`, sofern die Anbieterkonfiguration (`PAPERCLIP_PI_PROVIDERS`) eine Markierung `paperclip` vorgibt. Eine Erkennung von Paperclip aus dem User-Agent allein wäre falsch und wird nicht behauptet.
- **Anfrageart:** aus Pfad (`chat`, `completion`, `responses`, `messages`, `embeddings`, sonst `other`) plus Strukturfeldern: nicht-leere `tools`-Liste ergibt die Kennung mit `_tools`-Endung, `response_format` bzw. `text.format` bei Chat ergibt `structured`. Bei weitergereichten Anfragen wird die Art aus dem weitergereichten Körper bestimmt, wie bei der Reasoning-Stufe.
- **Spaltenwahl:** Alle Spalten der Tabelle „Letzte Anfragen“ (inkl. Client und Art) lassen sich über eine Auswahl mit Häkchen ein- und ausblenden; die letzte sichtbare Spalte bleibt gesperrt. Die Auswahl wird lokal im Browser gespeichert (`infvr.analytics.recent-columns`) und beim nächsten Öffnen wiederhergestellt.

## Begründung

Geschlossene Kennungen halten den Datensatz klein und verhindern, dass fremde Header-Inhalte in die Statistik gelangen. Die Anfrageart aus Strukturfeldern beschreibt die Absicht ohne Inhalt zu lesen. Die Spaltenwahl betrifft nur die Anzeige, nicht die Ablage: Export und `analytics.recent` liefern weiterhin alle Felder.

## Verworfene Alternativen

- **Roh-`User-Agent` speichern:** unbeschränkte, potenziell fremdbestimmte Zeichenfolge im Datensatz.
- **Paperclip aus User-Agent oder Nachrichteninhalten raten:** nicht unterscheidbar von eigenem pi-Betrieb; stattdessen ehrliche Markierung über die Anbieterkonfiguration.
- **Spaltenwahl nur für Sitzung:** der Auftraggeber will die Ansicht dauerhaft anpassen; lokale Speicherung im Browser genügt, da die Statistik ohnehin lokal ist.

## Folgen

- `STAT-001/AK1` nennt Absender und Anfrageart, `STAT-004/AK1` die Spaltenwahl; `req/index.md` wurde neu erzeugt.
- Tests: Klassifikation und CSV in `crates/core/tests/analytics.rs`, Endpunkt-Protokollierung in `crates/daemon/tests/analytics.rs`, Anzeige und Spaltenwahl in `frontend/src/ui/AnalyticsView.test.ts`.