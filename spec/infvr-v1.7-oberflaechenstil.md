# InfVR — Spec v1.7: Oberflächenstil mit hellem und dunklem Modus

**Stand:** 09.12.2026 · **Status:** Entwurf, vom Auftraggeber noch nicht abgenommen · **Phase:** 8
**Requirements:** UI-001 bis UI-005 in [`req/18`](../req/18-zielprodukt-engine-launcher.md) · **Entwurf:** E1 in [`design/leinwand/BentoDashboard.dc.html`](../design/leinwand/BentoDashboard.dc.html), anzusehen über den Link in [`design/README.md`](../design/README.md)

Bei Widerspruch gilt `req/18`. Der Entwurf zeigt, wie es aussehen soll; die Maße und Farbwerte dieser Spec gehen ihm vor, wo beide abweichen.

## 1. Was sich ändert und was nicht

Die Oberfläche bekommt ein neues Aussehen und lässt sich zwischen hell und dunkel umschalten. Der Auftraggeber hat den Stil am Entwurf E1 gewählt: Inhalte liegen als Kacheln in einem Raster, Anzeigen sind flach, und nur was sich bedienen lässt, hat Tiefe.

| Ändert sich | Bleibt |
|---|---|
| Farben, Schriften, Radien, Schatten aller Ansichten und Dialoge | jede Funktion und jeder Inhalt der Ansichten |
| Aufbau des Dashboards (Kacheln im Raster) | Aufteilung in Preset-Leiste und die Reiter Dashboard, Parameter, Modelle, Engines, Einstellungen |
| Rahmen: Reiter als schwebende Leiste, Preset-Leiste als Kachel | Texte, Bezeichnungen, Reihenfolge der Bedienschritte |
| eine neue Einstellung „Erscheinungsbild" | Schnittstelle zum Dienst, bis auf diese eine Einstellung |

Der Entwurf zeigt Beispieldaten und einzelne Bedienelemente, die es im Produkt erst mit Phase 7 gibt („Modell halten", Kachel „Modell-Endpunkt"). Gebaut wird eine Kachel nur für eine Funktion, die im Produkt vorhanden ist; diese Spec fügt keine Funktion hinzu.

## 2. Die Grundregel: drei Ebenen

| Ebene | Was | Darstellung |
|---|---|---|
| 0 Grund | Fensterhintergrund | einfarbig, `--bg` |
| 1 Kachel | Kacheln, Preset-Leiste, Tabellen, Listen, alle Anzeigen darin | flach: Fläche `--surface`, Haarlinie `--line`, Radius 24 px, **kein Schatten, kein Verlauf** |
| 2 Bedienelement | alles, was sich anklicken, umschalten oder ausfüllen lässt | erhaben oder eingelassen, siehe §4 |
| schwebend | Leiste der Reiter, Dialoge, aufgeklappte Menüs | weicher Schlagschatten und Lichtkante; die Leiste halbdurchsichtig mit Unschärfe, Dialoge und Menüs deckend (`--surface`) |

Daraus folgt für jedes Element genau eine Frage: **Lässt es sich bedienen?**

