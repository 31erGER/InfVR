# E-058 — Draft-Akzeptanz (MTP/DFlash) in der Statistik

- **Datum:** 23.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von pi; in Release 0.9.0 freigegeben)
- **Betrifft:** STAT-001/AK1, `RequestRecord`, `crates/core/src/analytics.rs`, `crates/daemon/src/app/gateway.rs`, Ansicht „Statistik“

## Anlass

Mit MTP- und DFlash-Draftern (Radiance, llama.cpp, vLLM) ist die Akzeptanzrate der Spekulation die Kennzahl, die Tempo und Drafter-Qualität erklärt. Bisher protokolliert die Statistik nur Token-Zahlen und Tempo, nicht, wie gut der Drafter war.

## Entscheidung

- `RequestRecord` erhält `draft_accepted`, `draft_proposed`, `draft_acceptance_rate` (0.0 bis 1.0) und `mean_acceptance_length` (`#[serde(default)]`); `OverviewStats` aggregiert die Summe der Zähler, die Gesamtakzeptanz und die mittlere Akzeptanzlänge.
- Passiv gelesen aus der Antwort, wie `usage`/`timings`: `timings.draft_n`/`draft_n_accepted` (llama.cpp, belegt an der llama.cpp-Dokumentation und Issue-Meldungen) und `metrics.speculative_decoding` (`draft_acceptance_rate`, `mean_acceptance_length`, `num_accepted_draft_tokens`, `num_draft_tokens`; vLLM, belegt an der vLLM-0.34.0-Hilfefassung und der Per-Request-Acceptance-Dokumentation). Fehlt eine Rate, wird sie aus den Zählern abgeleitet.
- Die Spalte „Draft-Akzeptanz“ in der Liste der letzten Anfragen ist über die Spaltenwahl abschaltbar; die Übersicht zeigt Gesamtakzeptanz und mittlere Akzeptanzlänge.

## Begründung

Die Werte kommen ausschließlich aus Feldern, die die Engine selbst in der Antwort meldet — keine Schätzung, keine Inhaltsauswertung. Radiance meldet die Akzeptanz bisher nur in der Live-Ansicht und Prometheus-Zählern; ein per-Anfrage-Feld ist ungeprüft, deshalb wird für Radiance kein Feld erfunden: Sobald Radiance dieselben `timings`-Felder liefert, greift die Erfassung automatisch, andernfalls bleibt der Eintrag leer.

## Verworfene Alternativen

- **Akzeptanz aus `/metrics` ableiten:** Prometheus-Zähler sind kumulativ, nicht je Anfrage; eine Zuordnung zu einer einzelnen Anfrage wäre falsch.
- **vLLM mit `--per-request-spec-decode-metrics summary` erzwingen:** Die Einstellung gehört zum Preset, nicht zur Durchleitung; sie wird nicht ungefragt gesetzt. Ohne sie meldet vLLM nichts und der Eintrag bleibt leer.
- **Methodenname (MTP vs. DFlash) protokollieren:** Die Antwort nennt die Methode nicht; sie steht nur in der Preset-Konfiguration. Die Akzeptanz wird methodenneutral geführt.

## Folgen

- `STAT-001/AK1` nennt die Draft-Akzeptanz; `req/index.md` wurde neu erzeugt.
- Tests: Extraktion (llama.cpp-`timings`, vLLM-`metrics.speculative_decoding`, Ableitung der Rate), Aggregation und CSV in `crates/core/tests/analytics.rs`; Anzeige in `frontend/src/ui/AnalyticsView.test.ts`.
- Offen: Endpunkt-Test gegen die simulierte Engine fehlt, da sie keine Draft-Felder meldet; die Erfassung ist daher auf Kernlogik-Tests gestützt.