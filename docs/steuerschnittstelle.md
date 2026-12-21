# Steuerschnittstelle über HTTP

Erzeugt aus `crates/dev-server/src/control.rs` (Tabelle `ROUTES`) bei jedem `cargo test`; nicht von Hand ändern.

Benannte Adressen am Port des Server-Modus (`infvr-server`), jede eine Abbildung auf einen Befehl des Dienstes. Es gilt derselbe Schutz wie für den Server-Modus: Prüfung von `Host` und `Origin`, Zugangsschlüssel als `Authorization: Bearer …` oder Sitzung. Ändernde Adressen nehmen nur `Content-Type: application/json` an. Fehler: Statuscode und `{ "error": { "message", "type", "param", "code" } }` (`ControlError`).

Ströme sind Server-Sent Events mit `id` je Ereignis. Mit `Last-Event-ID` liefert der Strom nach, was der Speicher noch hält (je Strom die letzten 512 Ereignisse, zusammen höchstens 1 MiB); was fehlt, meldet das Ereignis `luecke` mit den fehlenden Kennungen (`StreamGap`).

Die Typen der Antworten stehen unter `frontend/src/lib/generated/`.

| Methode | Adresse | Körper | Wirkung | Befehl des Dienstes | Antwort |
|---|---|---|---|---|---|
| GET | `/api/status` | – | Zustand des Servers, Ziel des festen Modellnamens, offene Anfragen, laufende Downloads | status, gateway.target, gateway.status, downloads.list | `ControlStatus` |
| POST | `/api/switch` | `{ "preset": "…" }` | Ziel setzen und dorthin wechseln; `preset` ist Kennung oder genauer Name | gateway.set_target mit start: true | `GatewayTarget` |
| GET | `/api/profiles` | – | Templates mit Engine, Modell, Modellnamen und Regelsatz; dazu die Standard-Templates je Modell und ihre Vorlagen | presets.list, templates.list | `ControlProfiles` |
| GET | `/api/recommendations` | – | Empfehlungsliste mit Zuständen | recommendations.list | `Recommendations` |
| POST | `/api/downloads` | `{ "entry": "…", "confirm": true }` | ohne `confirm` Rückfrage (Quelle, Größe, Ziel, freier Platz), mit `confirm: true` Auftrag anlegen | downloads.start | `DownloadStart` |
| DELETE | `/api/downloads/{id}` | – | Auftrag abbrechen | downloads.cancel | `DownloadCancel` |
| GET | `/api/downloads/stream` | – | Fortschritt der Downloads als Server-Sent Events | Ereignis download | `download: DownloadJob; luecke: StreamGap` |
| GET | `/api/logs/stream` | – | Terminalausgabe der Engine als Server-Sent Events | Ereignis output | `output: LogLine; luecke: StreamGap` |
| GET | `/api/events/stream` | – | Ereignisse der Leitplanken und Wächter als Server-Sent Events | Ereignis control | `guard, stall: ControlEvent; luecke: StreamGap` |
| GET | `/api/metrics` | – | Telemetrie der GPUs, Zustand des Servers, offene Anfragen, Durchsatz | telemetry.read, status, gateway.status, server.throughput | `ControlMetrics` |
| GET | `/api/analytics` | – | Lokale Nutzungs-, Leistungs-, Zuverlässigkeits- und Energie-Statistik (`?range=24h|7d|30d|90d|all&model=…`) | analytics.summary | `AnalyticsSummary` |
