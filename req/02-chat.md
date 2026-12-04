# 02 — Chat

Präfix `CHAT`. Unterhaltungen mit lokalen Modellen in der GUI.

Quellenbasis: <https://lmstudio.ai/docs/app/basics/chat>, Release Notes 0.3.0–0.4.17, UI-Texttabelle (`chat.json`, `settings.json`).

## Unterhaltungen verwalten

### CHAT-001 — Neuen Chat anlegen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS das Anlegen eines neuen, leeren Chats erlauben.
- **Akzeptanzkriterien:**
  - AK1: WENN „Neuer Chat" gewählt wird, DANN erscheint ein leerer Chat mit Eingabefokus.
  - AK2: WENN ein neuer Chat angelegt wird, DANN übernimmt er das Modell des zuvor aktiven Chats.
  - AK3: GEGEBEN die Einstellung „nur ein leerer Chat gleichzeitig" (Default an) und ein bereits leerer Chat, WENN „Neuer Chat" gewählt wird, DANN wird zum vorhandenen leeren Chat gewechselt.
- **Quelle:** https://lmstudio.ai/docs/app/basics/chat · https://lmstudio.ai/blog/0.4.0

### CHAT-002 — Nachricht senden und Antwort streamen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN der Benutzer eine Nachricht absendet, MUSS die GUI die Modellantwort tokenweise anzeigen, während sie entsteht.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein geladenes Modell, WENN eine Nachricht gesendet wird, DANN erscheint das erste Token, sobald es erzeugt ist, und der Text wächst fortlaufend.
  - AK2: SOLANGE der Prompt verarbeitet wird, zeigt die GUI den Fortschritt in Prozent.
  - AK3: GEGEBEN das Modell lädt noch, WENN eine Nachricht gesendet wird, DANN wird sie vorgemerkt und nach Abschluss des Ladens automatisch abgeschickt.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.0

### CHAT-003 — Generierung abbrechen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE eine Antwort erzeugt wird, MUSS die GUI einen Abbruch anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN „Stopp" gewählt wird, DANN endet die Erzeugung innerhalb einer Sekunde und der bis dahin erzeugte Text bleibt erhalten.
  - AK2: WENN abgebrochen wurde, DANN weist die Nachricht den Stoppgrund „vom Benutzer gestoppt" aus.
- **Quelle:** https://github.com/lmstudio-ai/localization/tree/main/en (chat.json)

### CHAT-004 — Ordner
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Chats in beliebig tief verschachtelbaren Ordnern organisieren lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Chat per Drag-and-drop auf einen Ordner gezogen wird, DANN liegt er danach in diesem Ordner.
  - AK2: WENN ein Ordner in einen anderen gezogen wird, DANN wird er mit Inhalt verschachtelt.
- **Quelle:** https://lmstudio.ai/docs/app/basics/chat

### CHAT-005 — Umbenennen und automatische Titel
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Chats umbenennbar machen und auf Wunsch automatisch vom Modell erzeugte Titel vergeben.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Chat umbenannt wird, DANN erscheint der neue Name in Seitenleiste und Tab.
  - AK2: GEGEBEN die Einstellung „immer", WENN die erste Antwort eines Chats fertig ist, DANN erhält der Chat einen aus dem Inhalt abgeleiteten Titel.
  - AK3: GEGEBEN die Einstellung „nie", DANN wird kein Titel erzeugt.
- **Details:** Modi Nie / Automatisch (abhängig von der Generierungsgeschwindigkeit) / Immer.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.24 · UI-Texttabelle (settings.json)

### CHAT-006 — Chat duplizieren
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS einen Chat samt Verlauf und angehängter Dateien duplizieren können.
- **Akzeptanzkriterien:**
  - AK1: WENN „Duplizieren" gewählt wird, DANN entsteht ein unabhängiger Chat mit identischem Verlauf; Änderungen an der Kopie wirken nicht auf das Original.
- **Quelle:** https://lmstudio.ai/docs/app/basics/chat

