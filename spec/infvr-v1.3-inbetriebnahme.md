# Spezifikation InfVR — v1.3: Inbetriebnahme (Entwurf)

- **Status:** Entwurf vom 09.12.2026, vom Auftraggeber noch nicht abgenommen
- **Bezug:** ergänzt v1.0 bis v1.2; gehört zusammen mit [v1.4 Installationswege](infvr-v1.4-installationswege.md) zu Phase 5
- **Anlass:** „Diese Erklärung, wie man die App in Betrieb nimmt, ist völlig overkill und viel zu kompliziert. Sorge dafür, dass die Inbetriebnahme einfacher wird und besser verständlich ist." (Auftraggeber, 09.12.2026)
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md), Abschnitt „Inbetriebnahme", START-001 bis START-006

## 1 — Befund

Die beanstandete Anleitung ist nicht deshalb lang, weil schlecht geschrieben wurde, sondern weil die Schritte selbst zu lang sind:

- **Es gibt nichts Fertiges zum Herunterladen.** Pakete entstehen nur lokal über den Paketbau. Wer die App nutzen will, muss sie erst bauen.
- **Der Betrieb im Container ist der Entwicklungsmodus.** Er verlangt PowerShell oder, ohne PowerShell, einen `docker run` mit sieben Einhängepunkten und neun Schaltern, dazu einen zweiten Prozess für die Oberfläche.
- **Anwender- und Entwicklerwissen sind vermischt.** Dieselbe Anleitung erklärt Benutzung, Paketbau, Toolchain und Interna des Hintergrunddienstes.
- **Nach dem Start hilft die App nicht weiter.** Wer sie zum ersten Mal öffnet, sieht leere Ansichten und muss wissen, dass erst eine Engine, dann ein Modell, dann ein Preset nötig ist.

Die Abhilfe für die ersten beiden Punkte steht in v1.4 (veröffentlichte Pakete, eigenes Container-Image mit einer Compose-Datei). Dieses Dokument regelt, wie die Inbetriebnahme erklärt wird und wie die App selbst durch die ersten Schritte führt.

## 2 — Grundsätze

1. **Drei Befehle.** Jeder der drei Wege (`.deb`, AppImage, Container) ist in höchstens drei kopierbaren Befehlen beschrieben. Was mehr braucht, wird in eine mitgelieferte Datei verlagert (Compose-Datei, Skript), nicht in die Anleitung.
2. **Anwender zuerst.** Die README beginnt mit dem Schnellstart für Anwender. Alles für Mitentwickler steht in einem eigenen Dokument.
3. **Die Anleitung ist geprüft.** Die Befehle des Schnellstarts werden bei jeder Gesamtprüfung wörtlich aus der README gelesen und in einer frischen Umgebung ausgeführt. Eine Anleitung, die nicht mehr stimmt, lässt die Prüfung fehlschlagen.
4. **Die App führt.** Nach dem ersten Start leitet eine Ersteinrichtung durch Engine, Modelle und erstes Preset. Jede leere Ansicht nennt den nächsten Schritt.
5. **Kein PowerShell-Zwang unter Linux.** Kein dokumentierter Schritt setzt unter Linux PowerShell voraus, auch nicht für Entwickler.
6. **Vorgaben statt Fragen.** Zum Starten ist keine Konfiguration nötig. Ports, Verzeichnisse und Namen haben feste Vorgaben, die an einer Stelle dokumentiert und über Umgebungsvariablen änderbar sind (v1.4 §6).

## 3 — Aufbau der Dokumentation

| Dokument | Für wen | Inhalt |
|---|---|---|
| `README.md` | Anwender | Was ist InfVR (drei Sätze) · Schnellstart mit den drei Wegen · Erste Schritte in der App · Verweise |
| `docs/installation.md` | Anwender | Alle Optionen je Weg: GPU-Zugriff im Container, Modellordner, Ports, Aktualisieren, Entfernen, Umzug zwischen den Wegen |
| `docs/fehlersuche.md` | Anwender | Häufige Hindernisse mit Abhilfe; verweist auf die Systemprüfung |
| `docs/entwicklung.md` | Mitentwickler | Bauen, Testen, Entwicklungsmodus, Paketbau, Vorgehen (Spec, TDD, AK-Kennungen) |

Form des Schnellstarts in der README, je Weg ein Block:

````markdown
### Container (Docker)

Voraussetzung: Docker mit Compose.

```sh
curl -LO https://github.com/31erGER/InfVR/releases/latest/download/compose.yaml
docker compose --profile amd up -d     # oder: nvidia, cpu
```

Dann http://127.0.0.1:8787 öffnen.
````

Regeln dafür: eine Zeile Voraussetzung, höchstens drei Befehle mit höchstens 100 Zeichen, ein Satz „Dann …". Keine Schalter erklären, keine Alternativen aufzählen; dafür ist `docs/installation.md` da. Die genauen Befehle legt v1.4 fest.

