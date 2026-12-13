# E-025 — Freigabe der Phase 11

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** DEV-006/AK3, AK4, AK5; E-003; Spec v1.8 §4.1, v1.11 §1; `tools/check-freigabe.sh`, `tools/freigabe-basis.txt`

## Anlass

E-003 und DEV-006 lassen Ansichten für die Funktionen der Phasen 9 und 10 erst zu, wenn alle Tests gegen simulierte Gegenstellen bestehen und eine Schleife mit einem echten Pi-Client über den Modell-Endpunkt gelaufen ist. Die Freigabe ist mit Datum und Nachweis festzuhalten (DEV-006/AK5).

## Entscheidung

Phase 11 beginnt am 13.12.2026. Der Auftraggeber hat im Gespräch angewiesen, nach Abschluss der Phase 10 zu pushen und mit Phase 11 und den folgenden Phasen selbstständig fortzufahren. Die Bedingungen aus E-003 sind erfüllt:

1. **Tests (DEV-006/AK3):** `pwsh tools/test-container.ps1` bestand am 13.12.2026 mit Formatierung, Clippy, Build und allen Tests gegen simulierte Engine, simulierte Container-Laufzeit, simulierte Download-Werkzeuge und hinterlegte Dateien des Rechners; `tools/check-ak.sh 10` meldet keine unbegründete Lücke (Stand im Commit der Phase 10).
2. **Pi-Schleife (DEV-006/AK4):** `tools/pi-schleife.sh` mit Pi 1.10.0 über den Modell-Endpunkt und den festen Modellnamen bestanden (13.12.2026, Spec v1.8 §6): gestreamter Werkzeugaufruf ausgeführt, beide Anfragen bis auf `model` unverändert bei der Engine angekommen.

Ab dem Commit der Phase 10 dürfen unter `frontend/src` Ansichten für die Funktionen der Phasen 9 und 10 entstehen. `tools/check-freigabe.sh` prüft das bis dahin; seine Prüfung für `frontend/src` entfällt mit dieser Freigabe, die für die Hülle (`crates/app-tauri/src`, DIST-018/AK4) bleibt bis Phase 12.

## Begründung

- Die Bedingungen aus E-003 sind nachgewiesen; der Auftraggeber hat den Beginn ausdrücklich angewiesen.

## Verworfene Alternativen

- **Auf eine gesonderte Bestätigung warten:** Der Auftraggeber ist abwesend und hat das selbstständige Fortfahren angewiesen.

## Folgen

- `tools/check-freigabe.sh` prüft unter `frontend/src` nicht mehr; die Prüfung der Hülle bleibt.
- Die Ansichten (UI-006 bis UI-008) entstehen nach Spec v1.11 §3; zum Vorgehen ohne vorab abgenommenen Entwurf siehe E-026.
