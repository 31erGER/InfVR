# E-018 — Messfenster des Stillstandswächters

- **Datum:** 13.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** GW-022/AK1, Spec v1.9 §5 (Bedingung 3), `crates/core/src/stall.rs`

## Anlass

GW-022/AK1 verlangt, dass die Auslastung „in dieser Zeit“ (seit der Frist) durchgehend unter der Schwelle lag. Spec v1.9 §5 nennt dagegen „alle Messwerte seit Beginn der Abfrage, mindestens aber die der letzten 15 s“. Wörtlich genommen verhindert dann ein einziger hoher Messwert zu Beginn, etwa während einer langen Eingabe, jede spätere Meldung, solange die Anfrage schweigt; eine Engine, die nach der Eingabe hängt, bliebe unerkannt.

## Entscheidung

Es zählen die Messwerte der laufenden Abfrage, die nicht älter als die Frist sind, mindestens die der letzten 15 s (Fenster = größerer der beiden Werte). Sie müssen zusammen mindestens 15 s abdecken. Ältere Messwerte verfallen. Bei kurzer Frist (unter 30 s) meldet der Wächter deshalb erst, wenn seit Beginn der Abfrage 15 s vergangen sind.

## Begründung

Deckt sich mit GW-022/AK1 („in dieser Zeit“) und mit der Spec, solange das Schweigen etwa die Frist beträgt. Eine lange Eingabe gilt weiter nicht als Stillstand, solange die GPU arbeitet (AK2); ein Hänger danach wird eine Frist später erkannt.

## Verworfene Alternativen

- Alle Messwerte seit Beginn der Abfrage: erkennt einen Hänger nach einer langen Eingabe nicht.
- Nur der letzte Messwert: ein kurzes Absinken der Auslastung würde schon als Stillstand gelten.

## Folgen

Spec v1.9 §5, Bedingung 3, nennt das Fenster. Tests: `crates/core/tests/stall.rs` (`gw_022_ak2_gpu_arbeitet`, `gw_022_ak1_mindestens_15_s`).
