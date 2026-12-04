# Oberflächenentwürfe

Entwürfe für die Oberfläche von `vllm-deck`. Sie sind **Referenz, nicht maßgeblich**: Was die Oberfläche können muss, steht in `req/18-zielprodukt-engine-launcher.md`; die Entwürfe zeigen, wie es aussehen könnte.

- **Ansehen:** <https://claude.ai/artifact/V4vxpsRohy9dP7fghyzjq3> (privat; für andere erst nach Freigabe über „Teilen" erreichbar)
- **Quelldateien:** [`leinwand/`](leinwand/) — Stand vom 04.12.2026

Die Dateien in `leinwand/` sind die Quellen der Design-Leinwand (`canvas.json` als Index, je Ansicht eine `.dc.html`). Sie binden eine Laufzeit der Leinwand ein und lassen sich deshalb nicht einfach im Browser öffnen; zum Ansehen dient der Link. Als Vorlage für die Umsetzung sind sie trotzdem brauchbar: Aufbau, Abstände, Farben und Texte stehen als gewöhnliches HTML mit Inline-Stilen darin.

Alle Werte, Modellnamen und Flag-Namen in den Entwürfen sind Beispieldaten. Die Entwürfe wurden nicht gerendert geprüft.

## Gewählte Richtung

Die Reihe D kombiniert, was dem Auftraggeber an den ersten drei Richtungen gefiel: Preset-Leiste und Editor-Stil aus A, Dashboard mit Telemetrie und Smoke-Test aus C.

| Ansicht | Datei | Zeigt | Requirements |
|---|---|---|---|
| D1 · Dashboard | `Dashboard.dc.html` | Zustand des laufenden Servers, GPU-Telemetrie mit Schätzung daneben, Terminal, Smoke-Test, aktive Parameter | PROC-003, PROC-009, PROC-011, RES-003, RES-004, TERM-001 bis TERM-003, SMK-001 |
| D2 · Parameter-Editor | `Editor.dc.html` | Suche, Filter, Kategorien, typgerechte Bedienelemente, Befehlsvorschau, VRAM-Schätzung mit Bestandteilen, Hinweis auf noch nicht aktive Änderungen | FLAG-001 bis FLAG-006, FLAG-012, FLAG-013, CMD-001 bis CMD-004, PROC-006, RES-004, ENG-007 |
| D3 · Engines | `Engines.dc.html` | Installationen mit Herkunft und Schema-Quelle, Suche nach neuen Parametern, Bezug von Radiance, Voraussetzungsprüfung mit Hinweisen | ENG-006, ENG-007, ENG-008, ENG-014, ENG-015, ENG-016 |
| D4 · Einstellungen | `Einstellungen.dc.html` | Grenzen für Verlauf und Protokolle in Zeilen und Sitzungen, Frist bis zum Zwangsbeenden, Token, Speicherorte | RES-006, RES-001, PROC-002, TERM-005, MDL-002, DIST-005 |
| D5 · Rezept-Editor | `Rezept.dc.html` | Voraussetzungen und Schritte eines Rezepts bearbeiten, Vorschau der tatsächlichen Befehle, Zurücksetzen auf die Vorlage | ENG-017 |
| D6 · Engine-Bezug läuft | `Bezug.dc.html` | Schritte mit Fortschritt, Ausgabe, Abbrechen | ENG-014 |
| D7 · Schließen bei laufendem Server | `Schliessen.dc.html` | Warnung mit „weiterlaufen lassen", „beenden", „abbrechen" | PROC-013 |

Gemeinsamer Rahmen von D1 bis D6: Preset-Leiste links (Presets je Modell, laufendes Preset markiert), Reiter Dashboard / Parameter / Engines / Einstellungen oben.

Gestaltung: dunkler Grund (`#101418`), Flächen `#161B21`, Text `#E4E8EC`, gedämpfter Text `#A3ADB8`. Blau (`#7CC4F4`) für Bedienung und aktive Auswahl, Bernstein (`#F2A33A`, Text `#FFD79A`) für geänderte Werte und Warnungen, Grün und Rot nur für Zustände. Schriften: Inter für die Oberfläche, Space Grotesk für Überschriften, JetBrains Mono für Flags, Befehle und Ausgabe.

## Verworfene bzw. aufgegangene Richtungen

| Ansicht | Datei | Idee | Verbleib |
|---|---|---|---|
| A · Drei Spalten | `Main.dc.html` | Presets, vollständige Parameterliste und Befehl/Terminal nebeneinander | Preset-Leiste und Editor in D übernommen |
| B · Befehl im Mittelpunkt | `Befehl.dc.html` | Befehl groß und direkt editierbar, Flags als Bausteine, nur gesetzte Parameter sichtbar | nicht übernommen; die Darstellung unbekannter Argumente bleibt eine Option für FLAG-008 und FLAG-010 |
| C · Cockpit | `Cockpit.dc.html` | Zustand, Telemetrie, Terminal und Smoke-Test im Mittelpunkt | Dashboard in D übernommen |

## Offen

Noch nicht entworfen:

- Hinweis beim Laden eines Presets, das nicht mehr zum Schema passt (FLAG-009)
- Bearbeiten des Befehls mit Abgleich in beide Richtungen (FLAG-010)
- Auswahl aus dem lokalen Modell-Cache (MDL-001)
- Editor für eine Engine mit Konfigurationsdatei und wiederholbaren Abschnitten, also Radiance (ENG-012, ENG-013)
- Registrieren einer vorhandenen Installation (ENG-006)

In D4 enthalten, aber nicht in den Requirements:

- „Experten-Flags immer einblenden" als eigene Einstellung
- „Alle auf Standard zurücksetzen"

Vor der Umsetzung entweder in `req/18` nachtragen oder aus dem Entwurf streichen.

Nicht belegt: Im Rezept (D5) stammen die Build-Befehle aus der Radiance-Anleitung; der Schritt `cmake --build build` und die Platzhalternamen sind ergänzt.
