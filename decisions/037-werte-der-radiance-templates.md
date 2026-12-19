# E-037 — Werte der Radiance-Templates nach Modellkarte und Anleitung

- **Datum:** 17.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude, Bestätigung durch den Auftraggeber offen
- **Betrifft:** CMD-009, DL-001; `empfehlungen.toml`, `vorlagen/radiance-*.toml`

## Anlass

Beim Aufräumen der Empfehlungsliste am 17.12.2026 gelesen: Die Qwen4-Dateien von StillDeadcode heißen auf Hugging Face seit dem 15.12.2026 `…-df2-1215.rad`. Die bisherigen Namen gibt es dort nicht mehr; „Laden" wäre gescheitert. Zugleich nennt die Modellkarte ein Beispiel für die Konfiguration, das von den Werten der Templates abweicht, und zur zweiten Empfehlung des Auftraggebers, Qwen3.8-27B, fehlten Eintrag und Template.

## Entscheidung

- Dateinamen, Größen und GPU-Speicher stehen nach Dateiliste und Modellkarte in der Liste und gelten als geprüft. Die älteren Dateinamen stehen als `other_names` dabei, damit eine schon vorhandene Datei ihr Template findet.
- Templates für Qwen4: `kv-cache-dtype = i8` und `checkpoint-slots = 32` nach der Modellkarte statt ungesetzt und 0; Kontext 262144 nach der Anleitung des Auftraggebers statt 131072. `ngram-placement` bleibt `disk` wie auf der Modellkarte.
- Neu: Qwen3.8-27B IQ5R als Eintrag und Template mit den Werten der Anleitung. **Korrektur am 18.12.2026 (belegt an Radiance 2.10.1 auf R9700):** `kv-cache-dtype = "i8"` statt `"fp8"`, weil das Plugin `qwen35_fp8` keinen E4M3-Cache für dieses Modell unterstützt und ausdrücklich `i8` als 8-Bit-KV-Cache verlangt (übereinstimmend mit `radiance --help`). **Aktualisierung am 19.12.2026 (Wunsch des Auftraggebers: höchste Genauigkeit in beiden Fassungen):** beide Qwen3.8-27B-Fassungen setzen verlustfreien `kv-cache-dtype = "bf16"`, `state-cache-dtype = "f32"`, `vision-tower-placement = "ram"`, `memory.queue-reserve = 2`, offizielles Thinking-Sampling (`temp = 1.0`, `top-p = 0.95`, `top-k = 20`) sowie `reasoning-effort = "xhigh"` mit `reasoning-effort-map = "high=xhigh"`. Die Mehr-Agenten-Fassung (`qwen3.8-27b`) nutzt `max-num-seqs = 4`, `max-model-len = 81920`, `prefix-cache-mib = 12288`, `checkpoint-slots = 32` und `sched-policy = "throughput"`; die Einzelsitzungs-Fassung (`qwen3.8-27b-lang`) nutzt `max-num-seqs = 1`, `max-model-len = 160000`, `prefix-cache-mib = 8192`, `checkpoint-slots = 16` und `sched-policy = "latency"`. Falls `bf16` bei Desktop-Betrieb auf der R9700 zu eng wird, bleibt `i8` als 8-Bit-Ausweichwert im Template wählbar.
- Alle Templates bleiben „ungeprüft", bis sie auf dem Zielrechner liefen.

## Begründung

Die Modellkarte stammt vom Herausgeber der Dateien, und der Auftraggeber betreibt Radiance nach der Anleitung vom 16.12.2026; beides ist neuer und näher am Rechner als die Werte vom 13.12.2026.

## Verworfene Alternativen

- **`ngram-placement = ram` wie in der Anleitung:** etwas schneller, braucht aber 19 GiB gesperrten Arbeitsspeicher und damit auf dem Weg ohne Docker eine Umstellung des Rechners. Am Template jederzeit wählbar.
- **Dateinamen mit Platzhalter:** Der Befehl von Hugging Face kann Muster, der Vergleich von Größe und Ablage braucht aber einen festen Namen.

## Folgen

- Die Tabelle der Dateinamen und Größen in `spec/infvr-v1.10-container-engines-und-downloads.md` §7 ist überholt; maßgeblich ist `empfehlungen.toml`, Version 3.
- Wer die Liste in der Oberfläche bearbeitet hat, behält seine Fassung und muss die Namen dort selbst nachziehen.

## Offen

- Benennt der Herausgeber die Dateien erneut um, scheitert das Laden mit dessen Meldung; die Liste ist in der Oberfläche bearbeitbar.
- GPU-Speicher von Qwen3.8-27B: Die Modellkarte nennt keine Zahl, eingetragen ist die Größe der Datei.
