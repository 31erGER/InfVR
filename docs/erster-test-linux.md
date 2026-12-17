# Erster Test am Linux-Rechner: Paiton und Radiance

Anleitung für den ersten Test mit echter GPU (E-029): InfVR aus dem Quellstand bauen, als `infvr-server` starten und im Browser mit dem Assistenten zwei Modelle einrichten, zwischen denen ein Client wie Paperclip per Modellname wechselt.

**Radiance ist die Vorgabe**, bis Paiton auf diesem Rechner stabil läuft oder der Kernel gepatcht ist (E-030), und läuft in Docker (E-036). Paiton kommt danach.

Was hier als „ungeprüft“ steht, ist an Dokumentation oder Installation noch nicht belegt; genau das soll der Test zeigen. Ergebnisse bitte nach dem [Abschnitt am Ende](#was-zurückmelden) zurückmelden.

## 1. Voraussetzungen

| Was | Prüfen mit | Wofür |
|---|---|---|
| `git`, Docker | `docker version` ohne `sudo` zeigt Client **und** Server | Bauen; Radiance und Paiton laufen im Container. Fehlt der Server-Teil: Benutzer in die Gruppe `docker` aufnehmen (`sudo usermod -aG docker $USER`, neu anmelden). |
| Treiber `amdgpu` | `ls -l /dev/kfd /dev/dri/` | GPU für beide Engines |
| Gruppen `render` und `video` | `groups` | Zugriff auf `/dev/kfd` und `/dev/dri/renderD*` ohne `sudo` |
| `curl`, `tar` | `curl --version`, `tar --version` | nur für Radiance „Ohne Docker, vorgebaut“ |
| `hf` (Hugging Face CLI) | `hf version` | Modelle für Radiance aus der Empfehlungsliste; etwa `pipx install huggingface_hub` oder `uv tool install huggingface_hub`. InfVR prüft das vor dem Laden und nennt die Abhilfe. |
| Platz | `df -h ~` | Paiton: rund 45 GB für die Gewichte unter `~/paiton-models/qwen4-35b` plus das Image (laut Empfehlungsliste 39,1 GiB, ungeprüft); Radiance: je Modell 19,4 bis 43,0 GiB, dazu das Image. InfVR verlangt zusätzlich 10 GB Reserve (einstellbar). |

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

Nicht den Container-Weg (`docker compose`) nehmen: Dort läuft InfVR selbst in einem Container und kann Radiance und Paiton nicht als eigene Container starten.

## 4. Erstes Modell einrichten

Beim ersten Öffnen steht der Assistent da. Fehlt auf dem Rechner etwas, nennt er es und bietet die Abhilfe als Knopf an.

1. **Engine:** „Radiance, In Docker“ **Installieren**. InfVR lädt das Image mit `docker pull`.
2. **Modell:** Zuerst den Ordner angeben, in dem deine Modelle liegen (etwa `/home/<name>/ai/models`), und **Übernehmen**. InfVR sagt sofort, wie viele Modelle darin liegen und wie viele die Engine lesen kann. Dann eines wählen oder „Qwen4-35B-A3B, IQ4R“ **Laden**; es landet in diesem Ordner. Die Rückfrage nennt Quelle, Größe, Ziel und freien Platz.
   Welche Engine was liest: Radiance `.rad` und Hugging-Face-Ordner, vLLM Hugging-Face-Ordner, llama.cpp GGUF-Dateien (siehe [Abschnitt 7](#7-gguf-modelle-mit-llamacpp)).
3. **Template:** Ein Template ist die gespeicherte Startkonfiguration aus Engine, Modell und Einstellungen. Alles ist ausgefüllt; prüfen und **Template speichern**. Der Modellname darin ist der Name, unter dem Clients es anfragen. Die Templates liegen als kleine Textdateien in einem eigenen Ordner, vorgeschlagen wird `templates` neben dem Modellordner.
4. **Verbinden:** **Adresse einschalten**, dann **Testanfrage senden**. Darunter stehen Adresse, Schlüssel und Modellname für Paperclip und Pi.

Mit **Ändern** lässt sich jeder Schritt wieder öffnen, ohne Eingaben zu verlieren; **Beibehalten** verlässt ihn unverändert. Beide Ordner, auch ein anderer Modellordner für eine einzelne Engine, stehen später unter **Einstellungen → Ordner**.

Die Werte des Templates stammen von der Modellkarte und aus der [Radiance-Anleitung](Radiance-auf-Kubuntu-26-einrichten.md) (E-037) und sind auf diesem Rechner ungeprüft.

Im Reiter „Templates“ stehen darunter die **Standard-Templates** jedes gefundenen Modells, bei Qwen4 etwa zusätzlich für eine einzelne lange Sitzung oder mit dem N-Gramm-Speicher im Arbeitsspeicher. Sie starten ohne weitere Einrichtung und bleiben, wie sie sind; eigene Werte behältst du mit **Speichern unter …**.

## 5. Zweites Modell und Wechsel

**Weiteres Modell einrichten**, diesmal „Qwen3.8-27B, IQ5R“. Danach wechselt der Modellname in der Anfrage das Modell: InfVR beendet den laufenden Server, wartet auf den freien GPU-Speicher und startet das andere Template.

```sh
curl -s http://127.0.0.1:8788/v1/models     # nennt die Modellnamen der Templates
curl -s http://127.0.0.1:8788/v1/chat/completions -H 'Content-Type: application/json' \
  -d '{"model":"<Modellname>","messages":[{"role":"user","content":"Sag Hallo."}],"max_tokens":32}'
```

Die Startseite zeigt, welches Template läuft, und unter „Letzte Wechsel“, wie lange jeder gedauert hat.

## 6. Paiton (vLLM mit Paiton-Plugin)

1. **Start → Modell einrichten**, im ersten Schritt **Engine ändern → Weitere Möglichkeiten anzeigen → Paiton**, **Installieren**. Die Systemprüfung (Einstellungen) zeigt zu Kernel 7.0.x einen Hinweis, sonst sollte dort nichts Rotes stehen.
2. Modell und Template wie oben. Beim ersten Start lädt das Image die Gewichte selbst in den Zwischenspeicher (rund 45 GB); das dauert.
3. Bleibt Paiton bei 0 Token je Sekunde hängen, ist das der berichtete Fehler auf Kernel 7.0.x; bitte die letzten Zeilen des Terminals mitschicken.

## 7. GGUF-Modelle mit llama.cpp

1. **Start → Modell einrichten**, im ersten Schritt **Engine ändern → Weitere Möglichkeiten anzeigen → „llama.cpp – In Docker, mit Vulkan“**, **Installieren** (rund 320 MB). Die Variante mit ROCm lädt rund 7,8 GB und ist nur zum Vergleich nötig.
2. Ein GGUF-Modell aus dem Modellordner wählen. Von einem geteilten Modell (`…-00001-of-00003.gguf`) steht nur ein Eintrag da; die übrigen Teile kommen von selbst dazu.
3. Das Template „Ganz auf der GPU“ speichern und starten.
4. Im Terminal auf der Startseite nachsehen, ob die GPU gefunden ist. Steht dort `no usable GPU found`, rechnet llama.cpp auf der CPU: InfVR meldet „bereit“, aber die Antworten kommen sehr langsam.

Bisher ist nur der Betrieb ohne GPU geprüft (llama.cpp 1.2.0). Ob das Image die R9700 findet, alle Schichten auslagert und den GPU-Speicher beim Wechsel freigibt, zeigt erst dieser Test.

## Was zurückmelden

- Je Engine: Hat die Installation geklappt? Startet der Server bis „bereit“? Kommt auf die Testanfrage eine Antwort?
- Wechsel: Wie lange dauert er laut „Letzte Wechsel“, und bekommt Paperclip danach seine Antwort oder bricht es vorher ab?
- Bei Fehlern: die letzten Zeilen des Terminals auf der Startseite, oder den Absturzbericht. Wo er liegt, steht in der [Fehlersuche](fehlersuche.md#angaben-für-eine-fehlermeldung).
- Was in der Oberfläche fehlte, unklar war oder hakte.
