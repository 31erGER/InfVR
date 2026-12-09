# Spezifikation InfVR — v1.5: Engines in der App verwalten (Entwurf)

- **Status:** Entwurf vom 09.12.2026, vom Auftraggeber noch nicht abgenommen
- **Bezug:** ergänzt v1.0 bis v1.2; Phase 6
- **Anlass:** „Prüfe, ob wir mit Hilfe der App auch Updates für die Engines suchen und installieren können, so wie in LM Studio. Ich möchte möglichst viel des Managements in der App erledigen können." (Auftraggeber, 09.12.2026). Auf Rückfrage: vLLM und Radiance sollen aus der App heraus installierbar sein; die App darf nach einmaliger Zustimmung selbsttätig nach Updates suchen.
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md), ENG-018 bis ENG-024, dazu die geänderten ENG-008 und DIST-005

## 1 — Ergebnis der Prüfung

**Ja, das geht, und der größere Teil ist schon da.**

| Baustein | Stand |
|---|---|
| Engine beziehen (ENG-014) | umgesetzt für vLLM in drei Varianten (CUDA, ROCm, CPU) |
| Aktualisieren auf Klick (ENG-008) | umgesetzt: Die neue Version wird in ein eigenes Verzeichnis bezogen, erst nach Erfolg wird umgestellt |
| Schema nach dem Update abgleichen (ENG-007) | umgesetzt |
| Rezepte in der Oberfläche (ENG-017) | umgesetzt |
| **Wissen, dass es ein Update gibt** | **fehlt** |
| **Installierte und verfügbare Version nebeneinander** | **fehlt** |
| **Zurück zur vorherigen Version** | **fehlt**; das alte Verzeichnis wird nach dem Umstellen gelöscht |
| **Bestimmte Version wählen** | **fehlt** |
| **Radiance beziehen** | **fehlt**; es gibt weder Adapter noch Rezept |

Die Suche nach Updates ist machbar, ohne Engine-Wissen ins Programm zu schreiben. Belegt am 09.12.2026: Der Paketindex PyPI nennt unter `https://pypi.org/pypi/vllm/json` die neueste Version (derzeit 0.35.0), und der ROCm-Index von vLLM (`https://wheels.vllm.ai/rocm/`) ist erreichbar.

## 2 — Suche nach Updates

### 2.1 Wie die App die verfügbare Version erfährt

Das Rezept einer Engine bekommt je Variante einen Abschnitt, der beschreibt, wie die neueste Version zu ermitteln ist. Das Programm führt ihn aus und vergleicht mit der installierten Version; es kennt selbst weder Adressen noch Paketnamen.

```toml
[variants.latest]
run     = ["curl", "-fsSL", "https://pypi.org/pypi/vllm/json"]
extract = { json = "info.version" }          # oder: { regex = "…" }
source  = "PyPI (pypi.org)"
changes = "https://github.com/vllm-project/vllm/releases"
```

- `run` ist ein Befehl wie ein Schritt des Rezepts; `extract` holt die Version aus seiner Ausgabe (ein JSON-Pfad oder ein Muster). Verglichen wird mit dem vorhandenen Versionsvergleich.
- `source` nennt, wohin die Anfrage geht; `changes` ist der Verweis auf die Änderungen.
- Fehlt der Abschnitt, gibt es für diese Variante keine Suche; alles andere funktioniert weiter.
- Der Abschnitt ist wie das übrige Rezept in der Oberfläche sichtbar und änderbar (ENG-017).

Der Befehl für die ROCm-Variante und für Radiance ist bei der Umsetzung zu belegen (§6).

### 2.2 Wann gesucht wird

| Auslöser | Bedingung |
|---|---|
| „Nach Updates suchen" im Reiter „Engines" | immer möglich |
| Selbsttätig beim Öffnen der Oberfläche | nur nach Zustimmung, höchstens einmal in 24 Stunden |

