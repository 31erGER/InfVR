# Erster Test am Linux-Rechner: Paiton und Radiance

Anleitung für den ersten Test mit echter GPU (E-029): InfVR aus dem Quellstand bauen, als eigenständiges Programm `infvr-server` starten und im Browser je einen Server mit **Radiance** (vorgebaut, als gewöhnliches Programm) und mit **Paiton** (vLLM mit dem Paiton-Plugin, im eigenen Container) starten.

**Radiance ist die Vorgabe**, bis Paiton auf diesem Rechner stabil läuft oder der Kernel gepatcht ist (E-030): Es steht in der Empfehlungsliste vorn, und das erste Preset aus einer Radiance-Vorlage wird selbsttätig Ziel des festen Modellnamens `local-default`. Deshalb kommt Radiance in dieser Anleitung zuerst.

Was hier als „ungeprüft“ steht, ist an Dokumentation oder Installation noch nicht belegt; genau das soll der Test zeigen. Ergebnisse bitte nach dem [Abschnitt am Ende](#was-zurückmelden) zurückmelden.

## 1. Voraussetzungen

| Was | Prüfen mit | Wofür |
|---|---|---|
| `git`, Docker | `docker version` ohne `sudo` zeigt Client **und** Server | Bauen; Paiton läuft im Container. Fehlt der Server-Teil: Benutzer in die Gruppe `docker` aufnehmen (`sudo usermod -aG docker $USER`, neu anmelden). |
| Treiber `amdgpu` | `ls -l /dev/kfd /dev/dri/` | GPU für beide Engines |
| Gruppen `render` und `video` | `groups` | Zugriff auf `/dev/kfd` und `/dev/dri/renderD*` ohne `sudo` |
| `curl`, `tar` | `curl --version`, `tar --version` | Radiance „Vorgebaut“ lädt das Image ohne Docker |
| `hf` (Hugging Face CLI) | `hf version` | Modelle für Radiance aus der Empfehlungsliste; etwa `pipx install huggingface_hub` oder `uv tool install huggingface_hub`. InfVR prüft das vor dem Laden und nennt die Abhilfe. |
| Platz | `df -h ~` | Paiton: rund 45 GB für die Gewichte unter `~/paiton-models/qwen4-35b` plus das Image (laut Empfehlungsliste 39,1 GiB, ungeprüft); Radiance: Modell 37,7 bis 38,9 GiB, Image 391 MiB (ungeprüft). InfVR verlangt zusätzlich 10 GB Reserve (einstellbar). |

## 2. Tatsachen des Rechners

Diese Werte hängen vom Rechner ab und werden nicht geraten (E-004). Für den Zielrechner sind sie seit dem 14.12.2026 bekannt; neu erheben nur nach einem Wechsel von Kernel oder Hardware:

```sh
uname -r                                        # bekannt: 7.0.0-48-generic
cat /sys/module/amdgpu/parameters/cwsr_enable   # bekannt: 1 (laut Steering-Brief für Radiance nötig, ungeprüft)
ls -l /dev/dri/by-path/                         # bekannt: 03:00.0 → card1, renderD128; 7b:00.0 → card0, renderD129
lspci -nn | grep -iE 'vga|display'              # bekannt: R9700 [1002:7551] an 03:00.0
```

**Kernel 7.0.0-48:** Das Rezept für Paiton warnt bei Kernel 7.0.x. Laut Steering-Brief bleibt Paiton dort bei „0 tok/s“ hängen; die Anleitung von Paiton nennt als geprüft nur Linux 6.17 mit amdgpu 7.1.3. Beides ist unbelegt, InfVR zeigt deshalb nur einen Hinweis und startet trotzdem. Ob Paiton auf deinem Kernel Token erzeugt, ist eine der Fragen dieses Tests.

**Zwei Grafikgeräte (bekannt seit 14.12.2026):** `0000:03:00.0` mit `card1` und `renderD128`, `0000:7b:00.0` mit `card0` und `renderD129`. Ohne weitere Angabe nimmt InfVR die GPU mit dem ersten Render-Gerät, also `renderD128` an `0000:03:00.0`: Paiton bekommt dieses Gerät in den Container, und die Vorlagen prüfen an `card1`, ob dort die Bildschirme hängen. `0000:03:00.0` ist die R9700 (bestätigt mit `lspci -nn -s 03:00.0`: `[1002:7551]`); die Vorgabe passt also, `HIP_VISIBLE_DEVICES` muss nicht gesetzt werden.

## 3. Bauen und starten

```sh
cd ~/Projekte/InfVR            # oder wo der Klon liegt
git pull
bash tools/server-archiv.sh bauen
mkdir -p ~/Programme
tar -xzf dist/infvr-server-*-x86_64-linux.tar.gz -C ~/Programme
~/Programme/infvr-server/infvr-server
```

Der Bau läuft in Containern und braucht nur Docker. Er baut zuerst die Oberfläche (Node), dann mit Rust die beiden Programme `infvr-server` (Dienst, Modell-Endpunkt und eingebettete Oberfläche in einem Prozess) und `infvr-ctl` (Befehlsprogramm) und packt sie mit der Lizenz ins Archiv. Das Skript nennt jeden Schritt und zeigt die Ausgabe von Docker und cargo laufend; der erste Bau lädt Basis-Images und Pakete und dauert einige Minuten, spätere nutzen den Zwischenspeicher. Das Programm nennt die Adresse, in der Vorgabe `http://127.0.0.1:8787`; im Browser öffnen. Beenden mit Strg+C; laufende Server der Engines beendet InfVR dabei mit.

Nicht den Container-Weg (`docker compose`) nehmen: Dort läuft InfVR selbst in einem Container und kann Paiton nicht als eigenen Container starten.

## 4. Systemprüfung

**Einstellungen → Systemprüfung.** Sie nennt Treiber, Gerätedateien, Gruppen und Kernel. Erwartet: ein Hinweis zu Kernel 7.0.x für Paiton, sonst keine Mängel. Ein Bildschirmfoto der Liste hilft bei der Auswertung.

## 5. Radiance (vorgebaut, Vorgabe)

1. **Engines → Engine beziehen → Radiance**, Variante „Vorgebaut (AMD, aus dem Image)“, Version `latest` oder die neueste Marke. InfVR lädt das Image ohne Docker mit `curl` von Docker Hub und entpackt es in sein eigenes Verzeichnis. Der Betrieb mit GPU außerhalb eines Containers ist ungeprüft.
2. **Empfehlungen:** etwa „Qwen4-35B-A3B IQ4R v4 (Radiance)“ **Laden**. Die Rückfrage nennt Quelle, Größe, Ziel und freien Platz; geladen wird mit `hf download`.
3. Danach am Eintrag **Preset aus Vorlage anlegen**. Die Vorlage setzt `max-num-seqs` 4, weil die Bildschirme an der R9700 hängen (Wert des Briefs, vorläufig). Hat `local-default` noch kein Ziel, wird dieses Preset sein Ziel; die Ansicht sagt das, und die Karte **Ziel** zeigt es.
4. **Parameter:** Preset prüfen; die Vorschau zeigt die erzeugte YAML-Konfiguration.
5. **Dashboard → Starten.** Die Ausgabe steht im Terminal des Dashboards. Ist der Server bereit: **Smoke-Test** mit einem kurzen Prompt, danach **Beenden**; InfVR wartet, bis der GPU-Speicher frei ist.

## 6. Paiton (vLLM mit Paiton-Plugin)

1. **Engines → Engine beziehen → Paiton**, Variante „Paiton: Qwen4-35B-A3B“. Marke des Images und Zwischenspeicher für die Gewichte wie vorgegeben lassen. **Bezug starten** lädt das Image mit `docker pull` als Auftrag mit Fortschritt; danach steht die Installation in der Liste.
2. **Empfehlungen:** Der Eintrag „Paiton: Image für Qwen4-35B-A3B (ROCm)“ steht danach auf „geladen“. Dort **Preset aus Vorlage anlegen** (Gewichte 3bit; die Vorlage 4bit gibt es ebenso). Felder, die die Vorlage offen lässt, nennt die Ansicht; der Kontext ist als vorläufig markiert. Das Ziel von `local-default` bleibt dabei, wie es ist.
3. **Parameter:** Preset prüfen. Die Vorschau zeigt den vollständigen `docker run`-Befehl mit `--device /dev/kfd` und dem gewählten `renderD*`.
4. **Dashboard → Starten.** Beim ersten Start lädt das Image die Gewichte selbst in den Zwischenspeicher (rund 45 GB); das dauert. Die Ausgabe steht im Terminal des Dashboards.
5. Ist der Server bereit: **Smoke-Test** im Dashboard mit einem kurzen Prompt. Danach **Beenden**; InfVR wartet, bis der GPU-Speicher frei ist. Bleibt Paiton bei 0 Token je Sekunde hängen, ist das der berichtete Fehler auf Kernel 7.0.x; bitte die letzten Zeilen des Terminals mitschicken.

## 7. Optional: Modell-Endpunkt und fester Modellname

**Dashboard, Kachel „Modell-Endpunkt“: Schalter „eingeschaltet“.** Danach nimmt `http://127.0.0.1:8788/v1` Anfragen an. Mit dem Modellnamen `local-default` geht jede Anfrage an das in der Karte **Ziel** gewählte Preset, nach Abschnitt 5 also an das Radiance-Preset. Ein Wechsel zwischen dem Paiton- und dem Radiance-Preset beendet den laufenden Server, wartet auf den freien GPU-Speicher und startet das andere.

```sh
curl -s http://127.0.0.1:8788/v1/chat/completions -H 'Content-Type: application/json' \
  -d '{"model":"local-default","messages":[{"role":"user","content":"Sag Hallo."}],"max_tokens":32}'
```

## Was zurückmelden

- Je Engine: Hat der Bezug geklappt? Startet der Server bis „bereit“? Kommt beim Smoke-Test eine Antwort, und wie viele Token je Sekunde zeigt das Dashboard?
- Bei Fehlern: die letzten Zeilen des Terminals im Dashboard, oder den Absturzbericht. Wo er liegt, steht in der [Fehlersuche](fehlersuche.md#angaben-für-eine-fehlermeldung).
- Was in der Oberfläche fehlte, unklar war oder hakte.
