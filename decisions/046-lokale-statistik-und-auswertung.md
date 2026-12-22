# E-046 — Lokale Statistik und Auswertung (`analytics.jsonl`, `STAT-001` bis `STAT-004`)

- **Datum:** 21.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Planfreigabe am 21.12.2026); Einzelheiten von Antigravity
- **Betrifft:** STAT-001, STAT-002, STAT-003, STAT-004, GW-014, RES-003, CTL-001, UI-012, UI-013

## Anlass

Bisher zeigt InfVR nur flüchtige Live-Kennzahlen (letzte 2 Minuten Token/s, letzte 28 Sekunden GPU-Last, letzte 20 Modellwechsel), die bei jedem Neuladen oder Neustart des Dienstes verloren gehen. Der Auftraggeber wünscht eine dauerhafte, lokale Auswertung über Nutzungszahlen, Latenz/Durchsatz, Zuverlässigkeit und GPU-/Energieverbrauch — ohne Datenschutz oder Open-Source-Sauberkeit zu verletzen.

## Entscheidung

- **Speicherformat (`STAT-002`):** Zeilengetrenntes JSON (`<Datenverzeichnis>/analytics.jsonl`) mit Dateirechten `0600`, Aufbewahrungsfrist `analytics_retention_days` (Vorgabe `90`, `0` schaltet die Aufzeichnung ab) und fester Größenobergrenze (`50 MiB`). Keine SQLite- oder C-Abhängigkeit, lesbar, absturzsicher (defekte Restzeile wird übersprungen).
- **Strenger Datenschutz (`GW-014`, `DIST-005`):** Es werden ausschließlich numerische und strukturelle Metadaten gespeichert (Zeitstempel, Modell-/Template-Name, Engine-Art, Pfad, Status, Ergebnis, Wartezeit, TTFT, Dauer, Token-Zahlen, Hardware-Abschnitte, Wächter-Ereignisse). Niemals Gesprächsinhalte, Antworten, Authorization-Header, Client-IPs oder Dateipfade; keinerlei Versand nach außen.
- **Passive Erfassung plus wählbare Stream-Nutzung (`STAT-001/AK1, AK4`):** In der Vorgabe (`analytics_include_usage = false`) leitet der Modell-Endpunkt jeden Anfragekörper unverändert durch und liest `usage`/`timings` passiv aus der Antwort. Nur auf ausdrückliche Wahl des Benutzers ergänzt InfVR bei gestreamten Vervollständigungs-Anfragen `stream_options.include_usage = true`, falls der Client das Feld nicht selbst angibt.
- **GPU-Energieerfassung nur bei bereitem Server (`STAT-001/AK3`, `RES-003/AK7`):** Der 10-Sekunden-Sammler für Auslastung, VRAM, Temperatur und Leistungsaufnahme läuft ausschließlich im Zustand „bereit“ und verdichtet zu kompakten 60-Sekunden-Einträgen mit `Wh`; im Leerlauf bleibt `telemetry.samples == 0`.
- **Oberfläche und Steuerschnittstelle (`STAT-003`, `STAT-004`):** Eigene Ansicht „Statistik“ in neuer und bisheriger Oberfläche, kompakte „Heute“-Karte auf der Startseite sowie `GET /api/analytics` an der Steuerschnittstelle.
- **Open-Source-Hygiene:** `.gitignore` schützt vor versehentlich abgelegten Laufzeit- und `.jsonl`-Dateien sowie IDE-Ordnern; `tools/check-privat.sh` prüft versionierte Dateien auf Schlüssel, GPU-UUIDs und persönliche Pfade.

## Begründung

Append-only-JSONL deckt die lokale Einzelnutzer-Last von InfVR vollständig ab, hält die Binärgröße klein, wahrt `infvr-core` I/O-frei und lässt sich ohne fremde Werkzeuge prüfen und exportieren.

## Verworfene Alternativen

- **SQLite / eingebettete Zeitreihendatenbank:** Zusätzliche C-/Build-Abhängigkeit ohne praktischen Vorteil bei wenigen tausend bis zehntausend Einträgen je Quartal.
- **Erzwungenes `include_usage` in der Vorgabe:** Würde die Regel „unveränderte Durchleitung in der Vorgabe“ (`GW-007`) verletzen und einzelne strikte Engines überraschen.

## Folgen

- `STAT-001` bis `STAT-004` stehen in `req/18` (Phase 13) und sind mit Offline-Tests abgedeckt; die Auswertung bleibt lokal, es gibt keinen Versand nach außen (`DIST-005`, `GW-014`).
- `AppSettings` erhält `analytics_retention_days` und `analytics_include_usage` (Vorgabe `false`); die Steuerschnittstelle führt `GET /api/analytics`, beide Oberflächen eine Ansicht „Statistik“.
- `tools/check-privat.sh` und `.gitignore` sichern die Open-Source-Hygiene; Laufzeit-Dateien (`analytics.jsonl`, Sessions) werden nicht versioniert.
