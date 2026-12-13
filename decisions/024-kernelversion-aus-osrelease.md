# E-024 — Kernelversion aus `/proc/sys/kernel/osrelease`

- **Datum:** 13.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** START-007/AK1, ENG-030 (Prüfart `kernel`); Spec v1.10 §5.2; `crates/adapters/src/syscheck.rs`, `crates/adapters/src/prereq_check.rs`

## Anlass

Spec v1.10 §5.2 nennt als Quelle der Kernelversion den Systemaufruf `uname`. Für Tests braucht jede Tatsache des Rechners eine Fassung aus hinterlegten Dateien (DEV-007/AK1).

## Entscheidung

Die Kernelversion wird aus der Datei `/proc/sys/kernel/osrelease` gelesen; ihr Inhalt ist derselbe wie das Feld `release` von `uname`. In Tests zeigt `SystemEnv.osrelease` auf eine hinterlegte Datei.

## Begründung

- Eine Datei lässt sich in Tests ersetzen wie die übrigen Tatsachen (sysfs, mountinfo); ein Systemaufruf nicht ohne weitere Schnittstelle.

## Verworfene Alternativen

- **`uname` hinter einer Schnittstelle:** gleiche Wirkung, mehr Code.

## Folgen

- Spec v1.10 §5.2 nennt die Datei.