### CHAT-007 — Mehrfachauswahl und Sammelaktionen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS mehrere Chats und Ordner gleichzeitig auswählen und gemeinsam verschieben oder löschen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN mit Mod-Klick bzw. Shift-Klick mehrere Einträge gewählt sind und „Löschen" ausgelöst wird, DANN werden nach einer Bestätigung alle gewählten Einträge gelöscht.
  - AK2: WENN „In Ordner zusammenfassen" gewählt wird, DANN liegen alle gewählten Einträge in einem neuen Ordner.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.25 · https://lmstudio.ai/blog/lmstudio-v0.3.26

### CHAT-008 — Chat löschen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Chats löschen können und dabei wahlweise in den Papierkorb des Betriebssystems verschieben.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Einstellung „Papierkorb", WENN ein Chat gelöscht wird, DANN ist seine Datei im Papierkorb des Betriebssystems wiederherstellbar.
  - AK2: GEGEBEN die Einstellung „sofort löschen", WENN ein Chat gelöscht wird, DANN ist die Datei entfernt.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.25

### CHAT-009 — Sortierung der Chatliste
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS die Chatliste nach Änderungsdatum, Erstelldatum oder Tokenzahl sortieren können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Sortierkriterium gewählt wird, DANN ordnet sich die Liste entsprechend und die Wahl bleibt nach Neustart erhalten.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.27

### CHAT-010 — Dateibasierte Persistenz
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS jeden Chat als eigene Datei im Datenverzeichnis speichern und Änderungen an der Ordnerstruktur im Dateisystem übernehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Nachricht hinzukommt, DANN ist sie nach einem Neustart der Anwendung vorhanden.
  - AK2: WENN eine Chat-Datei im Dateimanager in einen anderen Unterordner verschoben wird, DANN erscheint der Chat in der GUI im entsprechenden Ordner, ohne Neustart.
  - AK3: WENN „Im Dateimanager zeigen" gewählt wird, DANN öffnet sich der Dateimanager mit markierter Chat-Datei.
- **Details:** Referenz: JSON unter `~/.lmstudio/conversations/`; das Format ist ausdrücklich kein stabiler Vertrag.
- **Abhängigkeiten:** APP-024
- **Quelle:** https://lmstudio.ai/docs/app/basics/chat

### CHAT-011 — Geteilte Ansicht
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS zwei Chats nebeneinander anzeigen und in beiden gleichzeitig generieren können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Chat-Tab auf eine Fensterhälfte gezogen wird, DANN erscheinen zwei Bereiche mit je einem Chat.
  - AK2: GEGEBEN zwei Bereiche, WENN in beiden eine Nachricht gesendet wird, DANN laufen beide Generierungen gleichzeitig.
  - AK3: WENN ein Bereich geschlossen wird, DANN füllt der andere das Fenster.
- **Details:** Höchstens zwei Bereiche.
- **Abhängigkeiten:** SRV-030
- **Quelle:** https://lmstudio.ai/docs/app/basics/chat · https://lmstudio.ai/blog/0.4.0

### CHAT-012 — Modell je Chat merken
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS je Chat das zuletzt verwendete Modell speichern und beim Öffnen des Chats anbieten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN das gemerkte Modell ist geladen, WENN der Chat geöffnet wird, DANN wird automatisch auf dieses Modell umgeschaltet.
  - AK2: GEGEBEN das gemerkte Modell ist nicht geladen, WENN der Chat geöffnet wird, DANN bietet die GUI an, es zu laden oder das aktuelle Modell zu verwenden.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.25

## Nachrichten bearbeiten

### CHAT-020 — Nachricht kopieren, bearbeiten, löschen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS jede Nachricht eines Chats kopieren, bearbeiten und löschen lassen, unabhängig von ihrer Rolle.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Assistentennachricht kopiert wird, DANN enthält die Zwischenablage nur den Antworttext ohne Reasoning-Abschnitt.
  - AK2: WENN eine Nachricht bearbeitet und gespeichert wird, DANN geht der geänderte Text in den Kontext der nächsten Generierung ein.
  - AK3: FALLS eine Bearbeitung mit ungespeicherten Änderungen verlassen wird, DANN fragt die GUI nach Speichern, Verwerfen oder Weiterbearbeiten.
  - AK4: WENN eine Nachricht gelöscht wird, DANN verlangt die GUI eine Bestätigung.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.24 · UI-Texttabelle (chat.json)

