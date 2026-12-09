# Spezifikation InfVR — v1.6: Modellwechsel auf Anfrage (Entwurf)

- **Status:** Entwurf vom 09.12.2026, vom Auftraggeber noch nicht abgenommen
- **Bezug:** ergänzt v1.0 bis v1.2; Phase 7
- **Anlass:** „Ich möchte an unsere App einen Call mit einem anderen Modell im JSON machen können; die App soll das Modell entladen und das gefragte laden. Es soll immer nur ein Modell für den größtmöglichen Kontext geladen sein, damit meine GPU nicht OOM geht, wenn ich in Paperclip oder in meinem Harness Modelle wechsle." (Auftraggeber, 09.12.2026, sinngemäß gekürzt). Auf Rückfrage: Der Client läuft auf demselben Rechner; zunächst wird vollständig entladen, das Parken im Arbeitsspeicher kommt später.
- **Verhalten im Einzelnen:** [`req/18`](../req/18-zielprodukt-engine-launcher.md), Abschnitt „Modell-Endpunkt", GW-001 bis GW-014, dazu CMD-008

## 1 — Ergebnis der Prüfung

| Frage | Befund | Beleg |
|---|---|---|
| Kann vLLM das selbst? | **Nein.** Ein vLLM-Server bedient ein Modell. Mehrere Modelle an einem Port sind „derzeit nicht unterstützt"; empfohlen werden mehrere Server mit einer vorgeschalteten Schicht, die Anfragen verteilt. Einen Parameter „immer nur ein Modell, bei Bedarf wechseln" gibt es nicht. | vLLM-FAQ (`docs/usage/faq.md`), gelesen 09.12.2026 |
| Gibt es in vLLM etwas Verwandtes? | Einen Schlafmodus: Ein laufender Server gibt den GPU-Speicher frei und hält die Gewichte im Arbeitsspeicher; das Aufwecken ist schneller als ein Neustart. Er braucht je Modell einen eigenen lebenden Prozess und Endpunkte, die vLLM als nur für Entwicklung kennzeichnet. | vLLM „Sleep Mode" (`docs/features/sleep_mode.md`) |
| Kann Radiance das selbst? | **Ja.** Radiance bedient mehrere Modelle aus einem Prozess an einem Port, lädt sie bei Bedarf, parkt oder entlädt andere, wenn deren Speicher gebraucht wird, und kennt Gruppen, deren Modelle nie gleichzeitig geladen sind. | Radiance „Multi-Model Serving" (`docs/MULTIMODEL.md`) |
| Wie macht es LM Studio? | Genau dieses Verhalten heißt dort „Laden bei Bedarf" mit „nur das zuletzt so geladene Modell behalten". | Referenz SRV-021, SRV-022 in `req/09` |

**Folge:** Für vLLM muss die App den Wechsel selbst übernehmen. Für Radiance genügt es, die Engine passend zu konfigurieren. Damit der Client davon nichts merken muss, bekommt die App **einen festen Modell-Endpunkt**, der für jede Engine gleich aussieht.

Das fügt sich in die bestehende Struktur: Es gibt schon höchstens einen Server gleichzeitig (PROC-003 AK5), der Hintergrunddienst besitzt den Engine-Prozess, und Presets hängen am Modell. Neu ist nur, dass eine Anfrage den Wechsel auslösen kann statt ein Klick.

## 2 — Lösung im Überblick

```text
Client (Paperclip, Harness)
      │  POST /v1/chat/completions  {"model": "qwen-coder", …}
      ▼
Modell-Endpunkt der App   127.0.0.1:8788        liest nur das Feld "model"
      │  läuft "qwen-coder" schon?
      ├─ ja  → Anfrage unverändert an die Engine durchleiten
      └─ nein → laufenden Server beenden → Standard-Preset von "qwen-coder" starten
                → warten, bis die Engine bereit ist → Anfrage durchleiten
      ▼
Engine (vLLM oder Radiance) auf ihrem eigenen Port
```

- Der Client trägt einmal die Adresse `http://127.0.0.1:8788/v1` ein und nennt danach nur noch Modellnamen.
- Zu keinem Zeitpunkt laufen zwei Engine-Prozesse. Der neue startet erst, wenn der alte vollständig beendet und sein GPU-Speicher frei ist.
- Der Modell-Endpunkt ist abgeschaltet, bis der Benutzer ihn einschaltet. Der eigene Port der Engine bleibt wie bisher direkt erreichbar.

