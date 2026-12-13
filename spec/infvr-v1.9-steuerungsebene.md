# Spezifikation InfVR — v1.9: Steuerungsebene ohne Oberfläche (Entwurf)

- **Status:** Entwurf vom 13.12.2026. Der Auftraggeber hat am selben Tag die zugrunde liegenden Entscheidungen bestätigt und die Umsetzung freigegeben
- **Bezug:** ergänzt v1.6 (Modell-Endpunkt); Phase 9; Rahmen in [v1.8](infvr-v1.8-nachsteuerung.md)
- **Anlass:** Steering-Brief vom 13.12.2026, §1, §2, §5 und §6 Phase 1
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md): GW-016 bis GW-022, PROC-014
- **Entscheidungen:** E-005 (fester Modellname), E-006 (eigener Vermittler), E-007 (Leitplanken), E-008 (Wissen in Daten), E-011 (Freigabe und Stillstand)
- **Gilt für diese Phase:** keine Ansichten (DEV-006). Jede Funktion ist über Befehle des Dienstes und `infvr-ctl` bedienbar.

## 1 — Überblick

```text
Client (Paperclip, Pi)          POST /v1/chat/completions {"model":"local-default", …}
      ▼
Modell-Endpunkt 127.0.0.1:8788
  1 Schutz (GW-015)                     unverändert
  2 Name auflösen                       fester Name → Ziel-Preset; „active" → laufender Server; sonst Preset-Name
  3 Wechsel, falls nötig (GW-004)       Stopp → GPU-Speicher frei? (PROC-014) → Start → bereit
  4 Leitplanken der Anfrage             nur mit Regelsatz am Preset: Vorgaben, Grenzen, Abbildungen
  5 Durchleiten                         Feld „model" ersetzt, sonst Byte für Byte
  6 Strom beobachten                    nur mit Regelsatz: Schleifenwächter
  7 Stillstandswächter                  immer: schweigen alle offenen Anfragen bei unbeschäftigter GPU?
      ▼
Engine auf ihrem eigenen Port
```

Schritte 1, 3 und 5 gibt es seit Phase 7. Neu sind 2 (erweitert), 4, 6, 7 und die Prüfung in 3. Ort im Code: `crates/core/src/gateway.rs` (Auflösung, Planung, Bearbeiten des Körpers) und `crates/daemon/src/app/gateway.rs` (Verbindungen, Ströme, Wächter).

## 2 — Fester Modellname (GW-016, GW-017)

### 2.1 Einstellungen

| Einstellung | Typ | Vorgabe | Bedeutung |
|---|---|---|---|
| `gateway_fixed_name` | Text | `local-default` | fester Name für das Ziel-Preset; leer schaltet ihn ab |
| `gateway_fixed_target` | Preset-Kennung oder leer | leer | Ziel-Preset |
| `gateway_active_name` | Text | `active` | Name für den laufenden Server; leer schaltet ihn ab |

Sie stehen bei den übrigen Einstellungen des Endpunkts (`AppSettings`, `gateway_*`).

### 2.2 Auflösung eines Namens

Reihenfolge, genauer Vergleich (GW-003/AK5):

1. Name gleich `gateway_fixed_name` → Ziel-Preset. Ohne Ziel oder mit gelöschtem Ziel-Preset: Fehler 404 nach GW-008 mit dem Hinweis auf die Einstellung; nichts wird gestartet.
2. Name gleich `gateway_active_name` → das laufende oder gerade startende Preset, ohne je einen Wechsel auszulösen. Verhalten wie eine Anfrage ohne Modellangabe (GW-007/AK5): läuft kein Server, 503.
3. Sonst wie bisher: Name eines erreichbaren Presets (GW-003).

In den Fällen 1 und 2 ersetzt der Endpunkt das Feld `model` durch den ersten Namen, den die Engine für das Preset kennt, mit der vorhandenen bytegenauen Ersetzung (`replace_model`). Die Antwort bleibt unverändert.

### 2.3 Eindeutigkeit

Die beiden festen Namen dürfen untereinander und mit keinem Modellnamen eines Presets zusammenfallen. Geprüft wird beim Speichern der Einstellungen und beim Speichern eines Presets; die Meldung nennt beide Seiten (wie GW-003/AK2).

### 2.4 `GET /v1/models`

Die Liste nennt zusätzlich den festen Namen, sobald ein Ziel gesetzt ist, und den Namen für den laufenden Server, solange einer läuft. Form eines Eintrags wie die übrigen, mit `owned_by: "infvr"`.