### CHAT-021 — Antwort neu erzeugen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS eine Assistentennachricht neu erzeugen lassen und dabei frühere Fassungen behalten.
- **Akzeptanzkriterien:**
  - AK1: WENN „Neu erzeugen" gewählt wird, DANN entsteht eine neue Fassung an derselben Position.
  - AK2: GEGEBEN mehrere Fassungen, WENN vor- oder zurückgeblättert wird, DANN wird die jeweilige Fassung angezeigt und als Kontext für Folgenachrichten verwendet.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.0

### CHAT-022 — Unterhaltung verzweigen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS ab einer beliebigen Nachricht einen neuen Chat abzweigen, der den Verlauf bis einschließlich dieser Nachricht enthält.
- **Akzeptanzkriterien:**
  - AK1: WENN „Ab hier verzweigen" gewählt wird, DANN entsteht ein neuer Chat mit dem Verlauf bis zu dieser Nachricht; der Ursprungschat bleibt unverändert.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.0

### CHAT-023 — Antwort fortsetzen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS das Modell eine vorhandene Assistentennachricht an deren Ende fortsetzen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN „Fortsetzen" auf einer unvollständigen Assistentennachricht gewählt wird, DANN wird der neue Text an die bestehende Nachricht angehängt.
- **Quelle:** UI-Texttabelle (chat.json)

### CHAT-024 — Nachrichten ohne Generierung einfügen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO der Entwicklermodus aktiv ist, MUSS die GUI Nachrichten in der Rolle Benutzer oder Assistent in den Verlauf einfügen können, ohne eine Generierung auszulösen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Eingaberolle auf „Assistent" gestellt und „Hinzufügen" gewählt wird, DANN erscheint der Text als Assistentennachricht und es startet keine Generierung.
  - AK2: WENN anschließend eine Benutzernachricht gesendet wird, DANN gehen die eingefügten Nachrichten in den Kontext ein.
- **Abhängigkeiten:** APP-003
- **Quelle:** https://lmstudio.ai/docs/app/user-interface/modes · https://lmstudio.ai/blog/lmstudio-v0.3.17

### CHAT-025 — Chat leeren
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS alle Nachrichten eines Chats nach Bestätigung entfernen können.
- **Akzeptanzkriterien:**
  - AK1: WENN „Alles löschen" bestätigt wird, DANN ist der Verlauf leer, Systemprompt und Einstellungen des Chats bleiben erhalten.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.3

### CHAT-026 — Systemprompt je Chat
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS je Chat einen Systemprompt bearbeitbar machen und dessen Tokenzahl anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Systemprompt geändert wird, DANN gilt er ab der nächsten Generierung dieses Chats.
  - AK2: SOLANGE der Systemprompt bearbeitet wird, zeigt die GUI die aktuelle Tokenzahl gemäß Tokenizer des geladenen Modells.
  - AK3: WENN der große Editor geöffnet wird, DANN erscheint der Systemprompt in einem eigenen Tab mit voller Breite.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.15

## Anhänge

### CHAT-030 — Bilder anhängen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO ein bildfähiges Modell geladen ist, MUSS die GUI Bilder per Dateiauswahl, Drag-and-drop oder Zwischenablage an eine Nachricht anhängen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein JPEG-, PNG- oder WebP-Bild angehängt und die Nachricht gesendet wird, DANN bezieht die Antwort den Bildinhalt ein.
  - AK2: FALLS das geladene Modell keine Bilder unterstützt, DANN zeigt die GUI eine entsprechende Meldung und sendet das Bild nicht.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.1 · https://lmstudio.ai/blog/lmstudio-v0.3.6