## 3 — Begriffe

| Begriff | Bedeutung |
|---|---|
| **Modell-Endpunkt** | Die feste, OpenAI-kompatible Adresse der App. In der Oberfläche heißt er so; der Baustein im Dienst heißt Vermittler. |
| **Modellname** | Der Name, den der Client im Feld `model` sendet. Jeder Name gehört zu genau einem Preset. |
| **Standard-Preset** | Das Preset, mit dem ein Modell gestartet wird, wenn eine Anfrage es verlangt. Je Katalogeintrag höchstens eines (CMD-008). |
| **Wechsel** | Laufenden Server beenden, anderes Preset starten, auf Bereitschaft warten. |

## 4 — Modellnamen und Presets

- Ein Preset ist über den Modell-Endpunkt erreichbar, wenn es **Standard-Preset** seines Modells ist. Damit ist die Idee des Auftraggebers umgesetzt: Die als Standard markierte Konfiguration wird geladen, wenn ein Modell angefragt wird, das gerade nicht auf der GPU liegt.
- Sein **Modellname** ist der Name, unter dem die Engine das Modell anbietet: bei vLLM der Wert von `--served-model-name`, ohne diesen die Modellangabe. Zusätzliche Namen (Aliase) kann der Benutzer am Preset eintragen.
- Namen sind eindeutig. Die Oberfläche verhindert, dass zwei erreichbare Presets denselben Namen tragen.
- **Die Engine muss den Namen kennen.** vLLM weist Anfragen mit unbekanntem Modellnamen ab. Beim Start über den Vermittler übergibt die App deshalb alle Namen des Presets an die Engine, wo deren Adapter das unterstützt. Wo nicht, ersetzt der Vermittler in der Anfrage ausschließlich das Feld `model` durch den Namen, den die Engine kennt.
- `GET /v1/models` am Modell-Endpunkt nennt alle erreichbaren Namen, gleich ob gerade geladen. So finden Clients die Auswahl von selbst.

## 5 — Regeln des Wechsels

**Reihenfolge.** Anfragen werden in der Reihenfolge ihres Eintreffens bedient. Aufeinanderfolgende Anfragen für dasselbe Modell laufen gemeinsam; die Engine verarbeitet sie parallel. Wartet bereits eine Anfrage für ein anderes Modell, stellen sich spätere Anfragen für das laufende Modell dahinter an. So kann kein Client einen anderen dauerhaft verdrängen.

**Laufende Anfragen.** Vor einem Wechsel dürfen laufende Anfragen zu Ende antworten, höchstens die **Abarbeitungsfrist** lang (Vorgabe 60 s). Danach wird gewechselt; noch laufende Anfragen enden mit einem Fehler, der den Wechsel als Grund nennt.

**Wartende Anfragen.** Sie bleiben offen, bis ihr Modell bereit ist, höchstens die **Ladefrist** lang (Vorgabe 600 s). Danach erhalten sie den Fehler 503. Wahlweise antwortet der Endpunkt während eines Wechsels sofort mit 503 und `Retry-After`, für Clients, die lieber selbst wiederholen.

**Mindesthaltezeit.** Ein frisch geladenes Modell bleibt mindestens diese Zeit geladen, bevor es einem anderen weicht (Vorgabe 0 s). Sie dämpft ständiges Hin und Her, wenn zwei Clients abwechselnd verschiedene Modelle anfragen.

**Fehlschlag.** Startet das angefragte Modell nicht, erhalten alle darauf wartenden Anfragen 503 mit der letzten Fehlermeldung der Engine. Das vorherige Modell wird nicht von selbst wieder geladen; die nächste Anfrage dafür startet es.

**Unbekannter Name.** Fehler 404 im Format der OpenAI-Schnittstelle mit den verfügbaren Namen. Es wird nichts gestartet und nichts beendet.

**Leerlauf.** Wahlweise beendet die App den Server nach einer einstellbaren Zeit ohne Anfragen und gibt die GPU frei (Vorgabe: aus). Die nächste Anfrage startet ihn wieder.

