# Spezifikation InfVR — v1.8: Nachsteuerung (Entwurf)

- **Status:** Entwurf vom 13.12.2026. Der Auftraggeber hat am selben Tag die zugrunde liegenden Entscheidungen bestätigt und die Umsetzung freigegeben
- **Bezug:** ergänzt v1.0 bis v1.7; Rahmen für die Phasen 9 bis 13. Einzelheiten in [v1.9](infvr-v1.9-steuerungsebene.md) (Phase 9), [v1.10](infvr-v1.10-container-engines-und-downloads.md) (Phase 10) und [v1.11](infvr-v1.11-steuerschnittstelle-und-oberflaeche.md) (Phasen 11 und 12)
- **Anlass:** Zwei Eingaben des Auftraggebers vom 13.12.2026: (1) „Ich bin mittlerweile eher davon überzeugt, dass wir uns beim Frontend auf ein Webfrontend konzentrieren sollten und erst später eine native App daraus machen sollten. Schon alleine, damit ich Änderungen schneller sehe und wir etwas unabhängiger sind. Langfristig bleibt die Anforderung aus Performancegründen aber bestehen." (2) Ein mit Gemini erarbeiteter „Project Steering Brief" als Nachsteuerung, mit dem Auftrag, daraus Anforderungen und Specs abzuleiten und ab jetzt einen Ordner `decisions` zu führen.
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md): DEV-006 bis DEV-008, DIST-018 bis DIST-020 und die in v1.9 bis v1.11 genannten Requirements
- **Entscheidungen:** [`decisions/`](../decisions/index.md), E-001 bis E-015. Acht davon waren Vorschläge von Claude; der Auftraggeber hat sie am 13.12.2026 bestätigt.

## 1 — Was der Brief will und was davon schon da ist

Der Brief beschreibt eine Steuerungsebene für lokale KI auf einem Rechner mit einer GPU (AMD Radeon AI PRO R9700, 32 GB): Clients sprechen mit einer festen Adresse und einem festen Modellnamen; dahinter läuft immer genau eine Engine im Container; die Steuerungsebene wechselt, wacht und korrigiert.

| Forderung des Briefs | Stand in InfVR nach Phase 8 | Was hinzukommt |
|---|---|---|
| Dienst ohne Oberfläche als Kern | Hintergrunddienst besitzt die Engine; Server-Modus `infvr-server`, Befehlsprogramm `infvr-ctl` | Server-Modus ohne Container ausliefern (DIST-019) |
| Eine feste OpenAI-kompatible Adresse | Modell-Endpunkt, Port 8788, reicht jeden Pfad durch (GW-001, GW-007) | – |
| Fester Modellname, Ersetzen des Feldes `model` | Namen je Preset, Ersetzen nur wo die Engine den Namen nicht kennt (GW-003) | fester Name mit Ziel-Preset (GW-016, GW-017) |
| Nur eine Engine, sauberer Wechsel | höchstens ein Server, Wechsel auf Anfrage (PROC-003, GW-004) | Freigabe des GPU-Speichers prüfen (PROC-014) |
| Engines im Container | nur lokale Programme; Container nach dem MVP eingeplant (ENG-010) | Laufzeit „Container" (ENG-025 bis ENG-029) |
| Rechner prüfen (Kernel, Modulparameter, Bildschirme, Platz, Docker) | Systemprüfung und Voraussetzungen aus Rezepten (START-005, ENG-015) | weitere Prüfarten als Rezeptdaten (ENG-030, START-007) |
| Empfohlene Downloads mit Verwaltung | Nicht-Ziel | Empfehlungsliste und Downloads (DL-001 bis DL-009) |
| Anfragen korrigieren, Schleifen abbrechen | Nicht vorgesehen: unveränderte Durchleitung | Leitplanken je Preset, abschaltbar (GW-018 bis GW-021) |
| Stillstand der GPU erkennen | Telemetrie nur für die Anzeige (RES-003) | Stillstandswächter (GW-022) |
| HTTP-Adressen und Oberfläche im Stil von LM Studio | Befehlsschnittstelle, Oberfläche im Stil E1 | benannte Adressen und drei Ansichten (CTL-001 bis CTL-003, UI-006 bis UI-008) |
| llama-swap prüfen | – | geprüft, nicht eingebunden (E-006) |
| llama.cpp mit Vulkan, wahlweise | ausgeschlossen im MVP | zurückgestellt (E-012), seit 17.12.2026 in Phase 13 (ENG-031; E-040) |

