# InfVR v1.13 — Neue Oberfläche

- **Stand:** 17.12.2026, Entwurf, am 17.12.2026 beauftragt
- **Requirements:** UI-011, UI-012, UI-013
- **Entscheidungen:** E-042 (zwei Oberflächen mit Umschalter), E-043 (Bedienkonzept, vorgeschlagen)
- **Gilt neben:** Spec v1.7 (Stil) und v1.12 §3 und §5 (Startseite, Begriffe); für die neue Oberfläche gehen die Abschnitte 4 und 5 vor.

## 1 — Anlass

Der Auftraggeber findet die Oberfläche zusammengewürfelt und hat ein Beispielbild beigelegt: dunkle Symbolleiste, warmgrauer Grund, große runde Karten, eine Karte im Verlauf Koralle–Pink. Bestandsaufnahme am laufenden System:

| Befund | Wo |
|---|---|
| bis zu neun gleichwertige Kacheln, Bildlauf nötig | Start |
| Zustand des Servers an drei Stellen | Kopfzeile, Endpunkt, Kachel „Server“ |
| Schalter des Endpunkts, fester Name und Sperre verteilt | Start, „Letzte Wechsel“, Einstellungen |
| drei bis vier gleich laute Schaltflächen je Zeile | Modellnamen, Engines, Modelle |
| ungespeicherter Entwurf geht beim Wechsel des Reiters ohne Hinweis verloren | Templates |
| keine Gliederung bei über 200 Parametern | Templates |
| sechs Filter immer sichtbar, sieben Spalten | Modelle |
| eine lange Spalte; neun Einstellungen des Dienstes fehlen | Einstellungen |

## 2 — Recherche

Gelesen am 17.12.2026 über die Suche; übernommen ist jeweils nur der genannte Grundsatz.

| Quelle | Übernommen |
|---|---|
| Nielsen Norman Group, „Progressive Disclosure“ (nngroup.com/articles/progressive-disclosure) | Seltene Aktionen auf eine zweite Ebene: Menü „…“, aufklappbare Einzelheiten |
| Material Design, „Navigation rail“ (m2.material.io/components/navigation-rail) | Seitenleiste mit drei bis sieben Zielen, Symbol und kurze Beschriftung; auf schmalen Geräten die untere Leiste statt der seitlichen |
| Visual Studio Code, „Settings“ (code.visualstudio.com/docs/configure/settings) | Suche, Filter „geändert“, Gliederung links, Markierung am geänderten Wert |
| Shopify „Save bar“, Grafana „Save“ | Leiste bei ungespeicherten Änderungen mit Speichern und Verwerfen, Frage vor dem Verlassen |
| llama-swap (github.com/mostlygeek/llama-swap) | Modelle mit Zustand und Handschaltung, Verlauf und Ausgabe als eigene Orte |
| LM Studio 0.3.5 (lmstudio.ai/blog/lmstudio-v0.3.5) | Laden bei Anfrage als Normalfall, Presets je Modell |

## 3 — Grundgedanke

Höchstens ein Modell ist geladen, also gibt es genau einen Steckplatz. Alles andere ordnet sich danach: was steckt (Start, Server), was stecken kann (Templates), woraus es besteht (Modelle, Engines). Der Verlauf markiert nur den belegten Steckplatz (E-043).

## 4 — Aufbau

```
┌──────┬──────────────────────────────────────────────────────────┐
│ Marke│ Titel    [Adresse ⧉ ▾]        [Suche Strg+K] [Einrichten] 🔔│
│ Start├──────────────────────────────────────────────────────────┤
│Server│                                                          │
│Templ.│                 Inhalt der Ansicht                       │
│Modell│                                                          │
│Engine│                                                          │
│ Einst│                                                          │
│(Steck│                                                          │
│platz)│                                                          │
└──────┴──────────────────────────────────────────────────────────┘
```

**Rahmen.** Leiste mit fünf Zielen, Einstellungen abgesetzt, unten der Steckplatz: Name und Zustand des geladenen Templates, Klick führt zu „Server“. Unter 760 px Breite wird die Leiste zur unteren Leiste. Die Kopfzeile trägt Titel, Adresse des Modell-Endpunkts (kopieren; Menü: ein- und ausschalten, Client verbinden, Einstellungen), Suche, „Modell einrichten“ und die Glocke mit den Meldungen. Fehler erscheinen als Einblendung.