### 2.5 Befehle

| Befehl des Dienstes | Wirkung | `infvr-ctl` |
|---|---|---|
| `gateway.target` | liefert festen Namen, Ziel-Preset, laufendes Preset | `infvr-ctl ziel` |
| `gateway.set_target { preset_id, start }` | setzt das Ziel; mit `start: true` wird sofort dorthin gewechselt (nach den Regeln von GW-004 bis GW-006, GW-011) | `infvr-ctl ziel <preset> [--starten]` |

Befehle in Punktschreibweise wie die vorhandenen (E-017). `infvr-ctl ziel keins` entfernt das Ziel; `<preset>` ist Name oder Kennung.

Ein Wechsel des Ziels gilt für Anfragen, die danach eintreffen. Laufende Anfragen an das alte Ziel enden nach GW-006.

## 3 — Leitplanken der Anfrage (GW-018 bis GW-020)

### 3.1 Regelsatz

Ein Regelsatz ist eine TOML-Datei. Mitgelieferte Regelsätze liegen bei den Rezepten (`crates/adapters/assets/leitplanken/`), eigene im Datenverzeichnis unter `leitplanken/`; eine eigene Datei gleichen Namens geht vor (wie bei Rezepten, ENG-017). Ein Preset nennt höchstens einen Regelsatz und einen Schalter „angewandt" (Feld `guard: { id, enabled }` am Preset). In der Vorgabe hat kein Preset einen Regelsatz.

```toml
# qwen4-denken.toml — Vorlage. Werte aus dem Steering-Brief vom 13.12.2026, ungeprüft.
id = "qwen4-denken"
title = "Qwen4 mit Denkanteil"
checked = false
source = "Steering-Brief vom 13.12.2026, §5"
paths = ["/v1/chat/completions", "/v1/completions"]   # Vorgabe, wenn nicht genannt

[[rules]]
id = "temperatur"
kind = "default"            # Feld ergänzen, wenn es fehlt
field = "temperature"
value = 1.0

[[rules]]
id = "wiederholungsstrafe"
kind = "limit"              # Wert gegen Grenzen prüfen
field = "repetition_penalty"
max = 1.3                   # vorläufig; der Brief nennt Werte ab 1.3 als unsicher
action = "warn"             # warn | clamp | reject

[[rules]]
id = "denkstufe"
kind = "map"                # Wert durch einen anderen ersetzen
field = "reasoning_effort"
map = { medium = "high" }
```

### 3.2 Regelarten

| `kind` | Felder | Wirkung |
|---|---|---|
| `default` | `field`, `value` | Fehlt das Feld, wird es mit `value` ergänzt. Ein vorhandener Wert bleibt, auch `null`. |
| `limit` | `field`, `min` und/oder `max` (beide einschließlich), `action` | Liegt eine Zahl außerhalb: `warn` lässt sie stehen, `clamp` setzt sie auf die verletzte Grenze, `reject` beantwortet die Anfrage mit 400 nach GW-008 (Feld, Wert, Grenze). |
| `map` | `field`, `map` | Steht im Feld ein Text, der in `map` vorkommt, wird er durch den zugeordneten ersetzt. Die Zuordnung auf `false` streicht das Feld. |

- `field` ist ein Pfad aus Schlüsseln, mit Punkt getrennt (`temperature`, `chat_template_kwargs.enable_thinking`). Listen werden nicht durchlaufen.
- Regeln gelten in der Reihenfolge der Datei. Hat ein Feld nicht den Typ, den die Regel erwartet, bleibt es unverändert und ein Ereignis nennt das.
- Unbekannte `kind`, fehlende Pflichtfelder oder ein falscher Typ machen den Regelsatz ungültig. Die Prüfung vor dem Start (PROC-007) nennt Datei, Regel und Grund; das Preset startet nicht (GW-018/AK6).

### 3.3 Anwenden

- Nur für Anfragen an ein Preset mit angewandtem Regelsatz, nur für die Pfade in `paths`, nur wenn der Körper ein JSON-Objekt ist. Alles andere geht unverändert durch.
- Der Körper wird nicht neu geschrieben. Geändert werden nur die Bytes der betroffenen Felder: Ein Wert wird an seiner Stelle ersetzt, ein neues Feld als letztes Mitglied vor der schließenden Klammer seines Objekts eingefügt, ein gestrichenes Feld samt seinem Komma entfernt. Die vorhandene Ersetzung für `model` wird dafür verallgemeinert. Test: Außerhalb der genannten Felder ist der Körper bytegleich (GW-018/AK3).
- Kommt ein Schlüssel im selben Objekt doppelt vor, gilt wie bei `model` der letzte.
- `Content-Length` wird neu gesetzt; andere Kopfzeilen bleiben.