## 2 — Was sich an den Grundsätzen ändert

| Grundsatz bisher (CLAUDE.md) | Neu | Entscheidung |
|---|---|---|
| Ausgeliefert als `.deb`, AppImage und Container-Image | Zuerst der Server-Modus mit Oberfläche im Browser; Desktop-Pakete folgen in Phase 12 | E-001 |
| Die App leitet Anfragen nur unverändert durch | Vorgabe bleibt; je Preset zuschaltbare Leitplanken dürfen benannte Felder ändern und Schleifen abbrechen | E-007 |
| Kein Modell-Download durch die App | Einträge der Empfehlungsliste auf ausdrückliche Aktion; keine Modellsuche | E-010 |
| Verbindungen ins Netz nur für den Engine-Bezug und die Suche nach Updates | zusätzlich für einen vom Benutzer ausgelösten Bezug aus der Empfehlungsliste | E-010 |
| Engines sind lokal installierte Programme | zusätzlich Engines im Container, gesteuert vom Dienst auf dem Rechner | E-009 |
| Keine Engine-Kenntnis im Programm | unverändert; neues Wissen steht in Rezepten, Vorlagen, Regelsätzen und der Empfehlungsliste | E-008 |
| Kein Vulkan im MVP | seit 17.12.2026 mit llama.cpp aufgehoben | E-012, abgelöst durch E-040 |

Unverändert bleiben: lose Kopplung, Parameter aus der installierten Engine, höchstens ein Server, Dienst überlebt die Oberfläche, keine Telemetrie, Geheimnisse im Schlüsselbund, Rust für die Logik, Tests ohne GPU, spec- und testgetriebenes Vorgehen.

## 3 — Web zuerst

**Hauptweg.** `infvr-server` ist ein Programm ohne Fenster, das Dienst, Modell-Endpunkt und Oberfläche bereitstellt (DIST-012). Bisher steckt es nur im Container-Image. Weil Engine-Container vom Rechner aus gestartet werden (E-009), wird es zusätzlich als eigenständiges Programm ausgeliefert (DIST-019):

```text
Rechner (Kubuntu)
 ├─ infvr-server            Benutzerdienst, 127.0.0.1:8787 Oberfläche und Befehle
 │   ├─ Modell-Endpunkt     127.0.0.1:8788  /v1/…          ← Paperclip, Pi
 │   └─ startet/beendet ──► docker run …                   genau ein Engine-Container
 ├─ Browser                 http://127.0.0.1:8787
 └─ Container-Laufzeit      Geräte /dev/kfd, /dev/dri an den Engine-Container
```

- **Artefakt:** ein Archiv `infvr-server-<version>-x86_64-linux.tar.gz` mit `infvr-server`, `infvr-ctl` und der Lizenz; gebaut mit demselben Schritt wie das Container-Image, veröffentlicht neben den übrigen Artefakten (DIST-008).
- **Start:** `./infvr-server` bindet an 127.0.0.1 und nennt die Adresse der Oberfläche. Ein zweiter Start erkennt die laufende Instanz.
- **Benutzerdienst:** `infvr-server dienst einrichten` legt eine Dienstdatei für den Benutzer an und schaltet sie ein; `infvr-server dienst entfernen` macht das rückgängig. Beides ohne Administratorrechte und nur auf diesen Befehl hin. Die bestehende Logik für den Start mit der Anmeldung (GW-010) wird wiederverwendet.
- **Geheimnisse:** Schlüsselbund des Betriebssystems, nicht die Umgebungsablage des Containers (DIST-014 gilt nur dort).
- **Schutz und Konfiguration:** DIST-015 und DIST-016 gelten unverändert.