## 4 — Ersteinrichtung in der App

Beim ersten Öffnen ohne registrierte Engine erscheint statt des leeren Dashboards eine Ersteinrichtung mit drei Schritten. Sie ist kein eigener Modus, sondern führt in die vorhandenen Ansichten und hakt ab, was erledigt ist.

| Schritt | Erledigt, wenn | Führt nach |
|---|---|---|
| 1 · Engine | mindestens eine Engine registriert ist | „Engines": beziehen (mit Voraussetzungsprüfung) oder vorhandene registrieren |
| 2 · Modelle | der Katalog mindestens einen Eintrag hat | „Modelle": Ordner hinterlegen oder einzelnes Modell aufnehmen; ein vorhandener Hugging-Face-Cache zählt |
| 3 · Erstes Preset | ein Preset existiert | „Parameter": neues Preset mit dem gewählten Modell, dann „Starten" |

- Überspringen ist jederzeit möglich; die drei Schritte bleiben als kleine Liste auf dem Dashboard, bis alle erledigt sind oder der Benutzer sie ausblendet.
- Die Ersteinrichtung stellt die einmalige Frage zur Suche nach Engine-Updates (v1.5), sonst keine Fragen.
- Im Container zeigt Schritt 2 die eingehängten Ordner unter `/modelle` und sagt, wie weitere eingehängt werden.

**Leere Ansichten.** Jede Ansicht ohne Inhalt sagt in einem Satz, was fehlt, und bietet die Aktion an, die es behebt: „Noch keine Engine. → Engine beziehen · Vorhandene registrieren".

## 5 — Systemprüfung

Eine Seite in den Einstellungen und derselbe Inhalt als Befehl (`infvr-ctl check`) beantwortet die Frage „Warum geht es nicht?":

| Geprüft wird | Ergebnis |
|---|---|
| GPU | erkannte Karten, Hersteller, Speicher; im Container zusätzlich, ob die Geräte durchgereicht sind |
| Engines | registrierte Installationen, Version, Schema lesbar |
| Voraussetzungen | je Engine nach ENG-015 |
| Verzeichnisse | Konfiguration, Daten, Zwischenspeicher: vorhanden und beschreibbar |
| Ports | Vorgabe-Ports der Engine und des Modell-Endpunkts frei |
| Schlüsselbund | verfügbar oder nicht, mit Folge |
| Betriebsart | Desktop-Paket oder Container, Version von Oberfläche und Dienst |

Das Ergebnis ist als Text kopierbar, enthält keine Geheimnisse und eignet sich als Anhang eines Fehlerberichts. Bei jedem nicht erfüllten Punkt steht ein Satz zur Abhilfe.

## 6 — Start für Mitentwickler

Ein Befehl startet den Entwicklungsmodus vollständig: `tools/dev.sh` (unter Windows `tools/dev.ps1` mit gleichem Verhalten). Er baut bei Bedarf, startet Dienst und Oberfläche in Containern und nennt am Ende die Adresse. Auf dem Rechner ist nur Docker nötig, weder Rust noch Node noch PowerShell.

- Modellordner werden wie bisher nur lesend eingehängt (`tools/dev.sh --modelle <ordner>`).
- Die Gesamtprüfung bekommt denselben Zugang: `tools/test.sh`.
- Die Logik steht einmal, in den Shell-Skripten und einer Compose-Datei für die Entwicklung. Die PowerShell-Skripte bleiben als dünne Aufrufer für Windows bestehen.

## 7 — Nicht enthalten

- Kein Installationsskript der Form `curl … | sh`. Die drei Wege kommen ohne aus, und ein solches Skript verlangt blindes Vertrauen.
- Keine geführte Tour durch alle Funktionen; die Ersteinrichtung endet beim ersten laufenden Server.
- Keine Übersetzung der Dokumentation; sie bleibt deutsch.

## 8 — Tests

- **Schnellstart geprüft (START-002):** Ein Prüfskript liest die Codeblöcke des Schnellstarts aus der README und führt sie aus: `.deb` und AppImage in frischen Containern der unterstützten Distributionen (wie heute `tools/fresh-start.sh`), den Container-Weg gegen das gebaute Image. Vor einer Veröffentlichung zeigen die Adressen auf lokal bereitgestellte Dateien; das Skript ersetzt dafür nur den Host der Download-Adresse.
- **Form der README:** Das Skript prüft je Weg die Zahl und Länge der Befehle.
- **Ersteinrichtung und leere Ansichten:** Tests der Oberfläche gegen die simulierte Engine; die drei Schritte haken sich in der genannten Reihenfolge ab.
- **Systemprüfung:** gegen eine simulierte Umgebung (fehlende GPU, nicht beschreibbares Verzeichnis, belegter Port).
- **Entwicklerstart:** `tools/dev.sh` und `tools/test.sh` laufen in einer Umgebung ohne PowerShell.