**Suche (Strg+K).** Findet Ansichten, Templates, Modelle, Engines und Abschnitte der Einstellungen. Eingabetaste öffnet, für Templates gibt es zusätzlich „Starten“.

**Start.** Große Karte „Geladen“ mit Modellname, Durchsatz als Linie seit dem Öffnen, Laufzeit und Aktionen; ist der Steckplatz leer, sagt sie, was als Nächstes zu tun ist. Daneben GPU-Speicher als Ring, Anfragen und Auslastung. Darunter die Reiter „Modellnamen“ und „Letzte Wechsel“. Je Zeile eine Hauptaktion; Bearbeiten und „Ziel von `local-default`“ im Menü. Ist der Endpunkt aus, steht das über den Modellnamen, mit „Einschalten“.

**Server.** Kopf mit Zustand, Adresse, Startzeit und Aktionen. Links das Terminal in voller Höhe, rechts „Testen“, „Parameter“, „Ereignisse“.

**Templates.** Links Liste mit Suche, rechts der Editor mit den Reitern „Grundlagen“, „Parameter“, „Befehl“. „Parameter“ hat eine Gliederung nach Gruppen mit Zahl der geänderten Werte, eine Suche und die Filter „nur geänderte“ und „alle“. Bei ungespeicherten Änderungen steht unten eine Leiste mit „Verwerfen“ und „Speichern“; der Entwurf überlebt den Wechsel der Ansicht. Standard-Templates (CMD-010) stehen getrennt und haben statt „Speichern“ nur „Speichern unter …“.

**Modelle.** Reiter „Auf diesem Rechner“ und „Marketplace“ (UI-010/AK3). Eine Suche, ein Knopf „Filter“. Einzelheiten rechts, Hauptaktion „Template anlegen“.

**Engines.** Reiter „Installiert“ und „Hinzufügen“. Je Installation eine Karte mit Name, Version, Zustand; Aktionen im Menü.

**Einstellungen.** Gliederung links: Darstellung, Modell-Endpunkt, Ordner, Zugangsdaten, Verlauf und Protokolle, Wächter, Updates, Systemprüfung. Sichtbar ist ein Abschnitt. Alle Einstellungen des Dienstes, die den Benutzer betreffen, sind erreichbar, auch die bisher fehlenden (fester Name, Stillstandswächter, Freigabe des GPU-Speichers, Reserve für Downloads).

**Assistent.** Dieselben vier Schritte (START-003) als eigene Seite mit Fortschritt links.

## 5 — Gestaltung

Manrope für alle Texte, JetBrains Mono für Befehle, Pfade und Modellnamen. Farbdefinition in `frontend/src/ui.css`, getrennt nach Hell und Dunkel.

| Rolle | Hell | Dunkel |
|---|---|---|
| Grund | warmes Grau | Nachtblau, fast schwarz |
| Karte | helles Warmweiß | eine Stufe heller als der Grund |
| Leiste | Nachtblau | dunkler als der Grund |
| Verlauf (geladen) | Koralle nach Pink, dunkle Schrift | ebenso |
| Hauptaktion | Nachtblau gefüllt | Warmweiß gefüllt |
| geändert, lädt | Gelb mit Text oder Symbol | ebenso |

Formen: Karten 28 px, innere Flächen 16 px, Schaltflächen und Reiter als Pillen. Schatten haben nur Dialoge, Menüs und Einblendungen. Bedienelemente sind mindestens 40 px hoch. Schaubilder zeigen nur gemessene Werte; ohne Messwert steht „nicht verfügbar“.

## 6 — Umschalter

Einstellung `interface` mit `new` (Vorgabe) und `classic`, beim Dienst gespeichert. Das Attribut `data-ui` am Wurzelelement steht fest, bevor die Seite zeichnet (`public/theme-init.js`). Alle Regeln der neuen Gestaltung hängen an `data-ui="new"`; die bisherige Oberfläche bleibt dadurch unverändert.

## 7 — Abnahme