- **Ja:** Es bekommt die Darstellung eines Bedienelements. Auch Links, die wie Schaltflächen wirken („Im Editor öffnen"), und wählbare Listeneinträge (Presets, Zeilen im Modellkatalog, sofern anklickbar).
- **Nein:** Es ist Text auf der Kachel. Messwerte, Adressen, Laufzeiten, aktive Parameter und Schätzungen stehen als Beschriftung und Wert untereinander oder nebeneinander, getrennt durch Abstand oder eine Haarlinie. Sie stehen nie in einer eingelassenen oder erhabenen Fläche, weil eine solche Fläche wie ein Eingabefeld oder eine Schaltfläche aussieht.

Ausgaben, die der Benutzer als Block liest (Terminal, Antwort des Smoke-Tests, Befehlsvorschau), stehen in einer getönten Fläche ohne Rand und ohne Schatten (`--surface-2`, das Terminal `--well`). So unterscheiden sie sich vom weißen, gerahmten Eingabefeld.

## 3. Farben, Schrift, Maße

Alle Werte stehen als CSS-Variablen an einer Stelle (`frontend/src/app.css`), einmal je Schema. Die vorhandenen Namen bleiben, wo die Bedeutung gleich ist; neue kommen hinzu. Ansichten verwenden nur Variablen und nie feste Farbwerte (UI-001 AK6).

### 3.1 Flächen und Text

| Variable | Bedeutung | Hell | Dunkel |
|---|---|---|---|
| `--bg` | Grund | `#E8ECF1` | `#14181D` |
| `--surface` | Kachel | `#F7F9FB` | `#1B2027` |
| `--surface-2` | getönte Fläche für Ausgaben | `#EDF0F4` | `#151A20` |
| `--line` | Haarlinie um Kacheln, Trennlinien | `rgba(23,37,58,0.10)` | `rgba(255,255,255,0.08)` |
| `--text` | Text | `#1E2935` | `#E6EAEF` |
| `--muted` | Beschriftungen, Nebentext | `#4F5D6E` | `#A9B4C0` |
| `--well` | Grund des Terminals | `#1C232C` | `#0E1115` |
| `--well-text` | Text im Terminal | `#D5DCE4` | `#C9D1DA` |
| `--term-ok`, `--term-warn` | hervorgehobene Zeilen im Terminal | `#8BE3B0`, `#F5C27A` | wie hell |
| `--term-red`, `--term-blue`, `--term-magenta`, `--term-cyan`, `--term-dim` | übrige ANSI-Farben der Engine-Ausgabe | `#F58F89`, `#9CD3F7`, `#D9A6F5`, `#7FDADA`, `#9AA5B1` | wie hell |
| `--term-hit` | Fundstelle der Suche im Terminal (über `--well`) | `rgba(245,194,122,0.14)` | wie hell |

Das Terminal bleibt in beiden Schemata hell auf dunklem Grund. Die ANSI-Farben sind am 09.12.2026 bei der Umsetzung ergänzt worden, weil das Terminal sie heute schon zeigt.

### 3.2 Bedeutungsfarben

Je Bedeutung gibt es eine Füllfarbe (Balken, Punkte, Flächen) und eine Textfarbe. Die Füllfarbe ist als Textfarbe nicht zulässig, weil sie im hellen Schema zu schwach ist.

| Variable | Bedeutung | Hell | Dunkel |
|---|---|---|---|
| `--blue` | Akzent: Füllung, Balken | `#2563A8` | `#7CC4F4` |
| `--blue-text` | Akzent als Text, Links | `#1F5A9C` | `#9CD3F7` |
| `--blue-tint` | getönte Fläche hinter einem Symbol | `#DCE7F4` | `#1E3244` |
| `--amber` | Warnung, geändert: Füllung | `#AA6500` | `#F2A33A` |
| `--amber-text` | Warnung, geändert: Text | `#8A5300` | `#FFD79A` |
| `--on-amber` | Text auf `--amber` (Zähler am Reiter) | `#FFFFFF` | `#1A1206` |
| `--green` | läuft, bereit: Punkt, Füllung | `#1E8A50` | `#5CC98B` |
| `--green-text` | läuft, bereit: Text | `#17693C` | `#8BE3B0` |
| `--red` | Fehler: Punkt, Füllung | `#B83A35` | `#F0706A` |
| `--red-text` | Fehler: Text | `#A8322C` | `#F58F89` |
| `--meter-track` | Spur von Balken- und Ringanzeigen | `#DDE3EA` | `#2A313A` |
| `--focus` | Fokusrahmen | `#1F5A9C` | `#7CC4F4` |

Das heutige `--red` und `--green` wird an mehreren Stellen als Textfarbe benutzt; diese Stellen wechseln auf `--red-text` und `--green-text`.

### 3.3 Bedienelemente

| Variable | Bedeutung | Hell | Dunkel |
|---|---|---|---|
| `--control-bg` | Schaltfläche, Auswahlliste, Reiter (gewählt), wählbarer Eintrag | `linear-gradient(180deg,#FFFFFF,#EEF2F6)` | `linear-gradient(180deg,#363E49,#2A313A)` |
| `--control-border` | Rand dazu | `rgba(23,37,58,0.18)` | `rgba(0,0,0,0.60)` |
| `--control-shadow` | Lichtkante und Schatten | `inset 0 1px 0 #FFFFFF, 0 1px 1px rgba(23,37,58,0.10), 0 4px 10px rgba(23,37,58,0.12)` | `inset 0 1px 0 rgba(255,255,255,0.10), 0 1px 1px rgba(0,0,0,0.45), 0 4px 10px rgba(0,0,0,0.40)` |
| `--primary-bg` | Hauptaktion (Starten, Senden, Speichern) | `linear-gradient(180deg,#3474BE,#1F5A9C)` | `linear-gradient(180deg,#93D0F7,#6CB6EA)` |
| `--primary-border`, `--on-primary` | Rand und Text dazu | `#184C85`, `#FFFFFF` | `#3F8FC6`, `#06202E` |
| `--danger-bg` | zerstörende Aktion (Stopp, Löschen) | `linear-gradient(180deg,#C9473F,#A8322C)` | `linear-gradient(180deg,#F58F89,#E8665F)` |
| `--danger-border`, `--on-danger` | Rand und Text dazu | `#8C2924`, `#FFFFFF` | `#B8443E`, `#1A0B0A` |
| `--field-bg` | Eingabefeld | `#FFFFFF` | `#0F1216` |
| `--field-border` | Rand des Eingabefelds | `#7F8B99` | `#6F7A87` |
| `--field-shadow` | Innenschatten des Eingabefelds | `inset 0 1px 2px rgba(23,37,58,0.12)` | `inset 0 1px 3px rgba(0,0,0,0.60)` |
| `--track-off` | Spur eines ausgeschalteten Schalters | `linear-gradient(180deg,#74808D,#7F8B99)` | `linear-gradient(180deg,#1A1F25,#232931)` |
| `--track-off-border` | Rand dazu | `#6B7683` | `#6F7A87` |
| `--track-on` | Spur eines eingeschalteten Schalters | `linear-gradient(180deg,#1F5A9C,#3474BE)` | `linear-gradient(180deg,#2A6FA6,#2F78B0)` |
| `--track-on-border` | Rand dazu | `#184C85` | `#5FA5D6` |
| `--knob-bg` | Knopf des Schalters | `linear-gradient(180deg,#FFFFFF,#F1F4F7)` | `linear-gradient(180deg,#F1F4F7,#D5DCE4)` |
| `--selected-bg` | gewählter Eintrag (eingedrückt) | `linear-gradient(180deg,#D6E5F6,#E4EEF9)` | `linear-gradient(180deg,#1C3245,#233B50)` |
| `--selected-border`, `--selected-text` | Rand und Text dazu | `#7FA8D8`, `#174A82` | `#3F7FAE`, `#CDEAFB` |
| `--selected-shadow` | Innenschatten dazu | `inset 0 1px 3px rgba(31,90,156,0.20)` | `inset 0 1px 3px rgba(0,0,0,0.45)` |
| `--float-bg` | schwebende Fläche | `rgba(255,255,255,0.72)` | `rgba(40,46,55,0.78)` |
| `--float-border` | Rand dazu | `rgba(255,255,255,0.95)` | `rgba(255,255,255,0.08)` |
| `--float-shadow` | Schlagschatten dazu | `0 0 0 1px rgba(23,37,58,0.06), 0 8px 24px rgba(23,37,58,0.14)` | `0 0 0 1px rgba(0,0,0,0.40), 0 8px 24px rgba(0,0,0,0.45)` |
| `--primary-shadow`, `--danger-shadow` | Lichtkante und Schatten der Haupt- und der zerstörenden Aktion | `inset 0 1px 0 rgba(255,255,255,0.25), 0 1px 1px rgba(23,37,58,0.15), 0 4px 10px rgba(23,37,58,0.22)`; zerstörend mit Lichtkante `0.22` | `inset 0 1px 0 rgba(255,255,255,0.40), 0 1px 1px rgba(0,0,0,0.45), 0 4px 10px rgba(0,0,0,0.40)`; zerstörend mit Lichtkante `0.35` |
| `--track-shadow` | Innenschatten der Schalterspur | `inset 0 1px 3px rgba(23,37,58,0.28)` | `inset 0 1px 3px rgba(0,0,0,0.70)` |
| `--knob-border`, `--knob-shadow` | Rand und Schatten des Knopfs | `rgba(23,37,58,0.18)`, `0 1px 2px rgba(23,37,58,0.25), 0 2px 5px rgba(23,37,58,0.15)` | `rgba(0,0,0,0.45)`, `0 1px 2px rgba(0,0,0,0.50), 0 2px 5px rgba(0,0,0,0.35)` |
| `--ok-halo` | Hof um den Zustandspunkt „läuft" | `rgba(30,138,80,0.18)` | `rgba(92,201,139,0.20)` |
| `--scrim` | abgedunkelter Grund hinter Dialogen | `rgba(23,37,58,0.32)` | `rgba(0,0,0,0.55)` |

Die Zeilen ab `--primary-shadow` stammen aus dem Entwurf E1 (Stufe „mittel") und sind bei der Umsetzung am 09.12.2026 ergänzt worden; die Spec nannte sie nicht.

Die Leiste der Reiter bekommt `backdrop-filter: blur(20px)`. Unterstützt die Web-Ansicht das nicht, ist ihre Fläche `--surface` (UI-005 AK2). Dialoge und Menüs sind deckend: WebKitGTK meldet die Unschärfe als unterstützt, zeichnet sie aber ohne beschleunigte Komposition nicht (belegt unter Xvfb, §5.3); ein halbdurchsichtiger Dialog ließe dann den Text dahinter scharf durchscheinen. Hinter der Leiste liegt nie Inhalt, dort kostet ein Ausfall keine Lesbarkeit.

### 3.4 Nachgerechnete Kontraste

Am 09.12.2026 für die Werte oben berechnet (Verfahren nach WCAG 2.x). Die Zahlen sind das jeweils schwächste Paar der Gruppe.

| Gruppe | Hell | Dunkel | Soll |
|---|---|---|---|
| `--text` auf Grund, Kachel, Schaltfläche | 12,4 | 9,0 | 4,5 |
| `--muted` auf Grund, Kachel, Ausgabe, Schaltfläche, gewähltem Eintrag | 5,3 | 5,1 | 4,5 |
| `--blue-text`, `--selected-text` auf ihrem Untergrund | 5,9 | 6,7 | 4,5 |
| `--green-text`, `--amber-text`, `--red-text` auf Kachel | 6,0 | 7,2 | 4,5 |
| Text auf Hauptaktion und zerstörender Aktion | 4,7 | 5,9 | 4,5 |
| Text auf `--amber` (Zähler am Reiter) | 4,6 | 8,9 | 4,5 |
| Text im Terminal, auch hervorgehobene Zeilen, ANSI-Farben und Fundstellen | 4,6 | 5,7 | 4,5 |
| Rand des Eingabefelds gegen Kachel und Feld | 3,3 | 3,8 | 3 |
| Füllung gegen Spur bei Balken und Ring | 3,3 | 6,3 | 3 |
| Knopf des Schalters gegen Spur, an und aus | 3,1 | 3,4 | 3 |
| Statuspunkt gegen seinen Untergrund | 3,4 | 5,2 | 3 |
| Fokusrahmen gegen Grund, Kachel und Schaltfläche | 5,9 | 5,7 | 3 |

**Korrektur bei der Umsetzung (09.12.2026):** Das Paar „Text auf `--amber`" stand nicht in der Tabelle und erreichte mit dem ursprünglichen Wert `#B26A00` im hellen Schema nur 4,2. `--amber` hell ist deshalb `#AA6500`; die Füllung gegen die Spur steigt dabei von 3,3 auf 3,6, die übrigen Werte der Tabelle bleiben. Die Zeile zum Terminal nennt seither das schwächste Paar einschließlich der ANSI-Farben.

Der Rand gewöhnlicher Schaltflächen liegt unter 3 zu 1 (hell rund 1,4). Das ist beabsichtigt: Eine Schaltfläche ist an ihrer Beschriftung und ihrem Schatten zu erkennen, und ihr Text erfüllt 4,5 zu 1. Eingabefelder und Schalter haben kein solches zweites Merkmal und tragen deshalb den kräftigen Rand.

UI-004 AK1 und AK2 verlangen, dass ein Test diese Rechnung bei jedem Lauf wiederholt. Er liest die Werte aus der Farbdefinition und prüft die Paare dieser Tabelle; ein neuer Farbwert ohne geprüftes Paar lässt ihn scheitern.

### 3.5 Schrift

| Verwendung | Schrift | Größe und Stärke |
|---|---|---|
| Oberfläche | Inter | 14 px, 400; Beschriftungen 13 px und 12 px; Schaltflächen 600 |
| Überschriften der Kacheln | Manrope | 17 px, 800 |
| große Werte | Manrope | Zustand 46 px, Messwerte 28 bis 34 px, 800 |
| Flags, Befehle, Adressen, Ausgabe | JetBrains Mono | 13 px, im Terminal 12,5 px bei Zeilenhöhe 1,75 |

Die drei Schriften liegen dem Paket als Dateien bei (nur der lateinische Zeichensatz), samt Lizenztext. Aus dem Netz wird nichts geladen (UI-005 AK1); der Entwurf lädt sie nur deshalb von dort, weil er auf der Entwurfsleinwand läuft. Fehlt eine Datei, greift der Schriftstapel des Systems. **Nicht belegt:** Die Lizenzen der drei Schriften sind vor dem Beilegen an der jeweiligen Quelle zu prüfen. Lässt sich eine nicht beilegen, bleibt es für sie beim Schriftstapel, und das steht im Bericht.

### 3.6 Maße

| Größe | Wert |
|---|---|
| Radius Kachel | 24 px |
| Radius Schaltfläche, Auswahlliste, Eintrag | 14 px; Feld 12 px; schwebende Leiste 22 px |
| Abstand zwischen Kacheln, Rand des Fensters | 24 px |
| Innenabstand der Kachel | 22 px |
| Höhe eines Bedienelements | 44 px auf Dashboard und in Dialogen, mindestens 40 px in dichten Listen wie dem Parameter-Editor |
| Schalter | Spur 50 × 30 px, Knopf 24 px |
| Fokusrahmen | 2 px `--focus`, 3 px Abstand |

## 4. Bedienelemente und ihre Zustände

| Element | Ruhe | Zeiger darüber | Gedrückt | Gewählt oder an | Deaktiviert |
|---|---|---|---|---|---|
| Schaltfläche, Auswahlliste | `--control-bg`, Rand, `--control-shadow` | 4 % heller | 1 px nach unten, 3 % dunkler | — | flach: `--surface-2`, Rand `--line`, kein Schatten, Text `--muted` |
| Hauptaktion, zerstörende Aktion | `--primary-bg` oder `--danger-bg` mit Rand und Schatten | wie oben | wie oben | — | wie oben |
| wählbarer Eintrag (Preset, Reiter) | wie Schaltfläche; nicht gewählte Reiter sind Text auf der schwebenden Leiste | wie oben | wie oben | `--selected-bg`, `--selected-border`, `--selected-shadow`, Text `--selected-text`; der gewählte Reiter ist erhaben mit Text `--blue-text` | — |
| Eingabefeld, Textfeld | `--field-bg`, `--field-border`, `--field-shadow` | Rand `--text` | — | — | Fläche `--surface-2`, Text `--muted` |
| Schalter | Spur `--track-off`, Knopf links | 4 % heller | — | Spur `--track-on`, Knopf rechts | Spur `--meter-track`, Knopf flach |

Für alle gilt:

- Der Fokus ist ein Rahmen nach §3.6 und nie nur ein Farbwechsel des Rands (UI-004 AK3).
- Echte Elemente: `<button>`, `<a href>`, `<input>` mit `<label>`, `<select>`. Ein Schalter ist ein `<button role="switch" aria-checked>` oder ein `<input type="checkbox">`, das als Schalter gezeichnet wird, jeweils mit sichtbarer Beschriftung. So lassen sich die heutigen Ankreuzfelder umgestalten, ohne ihr Verhalten oder ihre Rolle für Hilfstechnik zu ändern (Ergänzung bei der Umsetzung, 09.12.2026). Gewählte Einträge tragen `aria-pressed`, `aria-current` oder `aria-selected` (UI-002 AK5).
- Übergänge dauern höchstens 150 ms und entfallen bei `prefers-reduced-motion: reduce` (UI-004 AK6).
- Die Stile liegen als wenige Klassen oder Elementregeln in `app.css` (erhaben, Hauptaktion, zerstörend, eingelassen, gewählt, schwebend). Ansichten setzen sie ein und definieren Tiefe nicht selbst. Das macht UI-002 AK3 prüfbar: Ein Test sucht in jeder Ansicht nach Elementen mit diesen Stilen und verlangt, dass jedes davon bedienbar ist.

## 5. Helles und dunkles Schema umschalten

### 5.1 Einstellung

Eine neue Einstellung des Dienstes neben den vorhandenen (`crates/core/src/app_settings.rs`):

| Schlüssel | Werte | Vorgabe |
|---|---|---|
| `appearance` | `system`, `light`, `dark` | `system` |

Sie liegt beim Dienst und nicht nur im Browser, damit Desktop-App und Oberfläche im Browser dasselbe zeigen (UI-001 AK4). Der Typ bekommt wie die übrigen die Ableitung für die Schnittstellentypen. In der Ansicht Einstellungen steht sie als „Erscheinungsbild" mit drei wählbaren Einträgen an erster Stelle.

### 5.2 Anwenden

1. Das wirksame Schema steht als Attribut `data-theme="light"` oder `data-theme="dark"` am Wurzelelement. Die Farbdefinition hat je Schema einen Block; `color-scheme` ist dort mitgesetzt, damit Auswahllisten und Bildlaufleisten folgen (UI-001 AK7).
2. Bei `system` bestimmt `prefers-color-scheme` das Schema. Die Oberfläche hört auf Änderungen dieser Abfrage und wechselt ohne Neuladen (UI-001 AK2).
3. Ein Wechsel setzt nur das Attribut. Keine Ansicht wird neu aufgebaut, der Zustand bleibt (UI-001 AK3).
4. Gegen das Aufblitzen (UI-001 AK5): Die Oberfläche merkt sich das zuletzt wirksame Schema und die Wahl zusätzlich im Speicher der Web-Ansicht (`localStorage`). Ein kleines Skript, das vor dem Laden der Anwendung läuft, setzt daraus das Attribut. Es ist eine eigene Datei und kein Skript im Seitenquelltext, damit es mit der Inhaltsrichtlinie der Hülle verträglich bleibt. Sobald die Einstellungen des Dienstes vorliegen, gelten sie.
5. Ohne gespeicherte Wahl und ohne Meldung des Systems gilt das dunkle Schema, wie bisher.

### 5.3 Bei der Umsetzung zu belegen

- Ob die Web-Ansicht der Desktop-App unter Linux `prefers-color-scheme` nach dem Farbschema der Arbeitsumgebung meldet und Änderungen weitergibt. Zu prüfen im Paket-Container unter Xvfb und, wenn möglich, auf einer echten Arbeitsumgebung. Meldet sie es nicht, zeigt „System" dort dunkel, und die Einstellung nennt das in einem Satz (UI-001 Details).
- Ob sich die Titelleiste des Fensters dem gewählten Schema anpassen lässt. Wenn ja, folgt sie; wenn nein, bleibt sie beim System, und das ist kein Mangel.
- Ob `backdrop-filter` in dieser Web-Ansicht wirkt und was es an Rechenzeit kostet, während das Terminal läuft (UI-005 AK2, AK3).

**Ergebnis (09.12.2026, `tools/bildschirmfotos.sh`, WebKitGTK 2.52.6 und GTK 3.24 unter Ubuntu 24.04, Xvfb ohne GPU):**

- *Farbschema:* belegt. WebKitGTK meldet `prefers-color-scheme` aus der GTK-Einstellung `gtk-application-prefer-dark-theme` und gibt Änderungen zur Laufzeit als Ereignis weiter; die Oberfläche folgt bei „System“ nach 1 bis 3 s ohne Neuladen (die Verzögerung ist dem langsamen Zeichnen unter Xvfb geschuldet). Ungeprüft bleibt, ob eine echte Arbeitsumgebung (GNOME, KDE) diese GTK-Einstellung aus ihrem Farbschema setzt.
- *Titelleiste:* nicht angepasst. Unter Linux hängt sie an derselben GTK-Einstellung, aus der die Web-Ansicht das Systemschema liest; sie aus der App umzustellen, verfälschte die Meldung für „System“. Sie bleibt beim System. Am Fenster ungeprüft.
- *Unschärfe:* WebKitGTK meldet `backdrop-filter` als unterstützt, zeichnet sie ohne beschleunigte Komposition aber nicht; der Inhalt hinter einer halbdurchsichtigen Fläche scheint dann scharf durch. Deshalb sind Dialoge und Menüs deckend (§3.3, §7). Kosten an der Leiste bei laufendem Terminal: kein messbarer Unterschied (Bildabstände mit und ohne Unschärfe im Rahmen der Streuung); die absoluten Werte unter Xvfb ohne GPU sagen über einen Rechner mit GPU nichts aus.

## 6. Ansichten

### 6.1 Rahmen

- **Kopfzeile** auf dem Grund: Marke links, daneben die Reiter als schwebende Leiste, rechts die Auswahl der Engine als Schaltfläche mit Pfeil, der Verbindungsanzeiger und Meldungen.
- **Preset-Leiste** links als Kachel, 240 bis 270 px breit: Überschrift, je Modell der Name in Festbreitenschrift und darunter seine Presets als wählbare Einträge. Ein Eintrag zeigt in einer zweiten Zeile „läuft" mit Punkt und, ab Phase 7, die Marke „Standard". „Neues Preset" steht unten als Schaltfläche.
- Unter 900 px Breite rückt die Preset-Leiste über den Inhalt.

### 6.2 Dashboard

Raster mit vier gleich breiten Spalten, Abstand 24 px, Zeilenhöhe mindestens 168 px. Ab hier gilt der Entwurf E1 als Vorlage.

| Kachel | Spalten × Zeilen | Inhalt | Bedienbar |
|---|---|---|---|
| Server | 2 × 2 | Modell und Preset, Zustand groß mit Punkt, darunter Adresse, Laufzeit und PID als Werte | Starten oder Neu starten, Stopp; ab Phase 7 der Schalter „Modell halten" |
| GPU-Speicher | 1 × 2 | Ring mit belegtem und gesamtem Speicher, Anteil als Text, Schätzung vor dem Start | — |
| Auslastung | 1 × 1 | Wert groß, Balken, GPU | — |
| Temperatur und Leistung | 1 × 1 | zwei Werte nebeneinander, GPU | — |
| Terminal | 3 × 2 | Überschrift, Verlaufsangabe, Ausgabe in `--well` | Suchfeld und die vorhandenen Bedienelemente des Terminals |
| Smoke-Test | 1 × 2 | Messwerte, Antwort in `--surface-2` | Eingabefeld, Senden |
| Aktive Parameter | 2 × 1 | Liste aus Flag und Wert mit Haarlinien | „Im Editor öffnen" |
| Modell-Endpunkt | 2 × 1 | Adresse, geladenes Modell, Warteschlange, Wechsel | Schalter, Adresse kopieren; erst ab Phase 7 |

- Mehrere GPUs: Die Kacheln GPU-Speicher, Auslastung sowie Temperatur und Leistung wiederholen sich je GPU; das Raster bricht dafür in weitere Zeilen um.
- Fehlt eine Funktion oder ein Messwert, entfällt die Kachel oder sie nennt in einem Satz, was fehlt (START-004); die übrigen rücken nach.
- Die Ersteinrichtung (START-003) und der leere Zustand stehen als Kachel über die volle Breite an erster Stelle.
- Unter 1100 px zwei Spalten (das Terminal über beide), unter 640 px eine (UI-003 AK2).

### 6.3 Übrige Ansichten

Für Parameter, Modelle, Engines, Einstellungen und alle Dialoge gibt es keinen Entwurf im neuen Stil. Sie behalten ihren Aufbau aus Reihe D und dem heutigen Stand und werden nach §2 bis §4 umgestaltet:

- **Parameter-Editor:** Kategorien, Suche und Parameterliste liegen in Kacheln. Jede Zeile der Liste ist flach; nur ihr Bedienelement (Feld, Schalter, Auswahl, Zurücksetzen) hat Tiefe. Ein geänderter Wert trägt eine Marke in `--amber` und den Text „geändert". Die Befehlsvorschau ist eine Ausgabe (`--surface-2`), bis sie bearbeitet wird; dann ist sie ein Eingabefeld.
- **Modelle, Engines:** Tabellen und Listen sind flach mit Haarlinien zwischen den Zeilen. Aktionen je Zeile sind Schaltflächen; Zustände (aktuell, Update verfügbar, fehlt) sind Text mit Symbol oder Punkt.
- **Einstellungen:** Gruppen als Kacheln, je Zeile links Beschriftung und Erklärung, rechts das Bedienelement.
- **Dialoge** (Schließen, Dienst, Bezug, Pfadwahl, Ergebnis einer Aktualisierung): schwebende Fläche mit Radius 24 px, dahinter ein abgedunkelter Grund. Die Hauptaktion steht rechts.
- **Fortschritt und Ausgabe eines Bezugs:** Schritte als flache Liste, Ausgabe in `--well`.

Weil diese Ansichten nicht gezeichnet sind, nimmt der Auftraggeber sie an Bildschirmfotos ab (UI-003 AK5).

## 7. Sparsamkeit

- Schatten und Verläufe sind reine CSS-Eigenschaften an Bedienelementen; es gibt keine Bilder und keine Zeichenfläche dafür.
- Unschärfe nur an der Leiste der Reiter (UI-005 AK2). Das Terminal liegt nie unter einer unscharfen Fläche.
- Die Leistungsprüfung `tools/leistung.ps1` läuft vor und nach der Umstellung; ihre Grenzwerte bleiben (UI-005 AK3).

## 8. Tests

Alle Tests tragen die Kennung ihres Kriteriums. Sie laufen in der Gesamtprüfung; für die Abdeckung wird `-Phase` in `tools/test-container.ps1` auf 8 gesetzt.

| Was | Wie | Kriterium |
|---|---|---|
| Einstellung `appearance`: Vorgabe, Werte, Speichern, Ablehnen unbekannter Werte | Rust, Kern | UI-001 AK1, AK4 |
| wirksames Schema aus Wahl und Meldung des Systems, Wechsel bei Änderung der Meldung | Oberfläche, reine Funktion und Komponententest mit nachgestellter Medienabfrage | UI-001 AK2, AK3 |
| Skript vor dem Laden setzt das Attribut aus dem Gespeicherten | Oberfläche | UI-001 AK5 |
| kein fester Farbwert in Ansichten | Prüfskript über `frontend/src`, außer der Farbdefinition | UI-001 AK6 |
| `color-scheme` je Schema gesetzt | Test über die Farbdefinition | UI-001 AK7 |
| Kontraste der Paare aus §3.4 | Test liest die Farbdefinition und rechnet | UI-004 AK1, AK2 |
| Stile für Tiefe nur an bedienbaren Elementen; gewählte Einträge tragen ihr Attribut | Komponententest je Ansicht | UI-002 AK1 bis AK3, AK5 |
| deaktiviert ist flach; Fokusrahmen vorhanden; Bewegung abschaltbar | Test über die Regeln der Farbdefinition | UI-002 AK4, UI-004 AK3, AK6 |
| Kacheln des Dashboards je nach vorhandener Funktion; Spaltenzahl je Breite | Komponententest | UI-003 AK1, AK2 |
| vorhandene Tests der Ansichten | bestehen weiter | UI-003 AK4 |
| kein Abruf aus dem Netz; Schriften und Lizenztexte im Paket | Prüfskript über die gebaute Oberfläche | UI-005 AK1 |
| Bildschirmfotos aller Ansichten und Dialoge in beiden Schemata | Skript erzeugt sie in einen Ordner unter `dist/`; Abnahme durch den Auftraggeber | UI-003 AK5 (begründete Lücke) |

Was sich nur am gezeichneten Bild zeigt (abgeschnittener Inhalt, tatsächliche Wirkung der Unschärfe), prüft das Skript für die Bildschirmfotos mit, soweit es das messen kann; der Rest ist Teil der Abnahme.

## 9. Nicht enthalten

- Weitere Schemata, eigene Akzentfarben, einstellbare Tiefe. Der Regler „Tiefe" im Entwurf dient nur dem Vergleich auf der Leinwand; gebaut wird die Stufe „mittel".
- Neue Funktionen, neue Ansichten, geänderte Texte.
- Verschieben oder Anpassen der Kacheln durch den Benutzer.
- Ein neuer Aufbau der Ansichten Parameter, Modelle, Engines und Einstellungen.
