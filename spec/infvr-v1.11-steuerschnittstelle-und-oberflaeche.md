# Spezifikation InfVR — v1.11: Steuerschnittstelle, Ansichten und Desktop-Pakete (Entwurf)

- **Status:** Entwurf vom 13.12.2026. Der Auftraggeber hat am selben Tag die zugrunde liegenden Entscheidungen bestätigt und die Umsetzung freigegeben
- **Bezug:** baut auf [v1.9](infvr-v1.9-steuerungsebene.md) und [v1.10](infvr-v1.10-container-engines-und-downloads.md) auf; Stil nach v1.7; Phasen 11 und 12; Rahmen in [v1.8](infvr-v1.8-nachsteuerung.md)
- **Anlass:** Steering-Brief vom 13.12.2026, §4 und §6 Phase 3; Aussage des Auftraggebers zur nativen Anwendung
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md): CTL-001 bis CTL-003, UI-006 bis UI-008, DIST-020
- **Entscheidungen:** E-001 (Web zuerst), E-003 (Dienst zuerst), E-013 (Steuerschnittstelle), E-025 (Freigabe der Phase 11), E-026 (Ansichten ohne vorab abgenommenen Entwurf), E-027 (Phase 12 vor der Abnahme auf eigenem Zweig)

## 1 — Voraussetzung

Phase 11 beginnt erst nach der Freigabe aus v1.8 §4.1. Bis dahin entsteht für die Funktionen der Phasen 9 und 10 keine Ansicht. Diese Spec legt deshalb nur fest, was die Ansichten leisten müssen; ihr Aufbau wird vor Beginn der Phase als Entwurf in `design/` gezeichnet und vom Auftraggeber abgenommen, wie bei Phase 8.

**Stand:** Freigegeben am 13.12.2026 (E-025). Abweichend vom vorab abgenommenen Entwurf entstehen die Ansichten im Aufbau der Reihe D und im Stil nach E1 und werden nachträglich an Bildschirmfotos abgenommen (E-026); abgenommen am 14.12.2026.

## 2 — Steuerschnittstelle über HTTP (CTL-001 bis CTL-003)

Benannte Adressen am Port der Oberfläche (`infvr-server`), jede eine Abbildung auf einen vorhandenen Befehl oder Ereignisstrom des Dienstes (E-013). Die Befehlsadresse `POST /api/rpc` und der Ereigniskanal bleiben; die Oberfläche nutzt weiter diese.

| Methode und Adresse | Wirkung | Befehl des Dienstes |
|---|---|---|
| `GET /api/status` | Zustand des Servers, laufendes Preset, Ziel des festen Modellnamens, Zahl offener Anfragen, laufende Downloads | `status`, `gateway.target`, `gateway.status`, `downloads.list` |
| `POST /api/switch` mit `{ "preset": "…" }` (Kennung oder genauer Name) | Ziel setzen und dorthin wechseln | `gateway.set_target` mit `start: true` |
| `GET /api/profiles` | Presets mit Engine, Modell, Modellnamen und Regelsatz; dazu die Vorlagen | `presets.list`, `templates.list` |
| `GET /api/recommendations` | Empfehlungsliste mit Zuständen | `recommendations.list` |
| `POST /api/downloads` mit `{ "entry": "…", "confirm": true }` | ohne `confirm` die Rückfrage (Quelle, Größe, Ziel, freier Platz), mit `confirm: true` Auftrag anlegen; Antwort mit der Kennung | `downloads.start` |
| `DELETE /api/downloads/{id}` | Auftrag abbrechen | `downloads.cancel` |
| `GET /api/downloads/stream` | Fortschritt als Server-Sent Events | Ereignisse `download` |
| `GET /api/logs/stream` | Terminalausgabe der Engine als Server-Sent Events | Ereignisse der Ausgabe |
| `GET /api/events/stream` | Ereignisse der Leitplanken und Wächter | Ereignisse `guard`, `stall` |
| `GET /api/metrics` | Telemetrie der GPUs, Zustand, offene Anfragen als JSON | `telemetry.read`, `status`, `gateway.status` |