### CHAT-031 — Begrenzung der Bildgröße
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Bild größer als die konfigurierte Kantenlänge ist, MUSS die Anwendung es vor der Übergabe an das Modell proportional verkleinern.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung, WENN ein Bild mit 4000 px längster Seite angehängt wird, DANN erhält das Modell ein Bild mit 2048 px längster Seite.
  - AK2: WENN die Grenze in den Einstellungen geändert wird, DANN gilt sie für nachfolgend gesendete Bilder.
- **Details:** Default 2048 px seit 0.3.31.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.31

### CHAT-032 — Von Tools erzeugte Bilder
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Tool ein Bild als Ergebnis liefert, MUSS die GUI es im Chat anzeigen und zum Speichern und Kopieren anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Tool-Ergebnis ein Bild enthält, DANN wird es inline dargestellt und hat Schaltflächen für Herunterladen und Kopieren.
- **Abhängigkeiten:** MCP-010
- **Quelle:** https://lmstudio.ai/blog/0.4.0

Dokumentanhänge sind in `07-dokumente-und-rag.md` beschrieben.

## Reasoning

### CHAT-040 — Darstellung von Reasoning-Abschnitten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Antwort einen Reasoning-Abschnitt enthält, MUSS die GUI ihn getrennt vom Antworttext in einem einklappbaren Block darstellen.
- **Akzeptanzkriterien:**
  - AK1: SOLANGE das Modell Reasoning erzeugt, wird der Block mit laufendem Inhalt und Dauer angezeigt.
  - AK2: WENN das Reasoning endet, DANN ist der Block standardmäßig eingeklappt und der Antworttext erscheint darunter.
  - AK3: GEGEBEN die Einstellung „Reasoning standardmäßig ausklappen", DANN bleibt der Block geöffnet.
- **Abhängigkeiten:** INF-030
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.8 · https://lmstudio.ai/blog/lmstudio-v0.3.9

### CHAT-041 — Reasoning ein- und ausschalten
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO das Modell schaltbares Reasoning unterstützt, MUSS die GUI im Eingabebereich einen Schalter dafür anbieten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell mit schaltbarem Reasoning, WENN der Schalter aus ist, DANN enthält die Antwort keinen Reasoning-Abschnitt.
  - AK2: GEGEBEN ein Modell ohne diese Fähigkeit, DANN wird der Schalter nicht angezeigt.
- **Abhängigkeiten:** INF-031
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.19

## Darstellung

### CHAT-050 — Markdown-Darstellung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Antworten als Markdown darstellen, einschließlich Tabellen und Codeblöcken mit Syntaxhervorhebung.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Antwort einen umzäunten Codeblock enthält, DANN wird er mit Hervorhebung und einer Kopierschaltfläche dargestellt, die beim Scrollen sichtbar bleibt.
  - AK2: WENN die Ansicht auf „Klartext" oder „Monospace" gestellt wird, DANN wird der Rohtext ohne Formatierung angezeigt.
  - AK3: SOLANGE gestreamt wird, wird unvollständiges Markdown ohne Darstellungsfehler angezeigt.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.24 · UI-Texttabelle (chat.json)

### CHAT-051 — Mathematische Formeln
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS LaTeX-Formeln in Antworten gesetzt darstellen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Antwort Formeln in `\( … \)`, `\[ … \]` oder `$ … $` enthält, DANN werden sie als Formel gesetzt.
  - AK2: WENN eine Antwort Währungsbeträge wie „$5 und $10" enthält, DANN werden diese nicht als Formel interpretiert.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.8 · https://lmstudio.ai/changelog/lmstudio-v0.4.7

### CHAT-052 — Diagramme
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Mermaid-Codeblöcke als Diagramm darstellen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Antwort einen gültigen Mermaid-Block enthält, DANN wird das Diagramm gerendert und lässt sich im Vollbild anzeigen und als PNG speichern.
  - AK2: FALLS der Block ungültig ist, DANN wird der Quelltext angezeigt.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.17

### CHAT-053 — Schrift und Breite
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Schriftgröße und Breite des Chatbereichs einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Schriftgröße geändert wird, DANN ändert sich die Darstellung aller Nachrichten sofort.
  - AK2: WENN „auf Fensterbreite ausdehnen" aktiviert ist, DANN nutzt der Chat die volle Fensterbreite.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.15

