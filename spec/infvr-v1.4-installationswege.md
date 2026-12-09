# Spezifikation InfVR — v1.4: Installationswege (Entwurf)

- **Status:** Entwurf vom 09.12.2026, vom Auftraggeber noch nicht abgenommen
- **Bezug:** ergänzt v1.0 bis v1.2; gehört zusammen mit [v1.3 Inbetriebnahme](infvr-v1.3-inbetriebnahme.md) zu Phase 5
- **Anlass:** „Die neuen Launch-Wege sind 1. .deb, 2. AppImage und 3. Docker-Container. Mach die drei Installationswege möglichst einfach und flexibel, da das für ein Open-Source-Projekt wichtig für die Zugänglichkeit ist." (Auftraggeber, 09.12.2026). Auf Rückfrage: das Container-Image bleibt schlank und ohne Engine; vLLM und Radiance werden aus der App heraus bezogen.
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md), Abschnitt „Installationswege", DIST-008 bis DIST-017

## 1 — Ausgangslage

| Weg | Heute | Fehlt |
|---|---|---|
| `.deb` | wird lokal gebaut und Ende zu Ende geprüft | veröffentlichte Datei zum Herunterladen |
| AppImage | wird lokal gebaut und Ende zu Ende geprüft | veröffentlichte Datei zum Herunterladen |
| Container | nur als Entwicklungsmodus: Quellcode eingehängt, Build beim Start, Oberfläche als zweiter Prozess, simulierte GPU | eigenes Image für Anwender |

Es gibt weder einen Veröffentlichungsablauf noch `.github/workflows`. Alles Weitere baut darauf auf, dass eine Version als Ganzes veröffentlicht wird.

## 2 — Eine Veröffentlichung, drei Wege

Ein Versions-Tag (`v<Version>`) löst einen automatischen Ablauf aus, der aus demselben Quellstand baut, prüft und veröffentlicht:

| Ergebnis | Ort | Name |
|---|---|---|
| `.deb` | GitHub-Release | `infvr_<Version>_amd64.deb` und gleichbleibend `infvr_amd64.deb` |
| AppImage | GitHub-Release | `InfVR-<Version>-x86_64.AppImage` und gleichbleibend `InfVR-x86_64.AppImage` |
| Compose-Datei | GitHub-Release | `compose.yaml` |
| Prüfsummen | GitHub-Release | `SHA256SUMS` |
| Container-Image | GitHub Container Registry | `ghcr.io/31erger/infvr:<Version>` und `:latest` |

Die gleichbleibenden Namen erlauben Adressen der Form `…/releases/latest/download/<Name>`, die in der Anleitung nie veralten. Der Ablauf verwendet die vorhandenen Skripte (`tools/ci.sh`, `tools/package.sh`, `tools/fresh-start.sh`); veröffentlicht wird nur, wenn die Gesamtprüfung und die Ende-zu-Ende-Prüfung der Pakete bestanden sind. Die Version kommt aus `Cargo.toml`; ein Tag, der davon abweicht, bricht den Ablauf ab.

## 3 — Weg 1: `.deb`

```sh
curl -LO https://github.com/31erGER/InfVR/releases/latest/download/infvr_amd64.deb
sudo apt install ./infvr_amd64.deb
```

Dann „InfVR" im Anwendungsmenü oder `infvr` im Terminal.

- Abhängigkeiten sind im Paket deklariert; `apt` löst sie auf.
- Eine neuere Version wird genauso installiert und ersetzt die alte; Presets, Katalog und Engines bleiben.
- `sudo apt remove infvr` entfernt das Programm; die Daten des Benutzers bleiben und sind in `docs/installation.md` mit ihren Orten genannt.
- Unterstützt: Debian 13, Ubuntu 24.04 und neuer (wie heute geprüft).

## 4 — Weg 2: AppImage

```sh
curl -LO https://github.com/31erGER/InfVR/releases/latest/download/InfVR-x86_64.AppImage
chmod +x InfVR-x86_64.AppImage
./InfVR-x86_64.AppImage
```