- **Abweichung vom Brief:** `/api/recommendations` statt `/api/catalog` (in InfVR heißt der Bestand auf dem Datenträger „Modellkatalog"); `/api/events/stream` kommt hinzu.
- **Eine Logik:** Jede Adresse ruft den Befehl auf, den auch die Oberfläche aufruft. Ein Test je Adresse vergleicht Ergebnis und Wirkung mit dem Befehl.
- **Form:** JSON mit festen Feldnamen. Die Typen entstehen wie alle Schnittstellentypen aus den Rust-Typen (ts-rs); eine erzeugte Beschreibung der Adressen liegt in `docs/`.
- **Fehler:** Statuscode und ein Feld `error` mit `message` und `code`, in der Form des Modell-Endpunkts (GW-008). Abbildung: Fehler der Anfrage 400, unbekanntes Preset 404, nicht zulässig im jetzigen Zustand 409, falscher `Content-Type` 415, Fehler beim Start oder Lesen 500.
- **Ströme:** je Ereignis eine laufende Kennung; ein Client, der mit `Last-Event-ID` wiederkommt, erhält, was der Ringspeicher noch hält (je Strom 512 Ereignisse, zusammen höchstens 1 MiB). Ein langsamer Client verliert Ereignisse, statt den Dienst aufzuhalten; der Strom meldet die Lücke. Endet die Verbindung, läuft für sie nichts weiter.
- **Schutz:** Für alle Adressen gilt DIST-015 unverändert (Prüfung von `Host` und `Origin`, Zugangsschlüssel, Sitzung). Ändernde Adressen nehmen nur `application/json` an. Ein Test geht die Tabelle der Adressen durch und prüft, dass keine ohne den Schutz antwortet (CTL-003).

## 3 — Ansichten (UI-006 bis UI-008)

Alle im Stil nach v1.7 (UI-001 bis UI-005), ohne neue Abhängigkeiten und ohne Zugriffe ins Netz aus der Oberfläche.

### 3.1 Umschalter für das Ziel (UI-006)

- Im Rahmen, von jeder Ansicht aus sichtbar: fester Modellname, Ziel (Engine, Modell, Preset), Zustand des Servers.
- Ein Handgriff öffnet die Auswahl der startbaren Presets; die Wahl setzt das Ziel und wechselt dorthin. Endet dafür ein laufender Server, fragt die Oberfläche vorher.
- Läuft ein anderes Preset als das Ziel, steht das dort, mit dem Angebot „als Ziel setzen".
- Adresse des Modell-Endpunkts und fester Name sind kopierbar.

### 3.2 Empfehlungen (UI-007)

- Karten, gruppiert nach Gruppe der Liste: Titel, Engine, Einstufung, geschätzter GPU-Speicher, Größe, Begründung, Zustand.
- „Laden" mit Rückfrage (Quelle, Größe, Ziel, freier Platz), danach Fortschritt, Geschwindigkeit und Restzeit; „Abbrechen".
- „Quelle öffnen" öffnet `source_url` in einem neuen Tab mit `rel="noopener noreferrer"`. Die Oberfläche lädt selbst nichts von dort.
- Ungeprüfte Angaben sind als solche erkennbar.
- Nach dem Laden: „Preset aus Vorlage anlegen".

### 3.3 Steuerungsebene (UI-008)

- Am Preset: Regelsatz wählen, anwenden oder abschalten; die Regeln sind lesbar.
- Ereignisse der Leitplanken und Wächter als begrenzte Liste, ohne Inhalte von Anfragen.
- Systemprüfung mit den Tatsachen des Rechners (Kernel, Modulparameter, Bildschirme, freier Platz, Container-Laufzeit).
- Durchsatz in Token je Sekunde, soweit die Engine ihn über ihre Kennzahlen meldet; sonst „nicht verfügbar". Welche Kennzahl das je Engine ist, liefert der Adapter; an den Engines zu belegen.

### 3.4 Umsetzung (Stand 13.12.2026)

- **Ort der Ansichten (E-026):** Der Umschalter steht als Karte „Ziel“ über der Liste der Presets in der Seitenleiste und ist so in jeder Ansicht sichtbar; auf schmalen Bildschirmen über der eingeklappten Liste. „Empfehlungen“ ist ein eigener Reiter zwischen „Modelle“ und „Engines“. Die Wahl des Regelsatzes steht im Editor des Presets, die Ereignisse als Kachel „Leitplanken und Wächter“ im Dashboard (nur mit Modell-Endpunkt oder vorhandenen Ereignissen), die Tatsachen des Rechners in der Systemprüfung der Einstellungen (Bereich „Rechner“), der Durchsatz in der Kachel „Server“.
- **Befehle:** Die Ansichten nutzen nur Befehle des Dienstes, die es seit Phase 9 und 10 gibt (`gateway.target`, `gateway.set_target`, `recommendations.list`, `templates.list`, `templates.preset`, `downloads.start`, `downloads.cancel`, `guards.list`, `guards.get`, `guards.events`, `system.check`), dazu `server.throughput` (neu, nur auf Anfrage, alle 2 s, solange der Server bereit ist).
- **Ereignisse:** Fortschritt der Downloads, Ereignisse der Steuerungsebene und Wechsel des Ziels kommen über die bestehende Verbindung (`download`, `control`, `gateway`); die Oberfläche hält höchstens 50 Ereignisse der Steuerungsebene.
- **Durchsatz:** Der Adapter nennt Adresse und Zähler der Kennzahl (vLLM: `/metrics`, `vllm:generation_tokens_total`, an vLLM 0.34.0 belegt; Radiance: `/metrics`, `radiance:decode_tokens_total`, je Schritt gezählt, Codeberg-Issue #376, Zähler im Image 2.10.0 enthalten); der Dienst bildet die Rate aus zwei Ständen im Abstand von 1 bis 30 s und beginnt neu, wenn der Zähler fällt. Paiton: keine belegte Kennzahl, Anzeige „nicht verfügbar“.
- **Abnahme:** `tools/bildschirmfotos.sh` fotografiert zusätzlich die Ansicht „Empfehlungen“ und die Dialoge „Ziel wechseln?“ und „Laden“ in beiden Schemata.

## 4 — Desktop-Pakete nachziehen (DIST-020, Phase 12)

Sobald die Ansichten der Phase 11 im Server-Modus abgenommen sind:

- Die Hülle zeigt dieselbe Oberfläche mit allen Funktionen der Phasen 9 bis 11; die Abnahmetests der Oberfläche laufen unverändert gegen sie (DEV-002/AK2).
- `tools/package.ps1` baut und prüft die Pakete Ende zu Ende wie bisher.
- Die Leistungsziele (DIST-006) werden für Server-Modus und Desktop-Paket gemessen und nebeneinander dokumentiert. Daran entscheidet sich, was die native Anwendung über die Hülle hinaus braucht; das ist eine eigene Entscheidung zu ihrer Zeit.

**Stand (13.12.2026, nach `main` übernommen am 14.12.2026, E-027):** Die Hülle reicht jeden Befehl und jedes Ereignis des Dienstes ohne Liste durch; die Funktionen der Phasen 9 bis 11 laufen in ihr ohne Änderung. Neu ist nur der Befehl `open_url`: Die Web-Ansicht der Hülle öffnet keine weiteren Fenster (Tauri 2.11.6, wry 0.55.1 ohne Handler für neue Fenster), deshalb öffnet die Hülle Links in einen neuen Tab im Standardbrowser des Systems (DIST-020/AK4). `tools/leistung-server.sh` misst den Server-Modus neben der Desktop-App (`docs/leistung.md`); dabei fiel auf, dass der Speicher der Ströme (§2) nur nach Zahl begrenzt war und mit gebündelter Ausgabe wuchs; er ist jetzt auch nach Größe begrenzt.
