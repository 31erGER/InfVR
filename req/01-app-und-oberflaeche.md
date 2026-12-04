# 01 — Anwendung und Oberfläche

Präfix `APP`. Rahmenfunktionen der Desktop-Anwendung, die keinem Fachbereich zugeordnet sind.

Quellenbasis: <https://lmstudio.ai/docs/app>, Release Notes, UI-Texttabelle <https://github.com/lmstudio-ai/localization/tree/main/en>.

## Aufbau und Navigation

### APP-001 — Hauptbereiche
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS die Bereiche Chat, Modellsuche, lokale Modelle, Entwickler/Server, Runtimes, Downloads und Einstellungen über eine ständig sichtbare Navigation erreichbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Navigationseintrag gewählt wird, DANN wird der zugehörige Bereich angezeigt, ohne dass laufende Generierungen oder Downloads abbrechen.
  - AK2: GEGEBEN ein beliebiger Bereich, WENN das zugehörige Tastaturkürzel gedrückt wird, DANN wechselt die GUI in den Zielbereich.
- **Quelle:** https://lmstudio.ai/docs/app/basics · https://lmstudio.ai/blog/0.4.0

### APP-002 — Position der Navigationsleiste
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS die Navigationsleiste wahlweise oben oder links anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Einstellung geändert wird, DANN wechselt die Position sofort und bleibt nach Neustart erhalten.
- **Quelle:** https://lmstudio.ai/blog/0.4.0

### APP-003 — Benutzer- und Entwicklermodus
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS zwei Ausbaustufen anbieten: einen Benutzermodus, der nur das Chatten mit automatisch konfigurierten Modellen zeigt, und einen Entwicklermodus, der alle Lade-, Inferenz- und Serverfunktionen zeigt.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN der Benutzermodus, WENN ein Modell geladen wird, DANN geschieht dies ohne Parameterdialog mit automatisch gewählten Einstellungen.
  - AK2: WENN der Entwicklermodus aktiviert wird, DANN sind erweiterte Ladeparameter, die Parameter-Seitenleiste und der Entwicklerbereich sichtbar.
  - AK3: WENN der Modus gewechselt wird, DANN bleiben geladene Modelle und offene Chats unverändert.
- **Details:** Bis 0.3.x drei Stufen (User, Power User, Developer); seit 0.4.0 zwei.
- **Quelle:** https://lmstudio.ai/docs/app/user-interface/modes

### APP-004 — Einstellungen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS einen zentralen Einstellungsdialog mit thematisch getrennten Abschnitten bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Dialog geöffnet wird, DANN sind mindestens die Abschnitte Allgemein, Chat, Entwickler, Tools & Integrationen, Hardware, Runtime und Server vorhanden.
  - AK2: WENN eine Einstellung geändert wird, DANN wirkt sie ohne Neustart, sofern sie nicht ausdrücklich als neustartpflichtig gekennzeichnet ist, und bleibt über Neustarts erhalten.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.16 · https://lmstudio.ai/blog/0.4.0

### APP-005 — Anpassung an schmale Fenster
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE das Fenster schmaler als die Mindestbreite für die Mehrspaltenansicht ist, MUSS die GUI Seitenleisten als einblendbare Überlagerungen darstellen.
- **Akzeptanzkriterien:**
  - AK1: WENN das Fenster verkleinert wird, DANN bleibt der Chat-Inhalt vollständig bedienbar und es entsteht kein horizontales Scrollen.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.18

## Sprache, Darstellung, Bedienung

### APP-010 — Oberflächensprachen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS in mehreren Sprachen verfügbar sein und die Sprache zur Laufzeit umschaltbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN in den Einstellungen eine Sprache gewählt wird, DANN erscheinen alle übersetzten Texte in dieser Sprache.
  - AK2: FALLS ein Text in der gewählten Sprache fehlt, DANN wird er auf Englisch angezeigt.
- **Details:** Referenz: über 33 von der Community gepflegte Sprachen; Texte liegen als JSON je Bereich in einem öffentlichen Repository. Rechts-nach-links-Schrift wird nicht unterstützt.
- **Quelle:** https://lmstudio.ai/docs/app/user-interface/languages

### APP-011 — Farbschemata
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS mehrere Farbschemata sowie die automatische Übernahme des Systemschemas anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Schema gewählt wird, DANN wechselt die Darstellung sofort.
  - AK2: GEGEBEN die Einstellung „System", WENN das Betriebssystem zwischen Hell und Dunkel wechselt, DANN folgt die GUI.
- **Details:** Referenz: Dunkel, Hell, Sepia, Solarized Dark, Deep Dark, System.
- **Quelle:** https://lmstudio.ai/docs/app/user-interface/themes

### APP-012 — Tastaturkürzel
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS die häufigsten Aktionen über Tastaturkürzel auslösbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN eines der Kürzel aus der Tabelle gedrückt wird, DANN wird die zugeordnete Aktion ausgeführt.
  - AK2: WENN die Kürzel für Senden und Regenerieren in den Einstellungen geändert werden, DANN gelten die neuen Kürzel.