- Keine Installation, keine Administratorrechte.
- Ohne FUSE startet es mit `./InfVR-x86_64.AppImage --appimage-extract-and-run`; das steht als ein Satz in `docs/fehlersuche.md`.
- Aktualisieren heißt: Datei ersetzen.
- Auf Wunsch trägt sich die App ins Anwendungsmenü ein (Einstellungen → „Ins Anwendungsmenü eintragen") und wieder aus.

**Laufender Dienst einer älteren Version.** Bei `.deb` und AppImage kann nach einer Aktualisierung noch der Hintergrunddienst der alten Version laufen. Die neue Oberfläche erkennt das (PROC-012 AK6) und bietet an, den Dienst zu ersetzen: sofort, wenn kein Server läuft; bei laufendem Server nach Rückfrage, weil der Server dabei endet.

## 5 — Weg 3: Container

```sh
curl -LO https://github.com/31erGER/InfVR/releases/latest/download/compose.yaml
docker compose --profile amd up -d     # oder: nvidia, cpu
```

Dann http://127.0.0.1:8787 öffnen.

### Das Image

- **Schlank und ohne Engine.** Es enthält das Programm im Server-Modus (§5.1), die eingebaute Oberfläche und was der Bezug von Engines über die App braucht (`uv`, `git`, `curl`, Zertifikate). Engines installiert die App in das Datenvolumen (v1.5); sie überleben den Wechsel des Images.
- Dienst und Engine laufen als gewöhnlicher Benutzer, nicht als root. Nur der Startschritt, der die Gruppen der GPU-Geräte übernimmt (§5.2), läuft mit erhöhten Rechten und gibt sie danach ab.
- Meldet seinen Zustand über eine Zustandsprüfung des Containers.
- Zielgröße unter 400 MB; zu messen.

### 5.1 Server-Modus

Im Container gibt es kein Fenster. Ein Programm (`infvr-server`) vereint Hintergrunddienst und Oberfläche und liefert beides über einen Port aus. Es ist die Fortführung des heutigen Entwicklungsservers mit drei Unterschieden: Die Oberfläche ist in das Programm eingebaut, es braucht keinen Quellcode und keinen Build beim Start, und es gelten die Schutzregeln aus §5.4.

Das Schließen des Browser-Tabs entspricht dem Schließen des Fensters: Der Server der Engine läuft weiter, das Wiederöffnen zeigt dieselbe Instanz.

### 5.2 Compose-Datei

Eine Datei deckt die üblichen Fälle ab und ist ohne Änderung startbar. Der GPU-Hersteller wird beim Start als Profil gewählt: `amd`, `nvidia` oder `cpu`. Alles Weitere ist optional und wird über eine `.env`-Datei daneben oder Umgebungsvariablen angepasst:

| Variable | Vorgabe | Wirkung |
|---|---|---|
| `INFVR_MODELLE` | leer | Ordner des Rechners, nur lesend unter `/modelle` eingehängt |
| `INFVR_HF_CACHE` | leer | Hugging-Face-Cache des Rechners; eingehängt, damit vorhandene Modelle erscheinen und die Engine dorthin laden kann |
| `INFVR_PORT` | `8787` | Port der Oberfläche auf dem Rechner |
| `INFVR_MODELL_PORT` | `8788` | Port des Modell-Endpunkts (v1.6) auf dem Rechner |
| `INFVR_DATEN` | Volume `infvr-daten` | Ort der Daten; ein Ordner des Rechners ist möglich |

- Veröffentlichte Ports sind an `127.0.0.1` gebunden.
- GPU-Zugriff je Profil: `nvidia` über das NVIDIA Container Toolkit, `amd` durch Durchreichen von `/dev/kfd` und `/dev/dri`, `cpu` ohne Geräte. Ein Profil ist nötig, weil Docker den Start verweigert, wenn ein durchgereichtes Gerät auf dem Rechner fehlt.
- Die Gruppen der GPU-Geräte (`render`, `video`) haben auf jedem Rechner andere Nummern. Der Startschritt des Containers liest deshalb die Gruppen der durchgereichten Geräte aus und nimmt den Benutzer des Dienstes in sie auf. Der Anwender muss dafür nichts ermitteln oder eintragen.
- Passt das gewählte Profil nicht zum Rechner, sagt die Systemprüfung (v1.3 §5), was fehlt.

Die genauen Schalter für AMD und NVIDIA sind an der Dokumentation der Engines zu belegen und auf der Zielhardware nachzuweisen (DEV-004). Aus den Anleitungen bekannt: vLLM nennt für NVIDIA `--gpus all` und `--ipc=host`; Radiance nennt für AMD `--device /dev/kfd --device /dev/dri`, die Gruppen `render` und `video` und `--security-opt seccomp=unconfined`.

### 5.3 Daten und Geheimnisse

- Alle Daten liegen unter `/daten` (Konfiguration, Engines, Zwischenspeicher, Protokolle). Das Layout darunter ist dasselbe wie bei den Desktop-Paketen; wer denselben Ordner verwendet, kann zwischen den Wegen wechseln.
- Im Container gibt es keinen Schlüsselbund. Geheimnisse kommen von außen: als Umgebungsvariable (z. B. `HF_TOKEN`) oder als eingehängte Geheimnis-Datei. Die App reicht sie an die Engine durch und schreibt sie nie in Presets, Katalog oder Protokolle. In der Oberfläche eingegebene Geheimnisse gelten nur, solange der Container läuft; die Oberfläche sagt das.

### 5.4 Schutz des Server-Modus

Die Oberfläche kann Programme starten. Wer sie erreicht, kontrolliert den Rechner im Rahmen des Containers. Deshalb:

- **Nur vom eigenen Rechner.** Die Compose-Datei veröffentlicht nur an `127.0.0.1`.
- **Schutz vor fremden Webseiten.** Der Server weist Anfragen ab, deren `Host` oder `Origin` nicht zu den erlaubten Namen gehört (Vorgabe: `127.0.0.1`, `localhost` mit dem eigenen Port). Das verhindert, dass eine geöffnete Webseite die Oberfläche fernsteuert.
- **Zugangsschlüssel.** Ist `INFVR_ZUGANG` gesetzt, verlangt der Server diesen Schlüssel. Wer die Ports über den eigenen Rechner hinaus veröffentlicht, muss ihn setzen; der Server gibt beim Start eine deutliche Warnung aus, wenn er fehlt. Das Veröffentlichen ins Netz ist nicht der vorgesehene Weg (der Auftraggeber nutzt denselben Rechner) und bleibt eine bewusste Handlung.

## 6 — Einheitliche Konfiguration

Alle drei Wege verwenden dieselben Namen:

| Was | Umgebungsvariable | Vorgabe Desktop | Vorgabe Container |
|---|---|---|---|
| Konfiguration | `INFVR_CONFIG_DIR` | `~/.config/infvr` | `/daten/config` |
| Daten (Engines, Rezepte) | `INFVR_DATA_DIR` | `~/.local/share/infvr` | `/daten/data` |
| Zwischenspeicher | `INFVR_CACHE_DIR` | `~/.cache/infvr` | `/daten/cache` |
| Zustand, Protokolle | `INFVR_STATE_DIR` | `~/.local/state/infvr` | `/daten/state` |

Jedes Programm nennt mit `--help` seine Schalter und die zugehörigen Variablen; `--version` nennt die Version. Die Tabelle steht einmal in `docs/installation.md`.

## 7 — Gestrichen und nicht enthalten

- **„Nativ aus dem Quellcode starten" ist kein Installationsweg mehr**, sondern Teil von `docs/entwicklung.md`.
- **Kein Paketarchiv für `apt`**, keine Flatpak- oder Snap-Pakete, keine Pakete für andere Architekturen. Sinnvolle spätere Ergänzungen, hier nicht gefordert.
- **Kein Image mit vorinstallierter Engine.** Auf Rückfrage so entschieden; die Engine kommt über die App.
- **Keine Benachrichtigung über neue Versionen von InfVR selbst.** Die App zeigt ihre Version; aktualisiert wird über den jeweiligen Weg.

## 8 — Tests

- **Veröffentlichungsablauf:** lokal als Trockenlauf ausführbar, der alle Ergebnisse baut und benennt, ohne etwas hochzuladen; geprüft werden Namen, Prüfsummen und die Übereinstimmung von Tag und Version.
- **`.deb` und AppImage:** wie heute Ende zu Ende und auf frischen Distributionen; zusätzlich Aktualisierung von einer älteren auf die neue Version mit laufendem altem Dienst.
- **Image:** Start ohne Netz und ohne GPU; Zustandsprüfung; Benutzer ist nicht root; Oberfläche und Schnittstelle antworten auf demselben Port; Bezug einer Engine nach Vorlage ins Datenvolumen und Erhalt nach Wechsel des Images (mit Netz, wie `tools/test-vllm.ps1 bezug`).
- **Schutz:** Anfragen mit fremdem `Host` oder `Origin` werden abgewiesen; mit gesetztem Zugangsschlüssel ohne Schlüssel ebenso.
- **Compose-Datei:** jedes Profil wird mit `docker compose config` geprüft; das Profil `cpu` wird gestartet. Der Startschritt für die Gerätegruppen wird gegen nachgebildete Gerätedateien mit fremden Gruppennummern geprüft.
- **Auf Zielhardware (DEV-004):** GPU-Zugriff aus dem Container für AMD und NVIDIA.

## 9 — Offen

1. **GPU-Zugriff für AMD im Container.** Die Schalter sind aus der Radiance-Anleitung übernommen, für vLLM mit ROCm nicht belegt; die Übernahme der Gerätegruppen beim Start ist ein Vorschlag. Beides ist auf der Zielhardware nicht geprüft.
2. **Veröffentlichung braucht Rechte am Repository.** Der Ablauf schreibt Releases und Images; die Einstellungen dafür nimmt der Auftraggeber auf GitHub vor.
3. **Signieren der Pakete.** Bisher nur Prüfsummen. Signaturen wären der nächste Schritt für Vertrauen in die Downloads.
