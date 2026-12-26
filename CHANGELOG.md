# Änderungsprotokoll (Changelog)

Alle wesentlichen Änderungen an InfVR werden in dieser Datei dokumentiert. Das Format orientiert sich an [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionsnummern folgen [Semantic Versioning](https://semver.org/).

Neue Version setzen: `bash tools/version.sh patch|minor|major|<X.Y.Z>` (hält `Cargo.toml`, `Cargo.lock`, `crates/app-tauri/tauri.conf.json`, `frontend/package.json` und `frontend/package-lock.json` synchron).

## [0.10.0] — 2026-12-26

### Neu
- **Statistik auf der Startseite der neuen Oberfläche (`STAT-004`, `E-060`, `SOF-223`/`SOF-224`):** Die Statistik liegt unter der Live-Zone auf „Start“; der eigene Eintrag in der Leiste entfällt, in der bisherigen Oberfläche bleibt die eigene Ansicht bestehen.
- **Anfrageart genauer und Tagesnavigation (`STAT-001/AK1`, `STAT-003/AK1`, `E-059`):** Werkzeug-Anfragen unterscheiden Fortsetzungen nach einem Werkzeug-Ergebnis (`*_tools_followup`) und nennen die Anzahl der Werkzeuge (`tool_count`, nur die Länge des `tools`-Arrays); die Auswertung akzeptiert optional `day` und liefert dann nur den gewählten Kalendertag in 24 Stunden-Eimern, die Ansicht führt eine Tagesnavigation unter den Diagrammen.
- **Templates-Seitenleiste nach Engine gegliedert (`SOF-228`):** Die Modellkarten werden zusätzlich nach Engine gruppiert.
- **Wechsel wartet auf laufende Anfragen (`GW-006/AK2`, `SOF-215`, `E-061`):** Der Dienst beendet den laufenden Server erst, wenn die laufenden Anfragen zu Ende sind, statt nach einer Abarbeitungsfrist abzubrechen; der Abbruch bleibt nur für den Stillstand.

### Geändert
- **`gateway_drain_s` entfernt (`E-061`, `GW-006/AK3`):** Die veraltete Einstellung erscheint in keiner Einstellungsansicht mehr.

## [0.9.2] — 2026-12-23

### Behoben
- **Token-Geschwindigkeit bei Radiance (`UI-008/AK4`):** Der Adapter meldet jetzt den Zähler `radiance:decode_tokens_total` unter `/metrics` (je Schritt gezählt, Codeberg-Issue #376), sodass die Startseite den Durchsatz und seinen Verlauf zeigt statt „nicht verfügbar“. Die Statistik über die Anfrage-Timings war davon unberührt.

## [0.9.1] — 2026-12-23

### Neu
- **Freigabenotiz beim Server-Archiv (`DIST-019/AK9`):** `tools/server-archiv.sh bauen` erzeugt neben `dist/infvr-server-<Version>-x86_64-linux.tar.gz` die Begleitdatei `dist/infvr-server-<Version>-x86_64-linux.md` und legt dieselbe Notiz als `infvr-server/RELEASE-<Version>.md` ins Archiv. Sie trägt die Versionsnummer im Titel, Versions- und Bau-Metadaten (Bau-Revision, Erstellungszeit, Lizenz, Plattform, Inhalt, Start), den Abschnitt der Version aus diesem Protokoll und — in der Begleitdatei — Größe und SHA-256 des Archivs; ältere Notizen werden wie die Archive nach `dist-backup/` verschoben.
- **Archiv ohne Versionsnummer als Bau-Artefakt (`DIST-019/AK10`):** `tools/server-archiv.sh bauen` packt das Archiv jetzt ohne Versionsnummer als echte Datei `dist/infvr-server-x86_64-linux.tar.gz` (keine Verknüpfung) und erzeugt dieselbe Datei zusätzlich mit Versionsnummer `dist/infvr-server-<Version>-x86_64-linux.tar.gz`; beide sind bytegleich. Ältere versionierte Archive werden wie bisher nach `dist-backup/` verschoben.

## [0.9.0] — 2026-12-23

### Neu
- **Gemessene KV-Cache-Belegung bei Radiance (`UI-013/AK7`, `E-057`, ersetzt `E-054`):** Der GPU-Speicher-Ring zerlegt den Rest jetzt zusätzlich in KV-Cache (die von der Engine unter `/metrics` gemeldete Höchstbelegung `radiance:kv_cache_max_bytes`) und „Puffer & Treiber“; Preset-Angaben ersetzen nie eine gemessene Länge oder Belegung.
- **Draft-Akzeptanz (MTP/DFlash) in der Statistik (`STAT-001/AK1`, `E-058`):** Jede protokollierte Anfrage nennt, soweit die Engine sie meldet, angenommene und vorgeschlagene Draft-Tokens, Akzeptanzrate und mittlere Akzeptanzlänge (passiv aus `timings.draft_n`/`draft_n_accepted` bzw. `metrics.speculative_decoding`); die Übersicht zeigt Gesamtakzeptanz und mittlere Akzeptanzlänge, die Spalte „Draft-Akzeptanz“ lässt sich über die Spaltenwahl ein- und ausblenden.

## [0.8.1] — 2026-12-23

### Geändert
- **Entscheidungen E-054, E-055 und E-056 als angenommen vermerkt:** Die in 0.8.0 freigegebenen Entscheidungen (GPU-Speicher-Aufteilung bei Radiance, Reasoning-Stufe je Anfrage, Absender und Anfrageart mit Spaltenwahl) tragen nun den Status `angenommen` statt `vorgeschlagen`; der Inhalt und das Verhalten ändern sich nicht.

## [0.8.0] — 2026-12-23

### Neu
- **Reasoning-Stufe je Anfrage in der Statistik (`STAT-001/AK1`, `E-055`):** Jede protokollierte Anfrage nennt die wirksame Reasoning-Stufe (`reasoning_effort` bzw. `reasoning.effort` oder `output_config.effort`), also die Stufe des Körpers, der an die Engine ging — nach Leitplanken-Umschreibung oder -Entfernung. Sie erscheint als Spalte „Denkstufe“ in der Liste der letzten Anfragen und im CSV-Export.
- **Absender und Anfrageart je Anfrage (`STAT-001/AK1`, `E-056`):** Die Statistik protokolliert zusätzlich, von wem eine Anfrage kam (Markierung `X-InfVR-Client`, sonst `User-Agent`; nur geschlossene Kennungen wie `pi`, `paperclip`, `curl`, `openai`, `anthropic`, `other` — der Roh-Header wird nie gespeichert) und was sie wollte (aus Pfad und Strukturfeldern: `chat`, `completion`, `responses`, `messages`, `embeddings`, mit `_tools`-Endung bei Werkzeugen, `structured` bei strukturierter Ausgabe).
- **Spaltenwahl in „Letzte Anfragen“ (`STAT-004/AK1`, `E-056`):** Alle Spalten der Tabelle lassen sich über eine Auswahl mit Häkchen einzeln ein- und ausblenden (die letzte sichtbare Spalte bleibt gesperrt); die Wahl wird lokal im Browser gespeichert und beim nächsten Öffnen wiederhergestellt.

### Geändert
- **GPU-Speicher-Aufteilung bei Radiance (`UI-013/AK7`, `E-054`):** Fehlt eine gemessene effektive Kontextlänge, benennt der GPU-Speicher-Ring den Rest jetzt auch bei Radiance „Kontext & Puffer“, wenn das Preset eine Kontextgrenze trägt (`max-model-len`, bei Radiance `models[<id>].max-model-len`); die Ansicht nennt die Grenze ausdrücklich als aus dem Preset und nicht gemessen. Instanzpfade `models[<id>].model` werden beim Modellanteil erkannt.
- **Speicherbelegung der Statistik in den Einstellungen (`STAT-004/AK3`):** Direkt an der Aufbewahrungsfrist `analytics_retention_days` steht in beiden Oberflächen die aktuell von `analytics.jsonl` belegte Speichergröße („Derzeit belegt: …“, 0 ohne Datei) und folgt jeder Änderung der Einstellung.

## [0.7.2] — 2026-12-23

### Geändert
- **Ausführlichere, strukturierte ?-Erklärung der Flag-Karten (`E-053`):** Die Erklärung beim Anklicken von `?` ist jetzt in sieben Abschnitte gegliedert: Auf einen Blick (Flag, Aliasse, Typ, Standard, aktueller Wert, Status), Gebrauchsfall der Gruppe, Wirkung (Hilftext der Engine, wörtlich), Verwendung mit Eingabehinweis und Beispielen mit Hinweisen relativ zum Standard, Vergleich von Standard und aktuellem Wert, Hinweise (veraltet, neu, geheim) und Empfehlung. Alles wird aus den Daten der Engine und der Zuordnungsdatei abgeleitet; Empfehlungen werden weiterhin nicht erfunden.

## [0.7.1] — 2026-12-23

### Geändert
- **Kompakte Flag-Karten mit ?-Erklärung im Template-Editor (`E-052`):** Jeder Flag-Eintrag in den Gebrauchsfall-Gruppen zeigt jetzt einen lesbaren Namen, darunter das Original-Flag und eine Ein-Satz-Zusammenfassung statt des immer sichtbaren, mehrzeiligen Hilftexts. Ein `?`-Button klappt die Vollerklärung auf: Wirkung (Hilftext der Engine, wörtlich), Beispiele aus Werttyp und Standard sowie Standard- und aktueller Wert; wo keine Empfehlung hinterlegt ist, gilt der Standard der Engine. Schließen über ×, Esc oder Klick von außen.

## [0.7.0] — 2026-12-23

### Neu
- **Flags als Favoriten im Template-Editor (`E-051`):** Jedes Flag in der neuen Oberfläche lässt sich mit einem Stern als Favorit markieren. Die markierten Flags stehen als eigener Abschnitt „Favoriten“ ganz oben in der Gruppen-Navigation — als Duplikat der bestehenden Gruppen, mit denselben Werten und denselben Filtern (Suche, „nur geänderte“, „alle“). Die Markierungen gelten browserweit über alle Templates, getrennt je Engine und Exemplar, und werden im Browser gespeichert statt im Preset.

## [0.6.0] — 2026-12-23

### Geändert
- **Flag-Gruppen als Navigation im Template-Editor (`UI-012/AK8`, `E-050`):** Die einklappbaren Gruppenkarten entfallen; links stehen die Gruppen in zwei Abschnitten („Server“ und „Modell“), rechts nur die Flags der angeklickten Gruppe. Die Zähler zeigen je Gruppe die Zahl sichtbarer und geänderter Parameter, und die Suche sowie „nur geänderte“ filtern auch die Navigation. Der bisherige Editor behält die Karten.

### Neu
- **Zeitstempel an den Hinweisen der Meldungsglocke (`UI-012/AK5`):** Jeder Hinweis trägt seine Erstellungszeit — heute als Uhrzeit mit Sekunden, ältere mit Datum und Uhrzeit — auch in der Hinweisliste der Startseite.

## [0.5.1] — 2026-12-23

### Geändert
- **Eigene Server-Gruppe im Template-Editor (`FLAG-012`, `E-049`):** Einstellungen des ganzen Prozesses stehen jetzt in der eigenen Gruppe „Server" statt in den Gebrauchsfall-Gruppen — bei Radiance alle `server.*`-, `memory.*`- und `scheduler.*`-Schlüssel, bei llama.cpp und vLLM Erreichbarkeit und Schlüssel. Die oberste Ebene zeigt dadurch nur noch die Server-Gruppe; die Gebrauchsfall-Gruppen erscheinen nur noch je Modell-Exemplar, die Doppelführung entfällt.

### Neu
- **Hinweis bei abweichenden Server-Einstellungen:** Ist ein Server bereits gestartet und weicht das geöffnete Template in Server-Einstellungen ab, meldet der Editor die abweichenden Schlüssel und erklärt, dass der laufende Server seine Einstellungen behält, bis er neu gestartet wird — beim Start wird der alte Server beendet und die neuen Server-Einstellungen gelten.

## [0.5.0] — 2026-12-23

### Geändert
- **Flag-Gruppen im Template-Editor nach dem Gebrauchsfall und der Wirkung (`FLAG-012`, `E-048`):** Die Gruppen folgen nicht mehr dem inneren Aufbau der Engines (`Wesentliches`, `Speicher und KV-Cache`, `GPU …`), sondern einem gemeinsamen Vokabular für alle Engines: „Starten & Erreichen“, „Kontext & Gedächtnis“, „Passt es auf die GPU?“, „Schnelligkeit & Parallelität“, „Antwortstil & Kreativität“, „Chat, Werkzeuge & Format“, „Schneller mit kleinem Entwurfsmodell“, „Bilder & Ton“ und „Beobachten & Fehler finden“. Jede Gruppe nennt in einem Satz, welche Wirkung ihre Flags haben (optionaler `hint` in der Zuordnungsdatei; ohne `hint` bleibt die Kategorie gültig). Kein Flag wurde entfernt, umbenannt oder in der `basic`-Einstufung verändert.

## [0.4.5] — 2026-12-22

### Neu
- **Selbstheilung des Endpunkts der Container-Laufzeit (`ENG-033`, `E-047`):** Ist das Image einer Container-Engine im aktiven Endpunkt der Container-Laufzeit nicht vorhanden (z. B. weil der aktive Docker-Kontext nach einem Neustart auf eine andere Engine zeigt), sucht InfVR die übrigen lokalen Endpunkte derselben Laufzeit (bei `docker` der Kontext `default` und die Kontexte aus `~/.docker/contexts/meta`) und startet die Engine dort, wo das Image vorhanden ist. Registrierung, Start, Stopp und Beseitigung von Restcontainern laufen gegen den gewählten Endpunkt; die Laufzeit-Konfiguration des Benutzers wird dabei nie verändert. Findet InfVR das Image nirgends, bleibt der bisherige Hinweis auf den Bezug unter „Engines“ oder „Modelle“ erhalten.

### Geändert
- **GPU-Belegung als Größe in der Anzeige:** Der GPU-Ring auf der Startseite zeigt neben dem Prozentsatz die belegte VRAM-Größe in gebräuchlicher Schreibweise (die Änderung stand im Vorfeld ohne Versionsbump im Commit „Release 0.4.4“).

### Behoben
- **Schema-Ermittlung im richtigen Endpunkt:** Auch die Registrierung und die Schema-/Versionsabfrage einer Container-Engine laufen, falls nötig, gegen den Endpunkt, in dem das Image vorhanden ist.

## [0.4.3] — 2026-12-21

### Geändert
- **Server-Archiv aufbewahren statt löschen:** `tools/server-archiv.sh bauen` verschiebt vorhandene Server-Archive vor dem Packen nach `dist-backup/` (bei gleicher Versionsnummer mit Zeitstempel, ohne Überschreiben), sodass alle Versionen erhalten bleiben; `dist/` enthält weiterhin nur den aktuellen Stand.

## [0.4.2] — 2026-12-21

### Neu
- **Effektive Kontextlänge auf der Serveransicht (`UI-008/AK6`):** Die Serveransicht zeigt die vom laufenden Server tatsächlich verwendete Kontextlänge in Token (bei llama.cpp je Slot aus `GET /slots`), auch wenn `--ctx-size` ungesetzt ist und `--fit` die Länge bestimmt hat; sonst „nicht verfügbar“. Neuer Befehl `server.context`, nur auf Anfrage.
- **Effektive Kontextlänge am Modell-Endpunkt (`GW-002/AK4`):** `GET /v1/models` nennt für das laufende Preset die effektive Kontextlänge der Engine (kleinste `n_ctx` je Slot) unter Alias, festem Namen und `active`, auch wenn `--ctx-size` ungesetzt ist und `--fit` die Länge bestimmt hat; die Ausgabelänge wird daraus abgeleitet. Clients wie Pi sehen damit die echte Grenze und können autokompaktieren; nicht laufende Presets nennen weiterhin die Preset- oder Kataloglänge. Solange kein Server bereit ist, bleibt für das zuletzt gestartete Preset und das Ziel des festen Namens die zuletzt gemeldete Länge stehen, damit neue Sitzungen nicht auf den Standardwert 33k zurückfallen.
- **GPU-Speicher-Aufteilung auf der Startseite (`UI-013/AK7`):** Läuft ein Server, zerlegt der GPU-Speicher-Ring das gemessene Belegte in Modell, Drafter und Vision (Dateigrößen der geladenen Dateien) und den Rest als Kontext-Anteil, solange die gemessene Kontextlänge vorliegt; ohne sie heißt der Rest „Sonstiges belegt“. Der Kontext-Anteil ist der Rest nach Abzug der Modelldateien (KV-Cache, Puffer, Treiber) und wird als solcher benannt; passt die Summe der Dateien nicht ins Belegte, bleibt es bei Belegt/Frei.

## [0.4.0] — 2026-12-21

### Neu
- **Lokale Statistik & Auswertung (`STAT-001` bis `STAT-004`, `E-046`):** Dauerhafte, streng datenschutzfreundliche Speicherung (`<Datenverzeichnis>/analytics.jsonl`, Rechte `0600`, ohne Gesprächsinhalte oder Zugangsdaten) von Anfragen, Token-Zahlen, TTFT/Tempo-Perzentilen, Modellwechseln, Stillständen/Leitplanken und aktivem GPU-/Energieverbrauch (`Wh`/`kWh`); neue Ansicht **„Statistik“** in neuer und bisheriger Oberfläche mit Zeitraumwahl, Modellfilter, SVG-Diagrammen, Modell-Tabelle, JSON-/CSV-Export und Zurücksetzen, kompakte **„Heute“**-Karte auf *Start*, Einstellungen `analytics_retention_days` & `analytics_include_usage` sowie `GET /api/analytics` an der Steuerschnittstelle.
- **Prozessname `InfVR` & Server-Speicher-/Datei-Übersicht (`PROC-015`):** Vorgebaute Radiance-Installationen starten den dynamischen Lader über einen sprechenden Link `InfVR` (`--argv0 InfVR`) statt `ld-linux-x86-64.so.2` (bestehende Startskripte werden beim nächsten Start automatisch angepasst); neuer Befehl `server.inspect` und Reiter **„Dateien“** unter *Server* zeigen die RAM-Aufteilung (InfVR-Dienst getrennt vom Engine-Prozess) sowie alle geladenen Modell-, Konfigurations-, Vorlagen-, Protokoll- und Statistikdateien.
- **Open-Source-Datenschutzprüfung:** `.gitignore` gegen Laufzeit-, `.jsonl`- und IDE-Dateien abgesichert, Beispielpfade und Platzhalter in Dokumenten bereinigt und automatische Prüfung `tools/check-privat.sh` ergänzt.

### Behoben
- **Fortschritt und Rückmeldung bei Container-Engine-Installationen (`ENG-028`):** Installation und Aktualisierung von Container-Engines (z. B. `llama.cpp` mit Docker/Vulkan) zeigen nun sofort einen Fortschrittsbalken (inkl. unbestimmtem Balken vor den ersten Schichtdaten), Schichtzähler, Abbrechen-Knopf, ausklappbare `docker pull`-Ausgabe sowie klare Erfolgs- und Fehlermeldungen in *Engines* und im Installationsdialog.

## [0.3.1] — 2026-12-21

### Geändert
- **Navigationsleiste:** Punkt unter dem aktiven Reiter entfernt (die aktive Ansicht bleibt über die hervorgehobene Pillen-Fläche und den Kontrast klar erkennbar).

## [0.3.0] — 2026-12-21

### Neu
- **Muse Glimmer 1.5 30B (Radiance) im Marketplace & Standard-Templates:** Aufnahme von `Danielkgr/Muse-Glimmer-1.5-30B-IQ4R-Radiance` (eingebettetes Chat-Template) und `Tangenius/Muse-Glimmer-1.5-30B-U5-DFlash2-Radiance` (5-Bit mit Begleitdatei `muse15.jinja`), jeweils mit abgestimmten Mehr-Agenten- und Einzelsitzungs-Vorlagen (262k Kontext, DFlash2, `i8`-KV-Cache).
- **Begleitdateien (`extra_files`) & `{model_dir}`:** `hf_download`-Einträge können Begleitdateien desselben Repositories mitladen, prüfen und bereinigen; Vorlagen lösen `{model_dir}` automatisch auf den Ordner der Modelldatei auf (etwa für `override-chat-template`).
- **Fern-Aktualisierung des Marketplace (`DL-011`):** Abruf der gepflegten `empfehlungen.toml` über die einstellbare Quelle `recommendations_url` per „Liste aktualisieren“ sowie opt-in einmal in 24 Stunden beim Öffnen; sicheres Zusammenführen neuer kuratierter Einträge in eigene Listen ohne Überschreiben.
- **Live-Entdeckung auf Hugging Face (`DL-012`):** Auf Klick abrufbare Suche nach neuen Radiance-Modellen (`.rad` inkl. `.jinja`-Erkennung) mit Ein-Klick-Übernahme samt geprüfter Dateigröße in den Marketplace.

### Geändert
- **Versionsanzeige und Bau-Skripte:** Versions-Pille in der neuen Oberfläche gut sichtbar oben direkt unter dem InfVR-Logo, in der Einstellungs-Seitenleiste, unter *Einstellungen → Updates* und in der *Systemprüfung*; Hinweis zum Neuladen bei neuer Server-Version nach Reconnect; Bau-Revision (`INFVR_BUILD_COMMIT`) auch im `infvr-tools`-Container zuverlässig eingebettet; `tools/server-archiv.sh` prüft die Version automatisch, entfernt ältere Server-Archive in `dist/` und legt den Verweis `dist/infvr-server-x86_64-linux.tar.gz` an.

## [0.2.0] — 2026-12-19

### Neu
- **Versionsführung und Anzeige in der Oberfläche:** einheitliche Versionsprüfung und -erhöhung per `tools/version.sh`, Bau-Revision (Git-Kurz-Commit) in `system.info`, Versionsanzeige in Navigationsleiste/Kopfzeile und kopierbare Versionsangabe unter *Einstellungen → Darstellung*.
- **Template-Vergleich:** direkter Nebeneinander-Vergleich zweier beliebiger Templates (einschließlich ungespeicherter Entwürfe) mit Abgleich wiederholbarer Einzel-Abschnitte (`models[…]`), Filter „nur Unterschiede“, Suche und Seitenwechsel.
- **Modellfilter nach installierter Engine:** direkter Schalter „nur mit installierter Engine“ in *Modelle* (Katalog und Marketplace).
- **Kontext- und Ausgabelänge am Modell-Endpunkt:** `GET /v1/models` veröffentlicht `max_model_len`, `context_length`, `context_window`, `contextWindow` sowie `max_output_tokens`, `max_completion_tokens`, `max_tokens`, `maxTokens`; *Client verbinden* gibt `contextWindow` und `maxTokens` für Pi und Paperclip mit aus.
- **Radiance-Parameter-Overlay:** strukturierte Zuordnung der Radiance-Schlüssel nach Kategorien (`radiance-overlay.toml`) und vollständige Suche/Filterung in wiederholbaren `models[…]`-Abschnitten.

### Geändert
- **Qwen3.8-27B-IQ5R-Vorlagen:** zwei Fassungen ohne Qualitätsverlust (verlustfreier `bf16`-KV-Cache, `f32`-DeltaNet-Zustand, `xhigh`-Denken, `temp=1.0`, `top-p=0.95`, `top-k=20`, `reasoning-effort-map: high=xhigh`): *mehrere Agenten* (`80k`, 4 parallel) und *eine Sitzung* (`160k`, 1 Stream).
- **Systemprüfung und Container-Installation:** nicht installierte Engines und ungenutzte Varianten als eingeklappte Hinweise, Erkennung von Docker Desktop samt Schutz vor Container-Installationen in eine VM ohne GPU, direkte Abhilfe-Befehle.
- **Start- und Absturz-UX:** aussagekräftige Fehlerzeile bei Radiance-Abstürzen, direkter Weg „Template bearbeiten“ auf der Absturzkarte, „Speichern & starten“ bei geänderten Standard-Templates, kompakte Parameter-Kennwerte auf der Startseite.

## [0.1.0] — 2026-12-18

### Neu
- Erster vollständiger Stand von InfVR (Phasen 1 bis 13): Hintergrunddienst (`infvr-daemon`, `infvr-server`, `infvr-ctl`), Desktop-Hülle (Tauri), neue und bisherige Weboberfläche, Modell-Endpunkt mit automatischem Modellwechsel, Leitplanken, Stillstands- und GPU-Freigabewächter, Modellkatalog, Marketplace, Standard-Templates sowie Adapter für Radiance, vLLM, llama.cpp und Paiton.
