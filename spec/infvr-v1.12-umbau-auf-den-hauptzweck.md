# InfVR – Spec v1.12: Umbau auf den Hauptzweck

- **Datum:** 17.12.2026
- **Status:** Entwurf, Umbau am 17.12.2026 vom Auftraggeber beauftragt
- **Vorrang:** Ergänzt v1.6 (Modellwechsel), v1.3 (Inbetriebnahme), v1.10 §3 und §4 (Container) und v1.11 §3 (Ansichten) und geht ihnen bei Widerspruch vor; maßgeblich bleibt `req/18`.
- **Requirements:** GW-002, GW-003, GW-004, CMD-008, CMD-009, START-003, UI-006, UI-007, UI-009, UI-010, ENG-032
- **Entscheidungen:** E-034 (jedes Preset erreichbar), E-035 (Begriffe und Reiter), E-036 (Radiance im Container)

## 1 — Anlass

Der Auftraggeber am 17.12.2026: Das Frontend soll Engines und Templates verwalten; Anfragen laufen durch InfVR, und der Modellname der Anfrage bestimmt, welches Template mit welcher Engine läuft. So ist immer nur ein Modell geladen, während Paperclip verschiedene anfragt.

Die Durchsicht am selben Tag, mit frisch entpacktem Archiv und zwei simulierten Engines, ergab: Der Wechsel funktioniert, aber

1. zwei fertige Presets und ein eingeschalteter Endpunkt ergaben 404, bis jedes Preset als Standard markiert war; ohne Alias hieß das Modell wie sein Dateipfad;
2. je Modell war nur ein Preset erreichbar;
3. der Endpunkt stand unten im Dashboard und kam in der Ersteinrichtung nicht vor;
4. die Ersteinrichtung verwies nur in andere Ansichten; Rezepte zeigten seitenweise Shell-Text und Varianten für fremde Hardware.

## 2 — Namen am Modell-Endpunkt

Jedes Preset ist erreichbar. Ein Name wird in dieser Reihenfolge aufgelöst, immer genau:

| Rang | Name | Führt zu |
|---|---|---|
| 1 | fester Name (`local-default`), Name des laufenden Servers (`active`) | wie bisher (v1.9 §2) |
| 2 | am Preset eingetragener Name (`aliases`; der erste ist der Modellname) | diesem Preset |
| 3 | Name, den die Engine vorgibt, am Standard-Preset | dem Standard-Preset, wenn genau eines ihn trägt |
| 4 | Name, den die Engine vorgibt, an genau einem Preset | diesem Preset |
| – | sonst | 404; bei mehreren möglichen Presets nennt die Meldung deren Modellnamen |

**Vergabe (GW-003/AK6).** Beim Speichern ohne Namen: zuerst der Name, den die Engine dem Modell gibt (von einem Pfad oder einer Kennung mit `/` der letzte Teil, ohne `.rad`; nicht bei mehreren Modellen in einem Preset), dann der Name des Presets; klein geschrieben, Umlaute umschrieben, alles außer Buchstaben, Ziffern und Punkt zu `-`. Ist auch dieser vergeben, mit `-2`, `-3` … . Der Name steht danach in der Preset-Datei. Dateien ohne Namen bekommen beim Lesen denselben, ohne dass die Datei geändert wird; `presets.list` liefert ihn mit. Weil die Engine ihn nicht kennt, ersetzt der Endpunkt das Feld `model`.

**Liste (`/v1/models`).** Alle Namen der Ränge 1 bis 4 ohne Dateipfade und ohne mehrdeutige Namen.

## 3 — Startseite (UI-009)

Von oben nach unten:

1. **Endpunkt:** Adresse mit „Kopieren", Schalter, Zustand; aus: Hinweis und „Einschalten".
2. **Templates:** je Preset eine Zeile: Modellname mit „Kopieren", Template, Engine, Zustand, „Starten"/„Stopp", „Bearbeiten". Darunter „Weiteres Modell einrichten" und „Client verbinden".
3. **Laufender Server:** Zustand, GPU, Terminal, Testanfrage, aktive Parameter.
4. **Wechsel und Wächter:** letzte Wechsel, Ereignisse der Leitplanken; fester Name mit Ziel.

