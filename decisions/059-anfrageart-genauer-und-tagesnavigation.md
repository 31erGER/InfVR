# E-059 — Anfrageart genauer und Tagesnavigation im Zeitverlauf

- **Datum:** 23.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** pi (Vorschlag)
- **Betrifft:** STAT-001/AK1, STAT-003/AK1, `crates/core/src/analytics.rs`, `crates/daemon/src/app/gateway.rs`, `crates/daemon/src/app/analytics.rs`, Ansicht „Statistik“

## Anlass

Die Spalte „Art“ zeigte für nahezu jede Anfrage nur „Chat · Werkzeuge“, weil Agenten-Clients immer Werkzeuge mitschicken. Außerdem ließ sich die „Nutzung im Zeitverlauf“ nur als ganzes Zeitfenster sehen, nicht Tag für Tag.

## Entscheidung

- `classify_request_kind` unterscheidet jetzt Fortsetzungen nach einem Werkzeug-Ergebnis (`chat_tools_followup`, `responses_tools_followup`) — geprüft werden nur Rollen (`role: "tool"`, `tool_call_id`) bzw. Typen (`function_call_output`), niemals Inhalte.
- `RequestRecord.tool_count` speichert die Länge des `tools`-Arrays (nur die Anzahl, keine Namen); die Spalte „Art“ zeigt z. B. „Chat · 12 Werkzeuge · Fortsetzung“.
- `analytics.summary` akzeptiert optional `day` (Start eines Kalendertags, lokal): Die Aggregation liefert dann nur diesen Tag in 24 Stunden-Eimern, unabhängig vom gewählten Zeitraum. Die Ansicht führt unter den Diagrammen eine Tagesnavigation (‹ Tag ›, „Zur Übersicht“), begrenzt auf den gewählten Zeitraum (24 h: 1 Tag zurück, 7 Tage: 6, 30 Tage: 29, 90 Tage: 89, Gesamt: 364).

## Begründung

Beide Erweiterungen nutzen ausschließlich Strukturmetadaten, die der Dienst ohnehin passiv sieht; keine Inhaltsauswertung, kein Zusatzaufwand für die Engine. Die Tagesansicht macht die vorhandenen Stunden-Eimer von `24h` für jeden Tag im Fenster nutzbar, ohne neue Speicherung.

## Verworfene Alternativen

- **Anfrageart aus der ersten Nachricht ableiten (z. B. „Frage“ vs. „Befehl“):** Inhaltliche Auswertung, gegen GW-014.
- **Tagesansicht clientseitig aus den Tages-Eimern:** Die Eimer enthalten keine Stundenauflösung; dafür wäre eine erneute Abfrage nötig — genau die neue `day`-Anfrage.
- **Tagesansicht als neuer Zeitraum `1d`:** Würde den 24-h-Eimer-Kontext verwischen und die Übersicht verlieren; `day` hält Zeitraum und Tag-Auswahl getrennt.

## Folgen

- `STAT-001/AK1` und `STAT-003/AK1` erweitert; `req/index.md` wurde neu erzeugt.
- Tests: Klassifikation und `count_tools`, Tagesaggregation (nur gewählter Tag, 24 Eimer) in `crates/core/tests/analytics.rs`; Tagesnavigation in `frontend/src/ui/AnalyticsView.test.ts`.
- Alte Einträge ohne `tool_count` zeigen weiterhin nur die Anfrageart ohne Anzahl.