- **Einmalige Frage.** In der Ersteinrichtung (v1.3 §4), spätestens beim ersten Öffnen von „Engines": „Darf InfVR beim Öffnen nach neuen Engine-Versionen suchen?" Die Frage nennt die Stellen, die abgefragt würden (aus `source`). Ohne Antwort gilt Nein.
- Die Entscheidung steht in den Einstellungen und ist jederzeit umstellbar.
- Gesucht wird nur, solange eine Oberfläche verbunden ist, nie vom Hintergrunddienst allein.
- Ohne Netz bleibt die Suche still; die Oberfläche zeigt, wann zuletzt erfolgreich gesucht wurde.
- Übertragen wird nur die Anfrage selbst. Es gibt keine Kennung des Geräts oder des Benutzers.

**Installiert wird nie selbsttätig**, mit oder ohne Zustimmung.

### 2.3 Anzeige

- Reiter „Engines": je Installation installierte Version, verfügbare Version, Zeitpunkt der letzten Suche, Verweis auf die Änderungen und „Aktualisieren".
- Ein Zähler am Reiter, wenn Updates vorliegen. Auf dem Dashboard ein Hinweis nur, wenn die laufende Engine betroffen ist. Kein Dialog, der die Arbeit unterbricht.
- Für außerhalb der App installierte Engines zeigt die App dieselben Angaben, aber statt „Aktualisieren" den Hinweis, dass der Benutzer sie selbst aktualisiert; nach dessen Update greift der Schema-Abgleich wie bisher.

## 3 — Aktualisieren, zurückgehen, Version wählen

**Aktualisieren** bleibt, wie umgesetzt: neu beziehen in ein eigenes Verzeichnis, prüfen, umstellen. Neu ist, was danach geschieht:

- **Die vorherige Version bleibt erhalten**, bis der Benutzer sie entfernt oder die nächste Aktualisierung sie ablöst. Es wird also höchstens eine Vorversion je Installation vorgehalten. Die Oberfläche nennt ihren Platzbedarf.
- **„Zurück zu Version X"** stellt mit einem Klick auf die Vorversion um. Presets, Kennung und Name der Installation bleiben; der Schema-Abgleich läuft wie nach einem Update.
- **Läuft ein Server dieser Installation**, bietet die Oberfläche an, ihn zu beenden und danach zu aktualisieren, statt nur abzulehnen.
- **Nach dem Umstellen** zeigt die App die Änderungen am Schema, prüft die Presets dieser Engine (FLAG-009) und bietet den Smoke-Test an.

**Version wählen.** Beim Bezug und beim Aktualisieren kann eine bestimmte Version angegeben werden; Vorgabe ist die neueste. Das Rezept verwendet dafür einen Platzhalter für die Version in seinen Schritten. Rezepte ohne diesen Platzhalter beziehen wie bisher die neueste.

## 4 — Radiance aus der App beziehen

Voraussetzung ist der Radiance-Adapter, der in v1.1 beschrieben, aber noch nicht umgesetzt ist (ENG-012, ENG-013, ENG-016 stehen als begründete Lücken in `tools/ak-luecken.txt`). Er gehört in diese Phase.

Radiance wird laut seiner Anleitung auf zwei Wegen verteilt: als Container-Image (`stilldeadcode/radiance`) und als Quellcode. Daraus ergeben sich zwei Varianten des Rezepts:

| Variante | Vorgehen | Einschätzung |
|---|---|---|
| **Vorgebaut** | Den Inhalt des veröffentlichten Images in das Verzeichnis der Installation entnehmen und von dort als gewöhnliches Programm starten | Schnell und ohne Werkzeuge zum Übersetzen. Laut Anleitung enthält das Image keine Distribution, sondern nur das Programm mit allen benötigten Bibliotheken, was dafür spricht. **Nicht belegt**, ob es außerhalb eines Containers unverändert läuft. |
| **Aus dem Quellcode** | Quellcode holen und für die GPU-Familie des Rechners bauen (ENG-016) | Der verlässliche Weg für „nativ kompiliert". Braucht git, einen C++20-Compiler, CMake ab 3.21, Ninja und die ROCm-Werkzeuge; der Build im Projekt von Radiance ist aufwendig. Im schlanken Container-Image von InfVR sind diese Werkzeuge nicht enthalten. |

