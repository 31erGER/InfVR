# Fehlersuche

Erster Schritt bei jeder Störung ist die **Systemprüfung**: in der Oberfläche unter Einstellungen → Systemprüfung, im Terminal mit

```sh
infvr-ctl check
```

Sie zeigt je Punkt ein Ergebnis – GPU, Engines, Voraussetzungen, Verzeichnisse, Ports, Schlüsselbund, im Container zusätzlich die durchgereichten Geräte – und nennt bei einem Mangel in einem Satz die Abhilfe. Oberfläche und Befehl liefern dasselbe Ergebnis; es lässt sich als Text kopieren und enthält keine Geheimnisse. Im Container: `docker compose exec <profil> infvr-ctl check`.

## Start der Anwendung

**`infvr-server` meldet „Adresse 127.0.0.1:8787 ist belegt“.** Meist läuft InfVR schon im Container: Die Compose-Datei startet den Container mit `restart: unless-stopped` nach jedem Neustart wieder. `docker compose ls -a` nennt das Projekt, `docker compose -p <Projekt> down` beendet es dauerhaft. Sonst zeigt `ss -ltnp | grep :8787` das Programm am Port; ein anderer Port geht mit `--listen 127.0.0.1:<Port>`.

**Das AppImage startet nicht und meldet fehlendes FUSE.** Ohne FUSE startet die Anwendung mit `./InfVR-x86_64.AppImage --appimage-extract-and-run`.

