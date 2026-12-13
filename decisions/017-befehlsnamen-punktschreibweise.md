# E-017 — Befehle des Dienstes in Punktschreibweise

- **Datum:** 13.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** Spec v1.9 §2.5 und §3.5, `crates/daemon/src/app.rs`

## Anlass

Spec v1.9 nennt die neuen Befehle des Dienstes mit Unterstrich (`gateway_target`, `gateway_set_target`). Alle vorhandenen Befehle verwenden Bereich und Punkt (`gateway.status`, `gateway.lock`, `settings.set`).

## Entscheidung

Neue Befehle folgen der vorhandenen Schreibweise `bereich.befehl`: `gateway.target`, `gateway.set_target`; die Befehle der Leitplanken entsprechend `guards.list`, `guards.get`, `guards.save`, `guards.reset`, `guards.events`. Parameter und Antworten bleiben wie in der Spec. Einstellungen behalten den Unterstrich (`gateway_fixed_name`).

## Begründung

Eine Schreibweise für alle Befehle; Clients und `infvr-ctl call` müssen keine Ausnahme kennen.

## Verworfene Alternativen

Die Namen der Spec wörtlich: zwei Schreibweisen im selben Protokoll ohne Nutzen.

## Folgen

Spec v1.9 §2.5 und §3.5 nennen die Befehle in Punktschreibweise.