**Desktop-Pakete.** `.deb`, AppImage und die Hülle `crates/app-tauri` bleiben im Arbeitsbereich. Die Hülle baut in Stufe 1 mit, ihre Tests ohne Fenster laufen weiter. Neue Funktionen müssen in der Hülle bis Phase 12 nicht nachgewiesen werden; `tools/package.ps1` ist für die Phasen 9 bis 11 keine Bedingung (DIST-018). Phase 12 zieht die Pakete nach und misst die Leistungsziele (DIST-020, DIST-006).

**Was sich für die Entwicklung nicht ändert.** Der Entwicklungsmodus (`tools/dev-server.ps1`, `npm run dev`) ist schon ein Weg über den Browser. Die Oberfläche bleibt eine Codebasis hinter der Transportschnittstelle (DEV-002).

## 4 — Freigaben

### 4.1 Dienst zuerst (DEV-006, E-003)

- Phasen 9 und 10 liefern Logik im Dienst, Befehle und Ereignisse, dazu Unterbefehle von `infvr-ctl`. Keine Ansichten, kein CSS.
- Prüfung per Skript (`tools/check-freigabe.sh`, neu in Phase 9): Seit dem ersten Commit der Phase 9 ist unter `frontend/src` nichts geändert außer `lib/generated` und dem Re-Export in `lib/types.ts`. Das Skript nimmt den Ausgangspunkt aus einer Datei `tools/freigabe-basis.txt` (Commit-Kennung), die mit dem Beginn der Phase 9 angelegt wird.
- **Freigabe für Phase 11**, beide Bedingungen:
  1. `pwsh tools/check-ak.ps1 -Phase 10` ohne unbegründete Lücke; alle Tests gegen simulierte Gegenstellen grün.
  2. `tools/pi-schleife.sh` (neu in Phase 9) besteht: Ein echter Pi-Client arbeitet gegen den Modell-Endpunkt mit dem festen Modellnamen. Die simulierte Engine spielt einen hinterlegten Verlauf ab: erste Antwort ein gestreamter Werkzeugaufruf, zweite Antwort der gestreamte Schlusstext. Geprüft wird: Pi hat das Werkzeug ausgeführt (eine Datei mit festem Inhalt ist entstanden), beide Anfragen sind bei der Engine bis auf das Feld `model` unverändert angekommen, Pi endet ohne Fehler. Dass das als Bedingung genügt, hat der Auftraggeber bestätigt (E-003).
- Die Freigabe wird als Entscheidung festgehalten; erst danach beginnt Phase 11.

### 4.2 Rechnerabhängige Vorgaben (DEV-007, E-004)

- Tatsachen des Rechners liest die Kernlogik über Schnittstellen, deren Umsetzung in Tests durch hinterlegte Dateien und Ausgaben ersetzt wird. Bestehende Muster: die eingespeisten Fakten der Systemprüfung (`crates/core/src/syscheck.rs`) und die Telemetriequelle (`crates/adapters/src/telemetry.rs`).
- Vorgaben, die vom Rechner abhängen, stehen in Vorlagen und Rezepten und sind als vorläufig gekennzeichnet. Die Liste der offenen Vorgaben und der zu erhebenden Tatsachen steht in E-004.
- Ab Phase 10 gibt die Systemprüfung die Tatsachen selbst aus (START-007); bis dahin erhebt sie der Auftraggeber mit den drei Befehlen aus E-004.
- **Stand 13.12.2026:** Die Monitore hängen an der R9700 (Auskunft des Auftraggebers); auf dem Zielrechner gilt damit die Fassung „Bildschirm an der GPU". Kernelversion und `cwsr_enable` reicht der Auftraggeber nach.