**Das AppImage startet nicht, die Meldung nennt eine fehlende Bibliothek.** Das AppImage bringt die Web-Ansicht mit, nimmt aber GTK 3 und die Grafiktreiber vom System. Auf einer Installation ohne Desktop fehlen sie; dort ist der [Container-Weg](../README.md#installation-im-container) der passende.

**`apt install ./infvr_amd64.deb` meldet nicht erfüllbare Abhängigkeiten.** Das Paket setzt Debian 13, Ubuntu 24.04 oder neuer voraus. Auf älteren Distributionen fehlt die benötigte Version der Web-Ansicht; dort das AppImage verwenden.

**Die Oberfläche meldet einen Dienst einer anderen Version.** Nach einer Aktualisierung läuft der Hintergrunddienst der alten Version weiter, solange er einen Server hält. Die Oberfläche bietet an, ihn zu ersetzen; läuft ein Server, wird er dabei nur nach Bestätigung beendet. Wer ablehnt, behält den alten Dienst, bis der Server gestoppt ist.

**Das Fenster wurde geschlossen, der Server läuft weiter.** Das ist beabsichtigt: Der Hintergrunddienst besitzt den Engine-Prozess. Die Anwendung erneut öffnen zeigt dieselbe Instanz mit ihrer Ausgabe; `infvr-ctl status` zeigt den Stand, `infvr-ctl stop` beendet den Server.

## Container

**Die Oberfläche antwortet mit „Anfrage abgewiesen: Host …“.** Der Server nimmt nur Anfragen unter den erlaubten Namen an, in der Vorgabe `127.0.0.1:<Port>` und `localhost:<Port>`. Wer die Oberfläche unter einem anderen Namen anspricht, nennt ihn in `INFVR_ERLAUBTE_NAMEN`.

**Der Container startet nicht und verlangt einen Zugangsschlüssel.** Sobald ein Port nicht nur am eigenen Rechner veröffentlicht ist, verweigert der Server den Start ohne `INFVR_ZUGANG`. Entweder den Schlüssel setzen oder den Port wieder nur an `127.0.0.1` veröffentlichen.

**Der Port ist belegt.** `INFVR_PORT` (Oberfläche) und `INFVR_MODELL_PORT` (Modell-Endpunkt) wählen andere Ports auf dem Rechner, siehe [Variablen der Compose-Datei](installation.md#variablen-der-compose-datei).

**Die Engine sieht keine GPU.** Die Systemprüfung nennt je Gerät, ob es durchgereicht und für den Benutzer des Dienstes zugänglich ist. Fehlt es: das passende Profil verwenden (`amd` oder `nvidia`) und prüfen, ob die Treiber und – bei NVIDIA – das NVIDIA Container Toolkit auf dem Rechner eingerichtet sind. Treiber und GPU-Laufzeiten installiert InfVR nie selbst.

**Das Profil `amd` startet nicht, Docker meldet, dass `/dev/kfd` fehlt.** Zuerst auf dem Rechner `ls /dev/kfd` prüfen: Fehlt die Datei auch dort, ist der Treiber `amdgpu` nicht geladen. Ist sie vorhanden, läuft Docker vermutlich als Docker Desktop. Dessen Dienst arbeitet unter Linux in einer virtuellen Maschine, in der es die Gerätedateien des Rechners nicht gibt (beobachtet am 10.12.2026; für NVIDIA unter Docker Desktop ungeprüft). `docker info --format '{{.OperatingSystem}}'` antwortet dann mit `Docker Desktop`. Abhilfe: Docker Engine direkt auf dem Rechner installieren ([Anleitung von Docker](https://docs.docker.com/engine/install/)) und mit `docker context use default` dorthin wechseln. Images und Volumes aus Docker Desktop gibt es dort nicht: Das Image wird neu geladen, und das Daten-Volume beginnt leer; wer Daten behalten will, gibt in `INFVR_DATEN` einen Ordner des Rechners an. Das Profil `cpu` läuft auch unter Docker Desktop. Docker installiert InfVR nie selbst.

**Eine Engine im Container (etwa Paiton) startet nicht: „Container-Laufzeit docker nicht erreichbar“.** Im Container-Weg läuft InfVR selbst in einem Container und hat keinen Zugriff auf die Container-Laufzeit des Rechners; das Image reicht ihren Socket bewusst nicht hinein (ENG-026/AK8). Engines im eigenen Container betreibt das [eigenständige Programm](../README.md#installation-als-eigenständiges-programm) auf dem Rechner. Dort muss der Benutzer die Laufzeit ohne `sudo` bedienen dürfen, etwa als Mitglied der Gruppe `docker` (`docker version` zeigt dann Client und Server).

**Docker bleibt rot, obwohl der Benutzer in der Gruppe `docker` ist.** Eine neue Gruppe gilt erst für Programme, die nach der nächsten Anmeldung starten; das laufende InfVR hat sie noch nicht. Entweder den Rechner neu starten oder `infvr-server` beenden und im Terminal mit der Gruppe starten: `sg docker -c ~/Programme/infvr-server/infvr-server`. Für den Zugriff auf die GPU gilt dasselbe mit der Gruppe `render`.

**Die Engine im Container sieht die falsche GPU.** InfVR reicht das Render-Gerät der im Template gewählten GPU hinein: ohne Angabe das erste `renderD*` unter `/dev/dri`, mit `HIP_VISIBLE_DEVICES=<n>` das n-te ab 0. Welches Gerät zu welcher Karte gehört, zeigt `ls -l /dev/dri/by-path/` (PCI-Adresse) zusammen mit `lspci -nn | grep -i vga`. Im Container zählt die Variable wieder ab 0, weil dort nur diese GPU sichtbar ist (ENG-026/AK9); die Vorschau des Befehls zeigt beides.

**Ein eingegebenes Geheimnis ist nach dem Neustart weg.** Im Container gibt es keinen Schlüsselbund; eingegebene Werte gelten nur bis zum Neustart. Dauerhaft kommen sie als Umgebungsvariable oder als Datei unter `/run/secrets/<name>` in den Container, siehe [Installation im Container](../README.md#installation-im-container).

**Dateien im Ordner aus `INFVR_DATEN` gehören dem falschen Benutzer.** Der Dienst läuft als Eigentümer des eingehängten Ordners. Den Ordner vor dem ersten Start mit dem gewünschten Benutzer anlegen; legt Docker ihn selbst an, gehört er root und wird dem Benutzer des Image übergeben.

**Der Knopf „Installieren“ der Systemprüfung ist gesperrt.** Er braucht einen Bildschirm (`DISPLAY` oder `WAYLAND_DISPLAY`) und ein bekanntes Terminal; im Container gibt es ihn nicht. Läuft `infvr-server` als Benutzerdienst, fehlen diese Variablen manchmal; dann den Befehl aus der Zeile selbst in einem Terminal ausführen oder mit `INFVR_TERMINAL` ein Terminal nennen.

**Das Terminal öffnet sich nicht oder schließt sofort.** Die Aufrufe der Terminals in `terminals.toml` sind ungeprüft. `INFVR_TERMINAL=xterm` (oder ein anderes Terminal, das `-e` versteht) setzen und erneut versuchen; bitte melden, welches Terminal nicht ging.

## Engines und Modelle

**Die Installation einer Engine scheitert.** Ihre Ausgabe steht wie im Terminal in der Oberfläche; die Voraussetzungen (etwa `uv` oder Python) nennt die Ansicht „Engines“ vor dem Start samt Installationshinweis. Scheitert eine Aktualisierung, bleibt die bisherige Installation nutzbar.

**llama.cpp antwortet sehr langsam.** Findet `llama-server` keine GPU, startet es trotzdem und rechnet auf der CPU; die Terminalausgabe enthält dann `no usable GPU found`. Mit Vulkan braucht der Container das Render- und das Card-Gerät der GPU (`/dev/dri/renderD…`, `/dev/dri/card…`), mit ROCm `/dev/kfd` und das Render-Gerät; InfVR reicht sie nach dem Rezept durch, zu sehen in der Befehlsvorschau. Ist die GPU gefunden, aber das Modell größer als ihr Speicher, rechnet je nach Einstellung ein Teil auf der CPU: Der Hinweis vor dem Start nennt die Einstellung.

**Ein Modell fehlt im Katalog.** Der Katalog zeigt nur, was im Modellordner (**Einstellungen → Ordner**) und in den weiteren durchsuchten Ordnern liegt, höchstens vier Ebenen tief. Im Container müssen die Ordner eingehängt sein (`INFVR_MODELLE`, `INFVR_HF_CACHE`); unter „Modelle“ dann mit **Weiteren Ordner durchsuchen** `/modelle` angeben.

**Der Ordner der Templates ist nicht erreichbar.** Er liegt auf einem Datenträger, der nicht eingehängt ist, oder wurde verschoben. InfVR legt ihn nicht neu an, damit keine leere Liste entsteht. Den Datenträger einhängen oder unter **Einstellungen → Ordner** einen anderen Ordner wählen.

**Der Server startet nicht.** Die Terminalausgabe der Engine steht auf der Startseite unter „Terminal“; der Absturzbericht und die Sitzungsprotokolle liegen im Verzeichnis für den Zustand, siehe [Orte der Daten](installation.md#orte-der-daten).

## Angaben für eine Fehlermeldung

Hilfreich sind: der Text der Systemprüfung, die Version (`infvr --version`), der Installationsweg und die letzten Zeilen der Terminalausgabe. Geheimnisse enthält keine dieser Angaben; Pfade und Modellnamen vor dem Weitergeben bei Bedarf entfernen.