## Statistik und Kontext

### CHAT-060 — Generierungsstatistik
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS zu jeder erzeugten Antwort Tokens pro Sekunde, Tokenzahl, Zeit bis zum ersten Token und den Stoppgrund anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Antwort endet, DANN sind die vier Werte an der Nachricht abrufbar.
  - AK2: WENN die Anzeigeeinstellung auf „nur letzte Nachricht", „nur Tooltip" oder „alle Nachrichten" gestellt wird, DANN erscheinen die Werte entsprechend.
  - AK3: WENN ein Draft-Modell beteiligt war, DANN werden zusätzlich akzeptierte und gesamte Draft-Tokens angezeigt.
- **Details:** Stoppgründe wie in SDK-015.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.17 · UI-Texttabelle (chat.json)

### CHAT-061 — Tokenzähler und Kontextfüllstand
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS die Tokenzahl der aktuellen Eingabe und den Füllstand des Kontextfensters fortlaufend anzeigen.
- **Akzeptanzkriterien:**
  - AK1: SOLANGE der Benutzer tippt, wird die Tokenzahl der Eingabe mit dem Tokenizer des geladenen Modells aktualisiert.
  - AK2: WENN der Füllstand angeklickt wird, DANN wechselt die Anzeige zwischen „belegt/gesamt" in Tokens und Prozent.
  - AK3: WENN Systemprompt oder Tool-Definitionen vorhanden sind, DANN sind sie im Füllstand enthalten.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.3 · https://lmstudio.ai/blog/lmstudio-v0.3.17

### CHAT-062 — Hinweis bei Kontextüberlauf
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS der Verlauf die Kontextlänge des geladenen Modells überschreitet, MUSS die GUI darauf hinweisen und gemäß der eingestellten Überlaufstrategie verfahren.
- **Akzeptanzkriterien:**
  - AK1: WENN der Verlauf die Kontextlänge übersteigt, DANN erscheint ein sichtbarer Hinweis im Chat.
  - AK2: WENN generiert wird, DANN wird die in INF-010 eingestellte Strategie angewendet.
- **Abhängigkeiten:** INF-010
- **Quelle:** UI-Texttabelle (chat.json, config.json)

## Suche, Notizen, Export

### CHAT-070 — Suche im Chat
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS eine Textsuche im geöffneten Chat bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Begriff gesucht wird, DANN werden alle Treffer in Nachrichtentext, Codeblöcken und Reasoning-Blöcken hervorgehoben und sind der Reihe nach anspringbar.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.27

### CHAT-071 — Suche über alle Chats
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS eine Volltextsuche über Titel und Nachrichteninhalte aller Chats bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Begriff gesucht wird, DANN werden alle Chats aufgelistet, deren Titel oder Nachrichten ihn enthalten.
  - AK2: WENN ein Treffer gewählt wird, DANN öffnet sich der Chat an der Fundstelle.
- **Details:** Reasoning- und Tool-Blöcke sind in der Referenz von der globalen Suche ausgenommen.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.27 · https://lmstudio.ai/changelog/lmstudio-v0.4.7

### CHAT-072 — Notizen zum Chat
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS je Chat frei formulierte Notizen speichern, die nie an das Modell gesendet werden.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Notiz geschrieben wird, DANN ist sie ohne ausdrückliches Speichern nach Neustart vorhanden.
  - AK2: WENN generiert wird, DANN ist der Notizinhalt nicht Teil des Prompts.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.0

### CHAT-073 — Chat exportieren
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS einen Chat als PDF, Markdown oder Klartext exportieren.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Format gewählt wird, DANN entsteht eine Datei mit Systemprompt und allen Nachrichten in Reihenfolge.
  - AK2: WENN der Chat Bilder enthält, DANN sind sie im PDF- und Markdown-Export enthalten.
  - AK3: WENN als PDF exportiert wird, DANN ist das Markdown formatiert gesetzt.
- **Quelle:** https://lmstudio.ai/blog/0.4.0 · https://lmstudio.ai/changelog/lmstudio-v0.4.17