### 3.4 Sichtbarkeit

- **Ereignis** `guard` je angewandter Regel: Zeit, Preset, Regelsatz, Regel, Feld, Art (`ergänzt`, `gewarnt`, `begrenzt`, `abgebildet`, `gestrichen`, `abgewiesen`, `übersprungen`), alter und neuer Wert. Werte sind Zahlen, Wahrheitswerte oder kurze Texte der genannten Felder; Texte über 64 Zeichen werden gekürzt. Inhalte von Nachrichten kommen nie vor (GW-014). Die Ereignisse liegen in einem Ringspeicher (Vorgabe 500 Einträge) und im Ereigniskanal.
- **Kopfzeile** der Antwort: `X-InfVR-Leitplanken: temperatur,denkstufe` mit den Kennungen der Regeln, die etwas geändert oder gewarnt haben. Sie ist neben der Regelung für erlaubte Herkünfte (GW-015/AK3) die einzige hinzugefügte Kopfzeile.

### 3.5 Befehle

| Befehl | Wirkung |
|---|---|
| `guards.list` | Liste der Regelsätze mit Herkunft (mitgeliefert, eigen) und Prüfergebnis |
| `guards.get { id }`, `guards.save { id, text }`, `guards.reset { id }` | lesen, als eigene Fassung speichern (mit Prüfung), auf die Vorlage zurücksetzen |
| `guards.events` | die letzten Ereignisse |
| Preset speichern | trägt `guard: { id, enabled }` |

## 4 — Schleifenwächter (GW-021)

```toml
[stream]
content_fields = ["content", "text"]                 # Felder in choices[].delta bzw. choices[]
reasoning_fields = ["reasoning_content", "reasoning"]
repeat_count = 6          # so viele Wiederholungen unmittelbar hintereinander
repeat_min_span = 600     # die Wiederholungen umfassen zusammen mindestens so viele Zeichen
repeat_max_len = 2000     # längster Abschnitt, der als Einheit der Wiederholung zählt
reasoning_max_chars = 0   # Höchstmenge des Denkanteils; 0 = keine Grenze
on_trigger = "finish"     # finish | abort
```

Fehlt der Abschnitt `[stream]`, gibt es keinen Schleifenwächter. Die Zahlen oben sind vorläufig; welche Feldnamen eine Engine für den Denkanteil verwendet, ist an ihr zu belegen.

**Beobachten.** Der Strom wird wie bisher Stück für Stück weitergereicht (GW-007/AK2). Daneben liest ein Zerleger die Ereignisse (`data: {…}`), auch über Stückgrenzen hinweg, und entnimmt je Antwort (`choices[].index`) die Texte der genannten Felder. Nicht lesbare Ereignisse überspringt er; der Strom bleibt davon unberührt.

**Wiederholung.** Je Antwort und je Art (Inhalt, Denkanteil) hält der Wächter die letzten `repeat_count × repeat_max_len` Zeichen. Er löst aus, wenn der Schluss dieses Textes aus mindestens `repeat_count` unmittelbar aufeinanderfolgenden gleichen Abschnitten der Länge L besteht, mit 1 ≤ L ≤ `repeat_max_len`, und diese Wiederholungen zusammen mindestens `repeat_min_span` Zeichen lang sind. Gezählt werden Zeichen (Unicode-Skalarwerte), nicht Bytes; chinesische, japanische und koreanische Zeichen zählen wie alle anderen. Geprüft wird höchstens einmal je 64 neuen Zeichen, damit der Aufwand begrenzt bleibt.

**Höchstmenge.** Übersteigt die Summe der Zeichen des Denkanteils einer Antwort `reasoning_max_chars`, löst der Wächter aus.

**Auslösen.** Der Wächter wartet das Ende des laufenden Ereignisses ab, schließt dann die Verbindung zur Engine (die Engine bricht die Erzeugung ab, wie bei GW-007/AK6) und beendet die Antwort an den Client:

- `finish`: ein letztes Ereignis in der Form der bisherigen (gleiche `id`, gleiches `object`, gleiches `model`), mit leerem Inhalt und `finish_reason: "length"`, danach `data: [DONE]`.
- `abort`: die Verbindung zum Client wird ohne Abschluss geschlossen.

Ein Ereignis `guard` mit Art `strom beendet` nennt Grund (`wiederholung` oder `denkanteil`), L, Zahl der Wiederholungen und Zahl der Zeichen, aber keinen Text. Nicht gestreamte Antworten beobachtet der Wächter nicht.

**Gegenproben** (hinterlegte Ströme in den Tests): langer Quelltext mit vielen gleichen kurzen Zeilen, eine Tabelle mit Trennzeilen, eine Aufzählung mit gleichem Zeilenanfang, ein langer Strom ohne Wiederholung. Keiner davon darf auslösen.

## 5 — Stillstandswächter (GW-022)

| Einstellung | Vorgabe | Bedeutung |
|---|---|---|
| `stall_after_s` | 60 | Frist ohne Daten von der Engine |
| `stall_gpu_idle_percent` | 5 | höchste Auslastung, die als unbeschäftigt gilt |
| `stall_restart` | aus | bei Stillstand das Preset neu starten |
| `stall_restart_window_s` | 600 | höchstens ein selbsttätiger Neustart in diesem Zeitraum |

Die Werte sind Einstellungen des Dienstes; ein Regelsatz kann sie im Abschnitt `[stall]` für sein Preset überschreiben (`after_s`, `gpu_idle_percent`, `restart`).

**Erkennen.** Der Endpunkt führt je offener Anfrage an die Engine den Zeitpunkt des letzten empfangenen Bytes; bei einer Anfrage, die noch nichts empfangen hat, den Zeitpunkt des Weiterreichens. Sobald irgendeine offene Anfrage länger als die halbe Frist schweigt, fragt der Dienst die Auslastung der GPU einmal je Sekunde ab (dieselbe Quelle wie RES-003). **Stillstand** liegt vor, wenn

1. mindestens eine Anfrage offen ist,
2. **alle** offenen Anfragen seit mindestens `stall_after_s` kein Byte erhalten haben und
3. alle Messwerte der Auslastung im Fenster höchstens `stall_gpu_idle_percent` betragen. Das Fenster umfasst die Messwerte der laufenden Abfrage aus der Frist, mindestens aus den letzten 15 s, und muss mindestens 15 s abdecken; ältere Messwerte verfallen (E-018).

Eine einzelne Anfrage, die wartet, während andere Daten erhalten, ist kein Stillstand (die Engine verarbeitet nur eine begrenzte Zahl gleichzeitig). Eine lange Eingabe ist kein Stillstand, solange die GPU arbeitet.

**Melden.** Ein Ereignis `stall`: Zeit, Preset, Zahl offener Anfragen, Dauer des Schweigens, Auslastung. Je Stillstand ein Ereignis; er endet, wenn ein Byte ankommt oder keine Anfrage mehr offen ist. Ist die Auslastung nicht ermittelbar, entsteht das Ereignis nach Bedingung 1 und 2 mit dem Vermerk „Auslastung nicht verfügbar", und es wird nie selbsttätig neu gestartet.

**Neu starten.** Mit `stall_restart` beendet der Dienst den Server und startet dasselbe Preset (PROC-006, mit PROC-014). Offene Anfragen erhalten einen Fehler nach GW-008 (Status 503, Kennung `engine_stalled`); Ströme, die schon begonnen haben, werden geschlossen. Neu eintreffende Anfragen warten wie bei einem Wechsel. Nach einem selbsttätigen Neustart wird innerhalb von `stall_restart_window_s` nur noch gemeldet.

**Sparsamkeit.** Ohne schweigende Anfrage wird nichts abgefragt; RES-003/AK7 gilt sonst weiter.

## 6 — Freigabe des GPU-Speichers vor dem Start (PROC-014)

| Einstellung | Vorgabe | Bedeutung |
|---|---|---|
| `gpu_release_tolerance_mib` | 512 | zulässiger Rest über der Grundlast |
| `gpu_release_wait_s` | 30 | Wartefrist |
| `gpu_release_on_timeout` | `fail` | `fail`: Start schlägt fehl; `start`: trotzdem starten, mit Warnung |

**Grundlast.** Unmittelbar bevor der Dienst einen Engine-Prozess startet, liest er je GPU den belegten Speicher und merkt ihn sich, solange dieser Server lebt und bis der nächste gestartet ist.