Beide erfüllen „Radiance soll kompiliert und performant laufen": Auch das vorgebaute Programm ist für bestimmte GPU-Familien übersetzt (laut Anleitung unter anderem `gfx1201`, `gfx12-generic`, `gfx1151`).

Die Suche nach Updates folgt §2.1; als Quelle kommen die Versionsmarken des Quellcode-Repositorys oder die Marken des Images in Frage. Welche es zuverlässig gibt, ist zu belegen.

## 5 — Was sich an bestehenden Regeln ändert

| Regel | Bisher | Neu |
|---|---|---|
| ENG-008 AK5 | keine selbsttätige Prüfung auf neue Versionen | selbsttätige Prüfung nur nach Zustimmung (ENG-019); weiterhin keine selbsttätige Aktualisierung |
| DIST-005 AK2 | keine selbsttätige Prüfung auf Aktualisierungen | wie oben; für InfVR selbst weiterhin keine |
| DIST-005 AK1 | ohne Engine-Bezug keine Verbindung nach außen | gilt unverändert in der Vorgabe (Zustimmung nicht erteilt) |
| ENG-008 Umsetzung | altes Verzeichnis wird nach dem Umstellen entfernt | bleibt als Vorversion erhalten |
| CLAUDE.md „Lokal und privat" | keine selbsttätigen Netzwerkzugriffe | Ausnahme: Suche nach Engine-Updates nach Zustimmung |

## 6 — Bei der Umsetzung zu belegen

Diese Punkte sind aus Dokumentation abgeleitet oder offen und müssen an Dokumentation oder Installation geprüft werden, bevor sie in ein Rezept kommen:

1. Der Befehl zur Versionsabfrage für die ROCm-Variante von vLLM (eigener Paketindex).
2. Wie eine bestimmte Version in den Bezugsbefehlen von vLLM angegeben wird, auch zusammen mit dem ROCm-Index.
3. Ob das vorgebaute Radiance außerhalb eines Containers läuft und wie sein Inhalt ohne Docker-Dienst zu entnehmen ist.
4. Welche Versionsmarken Radiance veröffentlicht.
5. Ob `radiance --help` und `radiance --config … --check` ohne GPU laufen; davon hängt ab, ob der Radiance-Adapter wie vLLM in einer Container-Stufe ohne GPU prüfbar ist.

Quellen: `https://docs.vllm.ai/en/latest/getting_started/installation/gpu.html`, `https://codeberg.org/StillDeadcode/radiance` (README, `docs/GUIDE.md`, `docs/DOCKER.md`; die Rohfassungen unter `…/raw/branch/main/…` sind ohne Browser abrufbar).

## 7 — Nicht enthalten

- Keine selbsttätige Installation von Updates.
- Keine Updates für InfVR selbst aus der App (siehe v1.4 §7).
- Kein Vorhalten beliebig vieler Versionen; eine Vorversion je Installation.
- Kein Bezug von Systemvoraussetzungen (Treiber, ROCm, CUDA); dafür bleiben die Hinweise aus ENG-015.

## 8 — Tests

- **Versionsabfrage:** gegen die simulierte Engine, deren Rezept einen lokalen Befehl als Abfrage nennt; Fälle: neuere Version, gleiche, ältere, unlesbare Ausgabe, Befehl schlägt fehl, kein Netz.
- **Zustimmung:** ohne Zustimmung findet in einer mitgeschnittenen Sitzung keine Abfrage statt (wie der bestehende Nachweis zu DIST-005); mit Zustimmung genau eine je 24 Stunden; ohne verbundene Oberfläche keine.
- **Vorversion:** Aktualisieren, Zurückgehen und erneutes Aktualisieren erhalten Presets und Kennung; es bleibt nie mehr als eine Vorversion.
- **Version wählen:** Bezug einer älteren Version nach Vorlage (mit Netz, in der Container-Stufe mit echtem vLLM).
- **Radiance:** Adapter und Rezept gegen die simulierte Engine im Konfigurationsdatei-Modus; gegen echtes Radiance nur, soweit §6 Nr. 5 es erlaubt; alles Weitere mit der Abnahme auf Zielhardware (DEV-004).