„Client verbinden" erzeugt die Angaben aus Adresse und Modellnamen: allgemein, Pi (`models.json`; Form an Pi 1.10.0 geprüft, `tools/pi-lauf.sh`) und Paperclip (`PAPERCLIP_PI_PROVIDERS`, `PAPERCLIP_ADAPTER_MODELS`; Form aus der Anleitung des Auftraggebers vom 16.12.2026, ungeprüft).

## 4 — Einrichtungsassistent (START-003)

Vier Schritte auf einer Seite; der aktuelle ist offen, erledigte sind eine Zeile mit Ergebnis und „Ändern". Auswahl und Eingaben bleiben dabei erhalten (START-003/AK10, E-039).

| Schritt | Inhalt | Erledigt, wenn |
|---|---|---|
| Engine | vorhandene Installation wählen, passende Variante beziehen (empfohlene zuerst) oder Programm angeben | eine Installation gewählt ist |
| Modell | aus dem Katalog, Ordner hinzufügen oder aus der Empfehlungsliste laden; nur, was die Engine lesen kann | ein Modell gewählt ist |
| Template | mitgeliefertes Template oder Standardwerte der Engine; Name und Modellname | das Preset gespeichert ist |
| Verbinden | Endpunkt einschalten, Testanfrage unter dem Modellnamen, Angaben für Clients | eine Antwort über den Endpunkt ankam |

**Passend zur Hardware (AK6).** Jede Variante eines Rezepts nennt den Hersteller der GPU, für die sie gebaut ist (`gpu`), und ihren Rang (`rank`). Die Systemprüfung liefert die Hersteller der erkannten GPUs. Empfohlen ist die passende Variante mit dem kleinsten Rang, deren Voraussetzungen nicht rot sind; sind alle rot, die mit dem kleinsten Rang.

**Bezug.** Der Auftrag läuft im Schritt mit Fortschritt; die Ausgabe ist eingeklappt. Container-Varianten laden das Image über dieselben Aufträge.

## 5 — Begriffe und Reiter (UI-010)

| Bisher | Jetzt |
|---|---|
| Dashboard | Start |
| Parameter, Preset | Templates, Template |
| Vorlage | mitgeliefertes Template |
| Modelle und Empfehlungen | Modelle (Empfehlungen als Abschnitt „Modelle laden") |
| Beziehen, Bezug | Installieren, Installation |
| Alias | weiterer Modellname |

Der Rahmen trägt nur noch Reiter und den laufenden Server. Die Liste der Presets steht in der Ansicht „Templates".

## 6 — Radiance im Container (ENG-032)

Abschnitt `container` des Rezepts nach `docs/DOCKER.md` und `deploy/compose/tp1.yaml` (gelesen 17.12.2026, Stand 2.10.1):

| Anleitung | InfVR | Grund der Abweichung |
|---|---|---|
| `--network host` | `-p <adresse>:<port>:<port>` | ENG-025/AK5: nur der Port des Presets ist offen |
| `--device /dev/kfd --device /dev/dri`, `ROCR_VISIBLE_DEVICES` | `/dev/kfd` und das Render-Gerät der gewählten GPU | ENG-026/AK9; ungeprüft mit echter GPU |
| `--group-add` render und video | Gruppen der beiden Gerätedateien | dieselben Nummern, ohne Namen zu raten |
| `--init --ulimit memlock=-1 --security-opt seccomp=unconfined` | gleich | |
| `-v …/radiance.yaml:/etc/radiance/radiance.yaml:ro` | Konfigurationsdatei unter ihrem Pfad | ENG-026/AK2 |

Das Image kommt aus dem Rezept, nicht aus der Empfehlungsliste; die Liste nennt nur Modelle und die Images, die Gewichte mitbringen. Ein über die Liste geladenes Image trägt InfVR als Installation ein.

`seccomp=unconfined` lockert den Container nur für Systemaufrufe, nicht für Geräte oder Dateien; die Prüfung des Rezepts nennt es als Hinweis nicht eigens, der Assistent schon in den Einzelheiten.

## 7 — Abnahme

- Dienst und Kern: Tests zu GW-002 bis GW-004 gegen die simulierte Engine, auch mit zwei Presets eines Modells.
- `tools/erster-start.sh`: frisches Archiv, leerer Rechner im Container, Bedienung nur über die Oberfläche in einem Browser, zwei Modelle auf zwei Engines, Wechsel per Anfrage (START-003/AK4).
- Auf dem Zielrechner (Auftraggeber): Radiance im Container mit einem Modell, Paperclip gegen den Endpunkt.