### 4.3 Entscheidungen (DEV-008, E-002)

Format, Status und Regeln stehen in [`decisions/README.md`](../decisions/README.md). `pwsh decisions/_tools/build-index.ps1` prüft und erzeugt den Index.

## 5 — Phasenplan

| Phase | Inhalt | Requirements | Abnahme |
|---|---|---|---|
| 9 | Steuerungsebene ohne Oberfläche | GW-016 bis GW-022, PROC-014, DEV-006 bis DEV-008, DIST-018, DIST-019 | Tests gegen simulierte Engine und simulierte Telemetrie; Pi-Schleife |
| 10 | Engines im Container, Rechnerprüfung, Vorlagen, Empfehlungsliste, Downloads; ohne Oberfläche | ENG-025 bis ENG-030, START-007, CMD-009, DL-001 bis DL-009 | Tests gegen simulierte Container-Laufzeit und simulierte Werkzeuge; Solldateien; danach Erhebung am Zielrechner (E-004) |
| 11 | Steuerschnittstelle und Ansichten | CTL-001 bis CTL-003, UI-006 bis UI-008 | erst nach Freigabe (§4.1); Abnahme der Ansichten an Bildschirmfotos wie UI-003/AK5 |
| 12 | Desktop-Pakete nachziehen | DIST-020 | `tools/package.ps1`; Leistungsziele |
| 13 | Nach dem MVP; seit 14.12.2026 zurückgestellt ins [Backlog](../backlog.md) (E-029) | ENG-010, DIST-007, ENG-031, DL-010; zurückgestellt: PROC-004, TERM-004 | – |

Reihenfolge innerhalb der Phase 9 (jeder Schritt mit rotem Test zuerst): fester Modellname → Freigabe des GPU-Speichers → Leitplanken für Anfragen → Schleifenwächter → Stillstandswächter → Server-Modus ohne Container → Pi-Schleife.

Reihenfolge innerhalb der Phase 10: simulierte Container-Laufzeit → Laufzeit „Container" mit Start und Stopp → Optionen aus dem Rezept mit Solldateien → Schema aus dem Image → Prüfarten des Rechners → Vorlagen → Empfehlungsliste und Zustände → Download-Aufträge → Paiton-Rezept.

Die Abnahme auf der Zielhardware (DEV-004) bleibt offen, bis der Rechner erreichbar ist. Sie umfasst dann zusätzlich: Wechsel zwischen einem Paiton- und einem Radiance-Preset über den festen Modellnamen, gemessene Zeit bis zur Freigabe des GPU-Speichers, Pi-Schleife mit echter Engine.

## 6 — Geprüfte und ungeprüfte Angaben des Briefs

Stand 13.12.2026. „Geprüft" heißt: an der genannten Quelle gelesen. Alles, was hier nicht steht, ist ungeprüft (E-015).