**Sperre.** Der Benutzer kann den Wechsel vorübergehend sperren („Modell halten"). Anfragen für andere Modelle erhalten dann sofort 503 mit diesem Grund.

**Von Hand.** Starten und Stoppen in der Oberfläche bleiben möglich und wirken wie bisher. Der Vermittler richtet sich nach dem tatsächlichen Zustand des Servers.

Alle Fehler des Modell-Endpunkts haben die Form der OpenAI-Schnittstelle, damit Clients sie wie Fehler der Engine behandeln.

## 6 — Durchleitung

- Der Vermittler liest aus einer Anfrage nur das Feld `model` auf oberster Ebene des JSON-Körpers. Das gilt gleich für Chat, Vervollständigung, Embeddings, die Responses-Schnittstelle und die Anthropic-kompatible Schnittstelle; alle tragen das Modell dort.
- Alles andere geht unverändert an die Engine: Pfad, Kopfzeilen, Körper, Antwort. Gestreamte Antworten werden ohne Zwischenspeichern weitergereicht.
- Anfragen ohne Modell (etwa Zustandsabfragen) gehen an den laufenden Server; läuft keiner, antwortet der Endpunkt mit 503.
- Der Körper einer Anfrage wird bis zu einer einstellbaren Größe angenommen (Vorgabe 256 MiB), darüber mit 413 abgelehnt.
- Der Vermittler speichert und protokolliert keine Inhalte von Anfragen oder Antworten. Protokolliert werden Zeitpunkt, Modellname, Dauer und Ergebnis.
- Der zusätzliche Zeitbedarf je Anfrage liegt unter einem festzulegenden Wert (Vorschlag: 5 ms bis zum ersten weitergereichten Byte), gemessen gegen die simulierte Engine.

## 7 — Der Dienst bleibt bereit

Bisher beendet sich der Hintergrunddienst, wenn kein Server läuft und keine Oberfläche verbunden ist. Mit eingeschaltetem Modell-Endpunkt bleibt er bestehen, denn er muss die erste Anfrage annehmen können.

- **Desktop-Pakete:** Beim Einschalten bietet die App an, den Dienst mit der Anmeldung zu starten (Benutzerdienst von systemd). Ohne das ist der Endpunkt erreichbar, sobald die App einmal geöffnet wurde.
- **Container:** Der Dienst läuft ohnehin durchgehend; die Compose-Datei veröffentlicht den Port des Modell-Endpunkts an `127.0.0.1`.
- Im Leerlauf ohne Server und ohne Oberfläche bleibt der Speicherbedarf des Dienstes in den Grenzen von RES-001.

## 8 — Schutz

- Der Modell-Endpunkt lauscht nur an `127.0.0.1`. Das entspricht dem Einsatz des Auftraggebers und der bisherigen Erreichbarkeit der Engine selbst.
- Eine Freigabe im Netz mit eigenem Schlüssel ist nicht Teil dieser Spec (§11).
- Kopfzeilen zur Anmeldung reicht der Vermittler unverändert durch; verlangt das Preset der Engine einen Schlüssel, sendet der Client ihn wie bisher.

## 9 — Radiance

Radiance wechselt Modelle selbst. Die App nutzt das, statt es nachzubauen:

- Ein Radiance-Preset kann mehrere Modelle enthalten (wiederholbarer Abschnitt, ENG-013). Alle ihre Namen und Aliase führen am Modell-Endpunkt zu diesem einen Server. Ein Wechsel zwischen ihnen ist Sache der Engine; die App startet nichts neu.
- Ein Schalter „Nur ein Modell gleichzeitig" im Preset setzt die Einstellungen der Engine dafür. Welche das sind, liefert der Adapter; laut Anleitung sind es eine Gruppe, deren Mitglieder nie gleichzeitig geladen sind, und die Vorgabe, verdrängte Modelle zu entladen statt zu parken.
- Liegen die gewünschten Modelle in verschiedenen Radiance-Presets oder bei verschiedenen Engines, wechselt die App wie bei vLLM den ganzen Server.

Voraussetzung ist der Radiance-Adapter aus Phase 6. Ohne ihn gilt diese Spec für vLLM und die simulierte Engine vollständig.

## 10 — Oberfläche

- **Dashboard, Abschnitt „Modell-Endpunkt":** Schalter, Adresse zum Kopieren, Zustand (aus · bereit mit Modell · wechselt mit Stufe · gesperrt), Zahl wartender und laufender Anfragen, die letzten Wechsel mit Auslöser und Dauer.
- **Modelle und Presets:** Kennzeichnung des Standard-Presets, Modellname und Aliase, Hinweis bei doppelten Namen.
- **Einstellungen:** Port, Abarbeitungsfrist, Ladefrist, Mindesthaltezeit, Leerlauf, Verhalten während des Wechsels, Start mit der Anmeldung.
- **Terminal:** Ein Wechsel erscheint als abgesetzte Zeile zwischen den Ausgaben der beiden Server.
- **Smoke-Test:** kann wahlweise über den Modell-Endpunkt laufen und zeigt dann auch die Dauer eines Wechsels.

## 11 — Was sich an bestehenden Regeln ändert, und was nicht enthalten ist

| Regel | Bisher | Neu |
|---|---|---|
| PROC-009 AK2 | Das Produkt stellt keine Inferenz-API bereit | Ausnahme: der Modell-Endpunkt, der unverändert durchleitet |
| ENG-016 AK3 | Das Produkt liegt nicht im Anfragepfad | gilt für den Port der Engine; am Modell-Endpunkt liegt es bewusst dazwischen |
| DIST-005 AK3 | kein Netzwerkport in der ausgelieferten App | Ausnahme: der eingeschaltete Modell-Endpunkt an `127.0.0.1` (und der Server-Modus aus v1.4) |
| PROC-012 AK3 | Dienst beendet sich ohne Server und Oberfläche | nicht, solange der Modell-Endpunkt eingeschaltet ist |
| PROC-003 AK5 | höchstens ein Server | **unverändert**, und Grundlage dieser Spec |

Nicht enthalten:

- **Parken im Arbeitsspeicher** (vLLM-Schlafmodus, mehrere lebende Prozesse). Auf Rückfrage zurückgestellt; als spätere Option vorgesehen, deshalb sind Fristen und Zustände so gewählt, dass „aufwecken" später an die Stelle von „starten" treten kann.
- **Freigabe im Netz** mit eigenem Schlüssel.
- **Mehrere Modelle gleichzeitig auf der GPU**, außer wo Radiance das innerhalb eines Presets selbst regelt.
- **Verändern von Anfragen** über das Feld `model` hinaus; keine eigene Warteschlange je Client, keine Kontingente.
- **WebSocket-Verbindungen** am Modell-Endpunkt.

## 12 — Tests

Alles läuft gegen die simulierte Engine, die dafür zwei Dinge lernt: einen Modellnamen bedienen und eine einstellbare Antwortdauer.

- **Nie zwei Prozesse:** Über viele Wechsel hinweg wird fortlaufend geprüft, dass höchstens ein Engine-Prozess lebt und der neue erst nach dem Ende des alten startet.
- **Reihenfolge und Fairness:** gemischte Anfragen für zwei und drei Modelle; kein Verhungern; aufeinanderfolgende Anfragen für dasselbe Modell laufen parallel.
- **Fristen:** Abarbeitungsfrist, Ladefrist, Mindesthaltezeit, Leerlauf, jeweils mit verkürzten Werten.
- **Fehler:** unbekannter Name, fehlgeschlagener Start, Absturz während einer Anfrage, Sperre; jeweils Form und Statuscode.
- **Durchleitung:** Körper und gestreamte Antwort kommen Byte für Byte gleich an; zusätzlicher Zeitbedarf gemessen.
- **Dienst:** bleibt mit eingeschaltetem Endpunkt ohne Oberfläche bestehen; beendet sich ohne ihn wie bisher.
- **Namen:** Übergabe an die Engine beim Start; Ersetzen des Feldes `model`, wo die Engine keine Namen annimmt.
- **Echtes vLLM (Container-Stufe ohne GPU):** nur, was ohne Modell prüfbar ist, etwa ob das Schema den Parameter für Modellnamen enthält und mehrere Werte annimmt. Echte Wechsel mit Modellen auf der Zielhardware (DEV-004).

## 13 — Bei der Umsetzung zu belegen

1. Ob `--served-model-name` von vLLM mehrere Namen annimmt (aus dem ermittelten Schema ablesbar).
2. Wie lange vLLM nach dem Ende des Prozesses braucht, bis der GPU-Speicher frei ist, und ob die vorhandene Prüfung (PROC-002 AK3) dafür genügt; auf der Zielhardware.
3. Die Schlüssel von Radiance für „nie gleichzeitig" und „entladen statt parken" am Schema der eingesetzten Version; die Anleitung nennt `groups.<name>.exclusive` und `park: unload`.