- **Details:** (macOS: Cmd, sonst Ctrl)

  | Kürzel | Aktion |
  |---|---|
  | Mod+N | Neuer Chat |
  | Mod+Shift+N | Neuer Ordner |
  | Mod+L | Modellauswahl/-lader |
  | Mod+Shift+M | Modellsuche |
  | Mod+Shift+R | Runtimes |
  | Mod+Shift+H | Hardware/GPU-Steuerung |
  | Mod+, | Einstellungen |
  | Mod+E | Systemprompt-Editor |
  | Mod+Shift+D | Chat duplizieren |
  | Mod+F | Im Chat suchen |
  | Mod+Shift+F | Alle Chats durchsuchen |
  | Mod+Shift+J | Serverlogs als Fenster |
  | Mod+V | Bild einfügen |
- **Quelle:** https://lmstudio.ai/docs/app/basics/chat · Release Notes 0.3.x–0.4.0 (offizielle Kürzelseite ist Platzhalter)

### APP-013 — Deeplinks
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS ein eigenes URL-Schema registrieren, über das Webseiten einen Modelldownload oder die Installation eines MCP-Servers anstoßen können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Download-Deeplink geöffnet wird, DANN erscheint ein Dialog mit Downloadoptionen für das benannte Modell; es wird nichts ohne Bestätigung heruntergeladen.
  - AK2: WENN ein MCP-Deeplink geöffnet wird, DANN wird die Serverkonfiguration zur Bestätigung angezeigt und erst danach übernommen.
- **Details:** Referenz: `lmstudio://add_mcp?name=<name>&config=<base64-JSON>`.
- **Abhängigkeiten:** DISC-010, MCP-004
- **Quelle:** https://lmstudio.ai/docs/app/mcp/deeplink

## Lebenszyklus der Anwendung

### APP-020 — Ersteinrichtung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN die Anwendung erstmals gestartet wird, MUSS sie einen überspringbaren Einrichtungsablauf anbieten, der ein zur Hardware passendes erstes Modell zum Download vorschlägt.
- **Akzeptanzkriterien:**
  - AK1: WENN der Ablauf übersprungen wird, DANN ist die Anwendung ohne Modell voll bedienbar.
  - AK2: WENN das vorgeschlagene Modell akzeptiert wird, DANN startet dessen Download und nach Abschluss ist ein Chat damit möglich.
  - AK3: WENN in den Einstellungen die Hinweise zurückgesetzt werden, DANN erscheinen die Einführungshinweise erneut.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.3 · https://lmstudio.ai/blog/lmstudio-v0.3.5

### APP-021 — Anwendungsaktualisierung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN beim Start eine neuere Version verfügbar ist, MUSS die Anwendung dies melden und die Aktualisierung aus der Anwendung heraus anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN eine neue Version vorliegt, DANN erscheint eine Meldung mit den Optionen „jetzt" und „später".
  - AK2: WENN die Aktualisierung gewählt wird, DANN wird der Fortschritt angezeigt und nach Abschluss ein Neustart angeboten.
  - AK3: FALLS keine Netzverbindung besteht, DANN startet die Anwendung ohne Fehlermeldung.
- **Details:** macOS und Windows seit 0.3.6, Linux (AppImage, .deb) seit 0.4.22.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.6 · https://lmstudio.ai/changelog/lmstudio-v0.4.22

### APP-022 — Release-Kanäle
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS zwischen einem stabilen und einem Beta-Kanal für Aktualisierungen wählen lassen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN der Kanal „Beta", WENN nach Aktualisierungen gesucht wird, DANN werden auch Beta-Versionen angeboten.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.3 · https://lmstudio.ai/beta-releases

### APP-023 — Hintergrundbetrieb über das System-Tray
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO der Hintergrunddienst aktiviert ist, MUSS die Anwendung beim Schließen des Fensters im System-Tray weiterlaufen und geladene Modelle sowie den Server aktiv halten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein laufender Server, WENN das Fenster geschlossen wird, DANN beantwortet der Server weiterhin Anfragen.
  - AK2: WENN das Tray-Menü geöffnet wird, DANN bietet es mindestens Fenster öffnen, Server-Basis-URL kopieren und Beenden.
- **Abhängigkeiten:** SRV-041
- **Quelle:** https://lmstudio.ai/docs/developer/core/headless

### APP-024 — Datenablage im Benutzerverzeichnis
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS alle Benutzerdaten in einem dokumentierten Verzeichnis unterhalb des Benutzerprofils als lesbare Dateien ablegen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Chat, ein Preset oder eine MCP-Konfiguration gespeichert wird, DANN liegt danach eine entsprechende Datei im Datenverzeichnis.
  - AK2: WENN das Datenverzeichnis auf einen anderen Rechner kopiert wird, DANN stehen dort Chats und Presets zur Verfügung.
- **Details:** Referenz `~/.lmstudio/` mit `models/`, `conversations/`, `config-presets/`, `hub/`, `server-logs/`, `mcp.json`, `bin/`.
- **Quelle:** https://lmstudio.ai/docs/app/basics/chat · https://lmstudio.ai/docs/app/presets

### APP-025 — Optionales Benutzerkonto
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS ohne Benutzerkonto vollständig lokal nutzbar sein und eine Anmeldung nur für Online-Funktionen verlangen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN kein angemeldeter Benutzer, WENN Modelle gesucht, geladen und im Chat oder über die API verwendet werden, DANN erscheint keine Anmeldeaufforderung.
  - AK2: WENN Veröffentlichen im Hub oder der Geräteverbund aufgerufen wird, DANN wird zur Anmeldung aufgefordert.
- **Abhängigkeiten:** HUB-010, LINK-001
- **Quelle:** https://lmstudio.ai/docs/lmlink