Automatisch: Tests zu UI-011 bis UI-013, Kontraste beider Farbdefinitionen, `tools/erster-start.py` und `tools/bildschirmfotos.py` gegen die neue Oberfläche. Durch den Auftraggeber: Bildschirmfotos beider Schemata (UI-013/AK6) und die Entscheidung, wann die bisherige Oberfläche wegfällt.

## 8 — Wo die bisherigen Funktionen stehen (UI-012/AK10)

| Bisherige Ansicht | Funktion | Neuer Ort |
|---|---|---|
| Start | Zustand, Stopp, Neustart, Testen | Start, Karte „Geladen“ (Neustart im Menü); Server, Kopf |
| Start | Modellnamen, Starten, Ziel von `local-default` | Start, Reiter „Modellnamen“; Ziel im Menü der Zeile |
| Start | Modell halten, Letzte Wechsel, laufende und wartende Anfragen | Start, über der Liste; Reiter „Letzte Wechsel“; Karte „Anfragen“ |
| Start | Adresse ein- und ausschalten, Client verbinden | Kopfzeile jeder Ansicht, Menü der Adresse; Karte „Anfragen“ |
| Start | GPU-Werte je Karte | Start, „GPU-Speicher“ (Auswahl bei mehreren) und „Auslastung“ |
| Start | Terminalausgabe, Testanfrage, aktive Parameter, Leitplanken und Wächter | Server: links die Ausgabe, rechts „Testen“, „Parameter“, „Ereignisse“ |
| Templates | Liste, Suche, Neues Template, Standard-Templates | Templates, links |
| Templates | Name, Engine, Modell, Modellnamen, Leitplanken, Schätzung des GPU-Speichers | Templates, Reiter „Grundlagen“ |
| Templates | Parameter, Umgebungsvariablen, freie Argumente, Parameter neu einlesen | Templates, Reiter „Parameter“ |
| Templates | Befehl, Konfigurationsdatei bearbeiten, Ausfuhr | Templates, Reiter „Befehl“ |
| Templates | Starten, Speichern unter, Löschen, Abweichungen vom Schema | Templates, Kopf des Editors und sein Menü; Abweichungen darunter |
| Modelle | Katalog, Suche, Filter, Sortierung, Orte, ausgeblendete Einträge | Modelle, Reiter „Auf diesem Rechner“; Orte und Ausgeblendetes im Menü |
| Modelle | Angaben aus den Dateien, eigene Angaben, Template anlegen, Pfad neu zuweisen, Entfernen | Modelle, Einzelheiten rechts; Seltenes im Menü |
| Modelle | Marketplace, Downloads | Modelle, Reiter „Marketplace“ |
| Engines | Installationen, Version, Voraussetzungen prüfen, bestimmte Version, Vorversion, Entfernen | Engines, Reiter „Installiert“; Aktionen im Menü der Karte |
| Engines | Installieren, vorhandene Engine eintragen, Rezepte bearbeiten | Engines, Reiter „Hinzufügen“ |
| Engines | Updates suchen und einspielen, Zustimmung zur Suche | Engines, über der Liste und in der Karte; Einstellungen, „Updates“ |
| Einstellungen | Farbschema, Oberfläche, Eintrag im Anwendungsmenü, Assistent beim Öffnen | Einstellungen, „Darstellung“; Hell und Dunkel auch in der Kopfzeile |
| Einstellungen | Modell-Endpunkt | Einstellungen, „Modell-Endpunkt“ |
| Einstellungen | Ordner, Geheimnisse, Zeilen im Verlauf, Protokolle | Einstellungen, „Ordner“, „Zugangsdaten“, „Verlauf und Protokolle“ |
| Einstellungen | Systemprüfung | Einstellungen, „Systemprüfung“ |
| Einrichtungsassistent | Engine, Modell, Template, Verbinden | „Modell einrichten“ in der Kopfzeile; beim ersten Start von selbst |
| Meldungen | Hinweise des Dienstes, Updates, Fehler | Glocke in der Kopfzeile; Fehler als Einblendung |

Dass nichts fehlt, prüft `frontend/src/ui/reach.test.ts`: Jeder Aufruf des Dienstes und jede Aktion am gemeinsamen Speicher, die die bisherige Oberfläche auslöst, kommt auch in der neuen vor.
