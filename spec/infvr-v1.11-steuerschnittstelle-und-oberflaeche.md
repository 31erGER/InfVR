# Spezifikation InfVR — v1.11: Steuerschnittstelle, Ansichten und Desktop-Pakete (Entwurf)

- **Status:** Entwurf vom 13.12.2026. Der Auftraggeber hat am selben Tag die zugrunde liegenden Entscheidungen bestätigt und die Umsetzung freigegeben
- **Bezug:** baut auf [v1.9](infvr-v1.9-steuerungsebene.md) und [v1.10](infvr-v1.10-container-engines-und-downloads.md) auf; Stil nach v1.7; Phasen 11 und 12; Rahmen in [v1.8](infvr-v1.8-nachsteuerung.md)
- **Anlass:** Steering-Brief vom 13.12.2026, §4 und §6 Phase 3; Aussage des Auftraggebers zur nativen Anwendung
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md): CTL-001 bis CTL-003, UI-006 bis UI-008, DIST-020
- **Entscheidungen:** E-001 (Web zuerst), E-003 (Dienst zuerst), E-013 (Steuerschnittstelle)

## 1 — Voraussetzung

Phase 11 beginnt erst nach der Freigabe aus v1.8 §4.1. Bis dahin entsteht für die Funktionen der Phasen 9 und 10 keine Ansicht. Diese Spec legt deshalb nur fest, was die Ansichten leisten müssen; ihr Aufbau wird vor Beginn der Phase als Entwurf in `design/` gezeichnet und vom Auftraggeber abgenommen, wie bei Phase 8.

## 2 — Steuerschnittstelle über HTTP (CTL-001 bis CTL-003)

Benannte Adressen am Port der Oberfläche (`infvr-server`), jede eine Abbildung auf einen vorhandenen Befehl oder Ereignisstrom des Dienstes (E-013). Die Befehlsadresse `POST /api/rpc` und der Ereigniskanal bleiben; die Oberfläche nutzt weiter diese.

| Methode und Adresse | Wirkung | Befehl des Dienstes |
|---|---|---|
| `GET /api/status` | Zustand des Servers, laufendes Preset, Ziel des festen Modellnamens, Zahl offener Anfragen, laufende Downloads | `status`, `gateway_target`, `downloads` |
| `POST /api/switch` mit `{ "preset": "…" }` | Ziel setzen und dorthin wechseln | `gateway_set_target` mit `start: true` |
| `GET /api/profiles` | Presets mit Engine, Modell, Modellnamen und Regelsatz; dazu die Vorlagen | Presets, `templates` |
| `GET /api/recommendations` | Empfehlungsliste mit Zuständen | `recommendations` |
| `POST /api/downloads` mit `{ "entry": "…", "confirm": true }` | Auftrag anlegen; Antwort mit der Kennung | `download_start` |
| `DELETE /api/downloads/{id}` | Auftrag abbrechen | `download_cancel` |
| `GET /api/downloads/stream` | Fortschritt als Server-Sent Events | Ereignisse `download` |
| `GET /api/logs/stream` | Terminalausgabe der Engine als Server-Sent Events | Ereignisse der Ausgabe |
| `GET /api/events/stream` | Ereignisse der Leitplanken und Wächter | Ereignisse `guard`, `stall` |
| `GET /api/metrics` | Telemetrie der GPUs, Zustand, offene Anfragen als JSON | Telemetrie, `status` |

- **Abweichung vom Brief:** `/api/recommendations` statt `/api/catalog` (in InfVR heißt der Bestand auf dem Datenträger „Modellkatalog"); `/api/events/stream` kommt hinzu.
- **Eine Logik:** Jede Adresse ruft den Befehl auf, den auch die Oberfläche aufruft. Ein Test je Adresse vergleicht Ergebnis und Wirkung mit dem Befehl.
- **Form:** JSON mit festen Feldnamen. Die Typen entstehen wie alle Schnittstellentypen aus den Rust-Typen (ts-rs); eine erzeugte Beschreibung der Adressen liegt in `docs/`.
- **Fehler:** Statuscode und ein Feld `error` mit `message` und `code`, in der Form des Modell-Endpunkts (GW-008).
- **Ströme:** je Ereignis eine laufende Kennung; ein Client, der mit `Last-Event-ID` wiederkommt, erhält, was der Ringspeicher noch hält. Ein langsamer Client verliert Ereignisse, statt den Dienst aufzuhalten; der Strom meldet die Lücke. Endet die Verbindung, läuft für sie nichts weiter.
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

## 4 — Desktop-Pakete nachziehen (DIST-020, Phase 12)

Sobald die Ansichten der Phase 11 im Server-Modus abgenommen sind:

- Die Hülle zeigt dieselbe Oberfläche mit allen Funktionen der Phasen 9 bis 11; die Abnahmetests der Oberfläche laufen unverändert gegen sie (DEV-002/AK2).
- `tools/package.ps1` baut und prüft die Pakete Ende zu Ende wie bisher.
- Die Leistungsziele (DIST-006) werden für Server-Modus und Desktop-Paket gemessen und nebeneinander dokumentiert. Daran entscheidet sich, was die native Anwendung über die Hülle hinaus braucht; das ist eine eigene Entscheidung zu ihrer Zeit.
