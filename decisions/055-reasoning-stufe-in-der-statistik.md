# E-055 — Reasoning-Stufe je Anfrage in der Statistik

- **Datum:** 23.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude; in Release 0.8.0, `0a01e73`, freigegeben)
- **Betrifft:** STAT-001/AK1, `RequestRecord`, `crates/core/src/analytics.rs`, `crates/daemon/src/app/gateway.rs`, Ansicht „Statistik“

## Anlass

Die Statistik protokolliert je Anfrage Token-Zahlen, TTFT und Tempo, aber nicht, mit welcher Reasoning-Stufe die Anfrage an die Engine ging. Der Auftraggeber wünscht die Reasoning-Stufe „mit den Anfragen in der Statistik“ nachzulegen.

## Entscheidung

- `RequestRecord` erhält das Feld `reasoning_effort: Option<String>` (`#[serde(default)]`, damit alte `analytics.jsonl`-Zeilen ohne das Feld weiterhin laden).
- Erkannt werden oberflächennah `reasoning_effort`, sonst `reasoning.effort` oder `output_config.effort`; nur kurze, plausible Stufe-Bezeichner (höchstens 32 Zeichen, Buchstaben, Ziffern, `-` und `_`) werden übernommen, alles andere gilt als nicht angegeben. Verschachtelte Vorkommen in Nachrichten zählen nicht.
- Bei weitergereichten Anfragen wird die **wirksame** Stufe aus dem Körper protokolliert, der an die Engine geht — also nach Leitplanken-Umschreibung oder -Entfernung. Anfragen, die vor dem Weiterreichen abgelehnt werden, protokollieren die angefragte Stufe.
- Die Stufe erscheint in `analytics.recent`, als Spalte „Denkstufe“ in der Liste der letzten Anfragen und als Spalte `reasoning_effort` im CSV-Export (JSON-Export über die Datensätze). Eine gesonderte Verteilung nach Stufen in der Aggregation gibt es nicht.

## Begründung

Die wirksame Stufe beschreibt, was die Engine tatsächlich erhielt, und bleibt bei Leitplanken wie `qwen4-denken` (`medium` wird `high`) ohne Doppelzählung stimmig. Die Beschränkung auf plausible Bezeichner hält fremde oder zufällige Werte aus dem Anfragekörper fern und wahrt den Datenschutzrahmen von GW-014 (nur Strukturmetadaten).

## Verworfene Alternativen

- **Nur die angefragte Stufe:** würde nach einer Leitplanken-Umschreibung nicht mehr mit der Engine-Ausgabe übereinstimmen.
- **Aggregation nach Stufen (Verteilung in `analytics.summary`):** übersteigt den Wunsch nach Protokollierung je Anfrage; kann nachgeholt werden, wenn die Verteilung gebraucht wird.
- **Beliebige Zeichenfolge speichern:** würde den Statistik-Datensatz zu einem unkontrollierten Feld des Anfragekörpers machen.

## Folgen

- `STAT-001/AK1` nennt die Reasoning-Stufe; `req/index.md` wurde neu erzeugt.
- Tests: Extraktion und CSV in `crates/core/tests/analytics.rs`, Endpunkt-Protokollierung in `crates/daemon/tests/analytics.rs`, wirksame Stufe nach Leitplanken in `crates/daemon/tests/gateway.rs`, Anzeige in `frontend/src/ui/AnalyticsView.test.ts`.