| Angabe des Briefs | Befund | Quelle |
|---|---|---|
| llama-swap wechselt Modelle anhand von `model`, kann Container starten und stoppen | **bestätigt:** YAML mit `cmd`, `cmdStop`, `aliases`, `ttl`, `filters` (`stripParams`, `setParams`, `setParamsByID`); Go, MIT. Eine Prüfung der Freigabe des GPU-Speichers nennt die Anleitung nicht | Anleitung `mostlygeek/llama-swap` |
| Paiton: „vLLM 0.29 + Paiton", Start mit Flags wie `--weights 4bit` | **abweichend:** Das Image hat ein eigenes Startprogramm (`container_entrypoint.py`); das Startskript `models/Qwen4-35B-A3B/run-qwen4-35b.sh` ruft `docker run` mit dessen Argumenten auf, nicht `vllm serve`. Die Flags des Briefs sind Argumente dieses Startprogramms | Startskript und Anleitung im Repository `Eliovp-BV/paiton-vllm-plugin` |
| Paiton: Vorgabe 4 Bit | **abweichend:** Vorgabe `--weights 3bit`; `4bit`, `3bit-lowrefusal`, `4bit-lowrefusal` wählbar | Startskript |
| Paiton: Kontext 262 000 (4 Bit), 499 000 (3 Bit) | **bestätigt:** 262 144 und 499 712 | Anleitung |
| Paiton: `--vision`, `--fast-prefill`, Präfix-Zwischenspeicher | **bestätigt**, alle in der Vorgabe aus; der Schalter heißt `--prefix-cache`. Weitere Argumente: `--kv fp8\|bf16`, `--max-model-len`, `--max-num-seqs` (Vorgabe 8), `--thinking off\|on`, `--api-key`, `--low-ram`, `--vision-max-pixels` | Startskript |
| Paiton: Image `ghcr.io/eliovp/paiton-vllm-plugin`, Marke `…20261209-r2.2` | **neuer:** Vorgabe des Startskripts ist `qwen4-35b-a3b-rocm10-vllm029-20261211-r2.3`, überschreibbar mit `--image` oder `PAITON_Q4_IMAGE` | Startskript |
| Paiton: Optionen des Containers | `--rm`, `--name paiton-qwen4-35b-<Port>`, `--device /dev/kfd`, `--device <Render-Gerät>`, `--group-add` für die Gruppen beider Gerätedateien, `--ipc host`, `-p <Adresse>:<Port>:8000`, `-v <Zwischenspeicher>:/models/cache`, wahlweise `-v <Gewichte>:/weights:ro`; läuft im Vordergrund; `--dry-run` gibt den Befehl aus | Startskript |
| Paiton: Gewichte rund 60 GB, vom Starter geladen | **abweichend:** Das Image lädt beim ersten Start in den Zwischenspeicher (Vorgabe `~/paiton-models/qwen4-35b`): 41,2 GB (3 Bit) oder 44,6 GB (4 Bit); das Image selbst rund 42 GB | Anleitung im Modellordner |
| Paiton: Hänger „0 tok/s" auf Kernel 7.0.x | **nicht belegt.** Die Anleitung nennt als geprüften Stand Linux 6.17 mit amdgpu 7.1.3 und „andere Kernel ungeprüft" | Anleitung |
| Qwen4: Sampling-Vorgaben (`temperature 1.0`, `top_p 0.95`, `top_k 20`, …) | **nicht belegt.** Die Anleitung von Paiton nennt keine Empfehlung; ihr Leistungstest lief mit `temperature 0.7`, `top-p 0.95`, `top-k 20` | Anleitung im Modellordner |
| Qwen4: Denkstufen `off\|low\|high\|xhigh`, `medium` unzulässig | **nicht belegt.** Die Anleitung nennt `--thinking off\|on` und `enable_thinking` | Anleitung im Modellordner |
| Radiance: Image `stilldeadcode/radiance`, Dateien `.rad`, kein GGUF | **bestätigt:** `model:` nimmt eine `.rad`-Datei, einen Checkpoint-Ordner oder eine Repository-Kennung; GGUF nur als Eingabe des Konverters. Letzter Stand im Repository: 2.9.0 vom 10.12.2026 | Anleitung `StillDeadcode/radiance` |
| Radiance: Schlüssel `num-speculative-tokens`, `ngram-placement`, `checkpoint-slots`, `tp`, `max-model-len`, `max-num-seqs`, `kv-cache-dtype` | **bestätigt** für 2.7.0. `ngram-placement` kennt `auto\|vram\|ram\|disk` | hinterlegte Hilfeausgabe `crates/adapters/tests/fixtures/radiance-2.7.0-help.txt` |
| Radiance: `kv-cache-dtype` mit `fp16` oder `i8` | **abweichend:** Werte sind `bf16` (Vorgabe), `i8`, `i6r`, `i4r`, `fp8`; `fp16` gibt es nicht | dieselbe Hilfeausgabe |
| Radiance: `cwsr_enable` muss eingeschaltet sein | **nicht belegt.** Die Anleitung nennt einen `amdgpu`-Treiber, der ROCm 10.1 unterstützt, und die Firmware-Einstellungen „Above 4G Decoding" und „Resizable BAR"; `cwsr` kommt nicht vor | Anleitung |
| Radiance: Start des Containers | Die Anleitung zeigt `docker pull stilldeadcode/radiance` und Compose-Dateien (`tp1.yaml`, `tp2.yaml`, `tp4.yaml`) mit einer `.env` (`RADIANCE_MODELS`, `RADIANCE_API_KEY`, Gruppennummern der Geräte). Die Dateien selbst und `docs/DOCKER.md` waren nicht lesbar | Anleitung |
| Radiance: Modell-Repository `StillDeadcode/qwen4-35b-a3b-iqr-v4` mit drei Dateien, Größen und Speicherbedarf | **nicht belegt.** Die Anleitung nennt für Qwen4 andere Repositories (`StillDeadcode/qwen4-35b-a3b-iq8r-rtn`, zwei von `gostar77`); das genannte Repository wurde nicht aufgerufen | Anleitung |
| llama.cpp: nur Vulkan mit RADV auf der R9700, kein ROCm | **widerlegt:** Das veröffentlichte Image für ROCm ist auch für `gfx1201` gebaut; das für Vulkan bringt Mesa mit. Beides ohne echte GPU geprüft (17.12.2026) | `.devops/rocm.Dockerfile`, `.devops/vulkan.Dockerfile`, `docs/docker.md` |
| GGUF-Dateien des Briefs, Namen und Größen | ungeprüft, nicht verwendet | – |
| Pi (pi.dev) als Client | **bestätigt** für Einrichtung und Aufruf: Paket `@earendil-works/pi-coding-agent` (Node ab 22.19), eigener Anbieter in `~/.pi/agent/models.json` mit `api: "openai-completions"`, `baseUrl`, `apiKey` und Modellen (`cost.*` Pflicht), Aufruf `pi -p` mit `--provider`, `--model`, `--tools`, `--no-session`, `--offline`; Werkzeug `write` mit `path` und `content`, relativ zum Arbeitsverzeichnis. **Festgestellt** mit Pi 1.10.0 über den Modell-Endpunkt (`tools/pi-schleife.sh`, 13.12.2026): Anfragen mit `stream: true`, `stream_options`, `store`, `max_completion_tokens`, `tools`; gestreamte Werkzeugaufrufe (`delta.tool_calls`, `finish_reason: "tool_calls"`) führt Pi aus und schickt das Ergebnis mit der Kennung des Aufrufs zurück; beide Anfragen kommen bis auf `model` unverändert bei der Engine an | Repository `earendil-works/pi`: `packages/coding-agent/README.md`, `docs/cli.md`, `docs/configuration.md`, `docs/models.md`, `docs/models-configuration.md`, `docs/environment-variables.md`, `src/core/tools/write.ts`; pi.dev |
| Paperclip als Client | ungeprüft | – |
| Kubuntu 26.04 mit Kernel 7.0.x, 26.10 mit 7.3.x | ungeprüft; am Rechner zu erheben (E-004) | – |

## 7 — Folgen für bestehende Dokumente

- `CLAUDE.md`: Grundsätze, Nicht-Ziele, Plattform, Vorgehen und Arbeitsregeln nach §2 und §4 angepasst.
- `req/18`: neue Requirements, Phasen 9 bis 13, Präzisierungen (u) bis (w), Abweichungen 23 bis 28; geändert: ENG-010, PROC-010, RES-003, GW-007, DIST-005 sowie die Phase von DIST-007, PROC-004, TERM-004.
- `req/19`: Zeilen zu Modellsuche und Download.
- Die Specs v1.0 bis v1.7 bleiben unverändert; wo sie den genannten Requirements widersprechen, gehen diese vor.