**Warten.** Soll ein Server starten und hat der Dienst in seiner Laufzeit zuvor einen beendet (Stopp, Absturz, Wechsel, Neustart), prüft er vor dem Start alle 250 ms je GPU: belegt ≤ Grundlast + Toleranz. Sind alle GPUs darunter, startet er. Die Terminalausgabe erhält eine Zeile des Dienstes, etwa „GPU-Speicher frei nach 1,4 s (belegt 612 MiB, Schwelle 1 080 MiB)". Das Warten ist ein Schritt des Supervisors nach der Prüfung vor dem Start (PROC-007) und vor dem Prozess; der Zustand bleibt „prüft", die Terminalausgabe trägt den Vermerk „wartet auf GPU-Speicher"; ein neuer Zustand im Modell nach PROC-003 entsteht nicht (E-016). Ein Stopp während des Wartens bricht den Start ab.

**Ablauf der Frist.** Bei `fail` endet der Start mit einem Fehler, der belegten Speicher, Schwelle und die Einstellung nennt; für wartende Anfragen gilt die Regel „Fehlschlag" aus v1.6 §5. Bei `start` wird mit einer Warnzeile gestartet.

**Nicht ermittelbar.** Liefert die Quelle keinen Wert (keine GPU, Werkzeug fehlt), entfällt die Prüfung mit einer Zeile in der Ausgabe.

**Quelle.** Die vorhandene Telemetriequelle (für AMD `mem_info_vram_used`), über die bestehende Schnittstelle; Tests verwenden eine Datei als Quelle, die bei jeder Abfrage neu gelesen wird (`--telemetry file:<pfad>`, E-016), und schreiben darin eine Folge von Werten fort.

## 7 — Tests

Alle ohne GPU, gegen die simulierte Engine (`crates/mock-engine`). Sie wird dafür erweitert um: Abspielen eines hinterlegten Stroms, Schweigen nach N Bytes, Abspielen eines Gesprächsverlaufs (für die Pi-Schleife, v1.8 §4.1), Aufzeichnen der empfangenen Körper.

| Requirement | Kern der Tests |
|---|---|
| GW-016 | Anfrage mit festem Namen erreicht das Ziel; Bytevergleich bis auf `model` für drei Körper: Streaming, Bildanteil (`image_url`), Werkzeugschemata; Zielwechsel; kein Ziel; Namenskonflikt; `/v1/models` |
| GW-017 | laufender Server, kein Server, während eines Wechsels |
| GW-018 | ohne Regelsatz bytegleich; mit Regelsatz nur genannte Felder geändert; ungültiger Regelsatz verhindert den Start; Ereignis ohne Inhalte; Kopfzeile |
| GW-019, GW-020 | je Regelart die Fälle aus den Akzeptanzkriterien, dazu verschachtelter Pfad, falscher Typ, doppelter Schlüssel |
| GW-021 | Auslösen bei Wiederholung (lateinisch und CJK) und bei Höchstmenge; Form des Abschlusses; die vier Gegenproben; nicht gestreamt bleibt unberührt |
| GW-022 | Schweigen mit unbeschäftigter GPU meldet; Schweigen mit arbeitender GPU meldet nicht; eine von zwei Anfragen schweigt: keine Meldung; Neustart mit Begrenzung; keine Abfrage ohne schweigende Anfrage |
| PROC-014 | Start wartet, bis die simulierte Belegung unter die Schwelle fällt; Ablauf der Frist in beiden Einstellungen; nicht ermittelbar; kein Warten beim ersten Start; viele Wechsel nacheinander (Erweiterung des Tests zu GW-004/AK6) |

## 8 — Offene Punkte

1. Die Vorgaben der Wächter (§4 bis §6) sind bestätigte Ausgangswerte und am Zielrechner zu messen (E-011).
2. Die Sampling-Werte und die Abbildung der Denkstufe im mitgelieferten Regelsatz sind ungeprüft (v1.8 §6).
3. Ob Engines beim Schließen der Verbindung die Erzeugung tatsächlich abbrechen, ist für vLLM und Radiance an der Installation zu belegen; davon hängt ab, ob der Schleifenwächter die GPU sofort freigibt.
4. Wie schnell der GPU-Speicher nach dem Ende eines Containers frei ist, ist ungeprüft; die Wartefrist wird danach eingestellt.
