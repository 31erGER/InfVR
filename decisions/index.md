# Index der Entscheidungen

Erzeugt von `_tools/build-index.sh` — nicht von Hand bearbeiten. Regeln und Vorlage: [README](README.md).

| Nr. | Titel | Datum | Status | Entschieden von | Offen |
|---|---|---|---|---|---|
| [E-001](001-web-zuerst.md) | Weboberfläche zuerst, native Anwendung später | 13.12.2026 | angenommen | Auftraggeber | – |
| [E-002](002-ordner-decisions.md) | Entscheidungen werden im Ordner `decisions` geführt | 13.12.2026 | angenommen | Auftraggeber | – |
| [E-003](003-dienst-zuerst.md) | Dienst zuerst: Ansichten für neue Funktionen erst nach Freigabe | 13.12.2026 | angenommen | Auftraggeber (Steering-Brief §0, Gate 1) | ja |
| [E-004](004-rechnerabhaengige-vorgaben.md) | Rechnerabhängige Vorgaben erst nach Erhebung am Zielrechner | 13.12.2026 | angenommen | Auftraggeber (Steering-Brief §0, Gate 2) | ja |
| [E-005](005-fester-modellname.md) | Ein fester Modellname für alle Clients | 13.12.2026 | angenommen | Auftraggeber (Steering-Brief §1) | – |
| [E-006](006-eigener-vermittler-statt-llama-swap.md) | Eigener Vermittler bleibt, llama-swap wird nicht eingebunden | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026) | – |
| [E-007](007-leitplanken.md) | Leitplanken sind eine abschaltbare Ausnahme von der unveränderten Durchleitung | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026); der Wunsch nach den Leitplanken stammt aus dem Steering-Brief §5 | – |
| [E-008](008-engine-wissen-in-daten.md) | Wissen über Engines und Modelle steht in Datendateien, nicht im Programm | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026); führt den Grundsatz „lose Kopplung" aus CLAUDE.md fort | – |
| [E-009](009-engines-im-container.md) | Engines im Container: gesteuert über die Kommandozeile der Laufzeit, vom Rechner aus | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026); dass Engines im Container laufen, verlangt der Steering-Brief §2 und §3 | ja |
| [E-010](010-empfohlene-downloads.md) | Empfohlene Downloads heben das Nicht-Ziel „kein Modell-Download" teilweise auf | 13.12.2026 | angenommen | Auftraggeber (Steering-Brief §4) | – |
| [E-011](011-gpu-freigabe-und-stillstand.md) | GPU-Speicher wird vor dem nächsten Start geprüft; Stillstand wird erkannt | 13.12.2026 | angenommen | Auftraggeber (Steering-Brief §2, §3 A, §5 Nr. 4) | ja |
| [E-012](012-llama-cpp-zurueckgestellt.md) | llama.cpp mit Vulkan wird als dritte Engine zurückgestellt | 13.12.2026 | ersetzt durch E-040 | Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026) | – |
| [E-013](013-steuerschnittstelle.md) | Die Steuerschnittstelle über HTTP ist eine dünne Abbildung auf die Befehle des Dienstes | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026) | – |
| [E-014](014-phasenplan-nachsteuerung.md) | Phasenplan der Nachsteuerung: Phasen 9 bis 13 | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026) | – |
| [E-015](015-ungepruefte-angaben-des-briefs.md) | Umgang mit ungeprüften Angaben des Steering-Briefs | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026); wendet die Regel aus CLAUDE.md an, Angaben zu Engines zu prüfen und Ungeprüftes zu kennzeichnen | – |
| [E-016](016-warten-auf-gpu-speicher.md) | Warten auf GPU-Speicher im Zustand „prüft“, Takt 250 ms | 13.12.2026 | vorgeschlagen | Claude (Vorschlag) | – |
| [E-017](017-befehlsnamen-punktschreibweise.md) | Befehle des Dienstes in Punktschreibweise | 13.12.2026 | vorgeschlagen | Claude (Vorschlag) | – |
| [E-018](018-messfenster-stillstand.md) | Messfenster des Stillstandswächters | 13.12.2026 | vorgeschlagen | Claude (Vorschlag) | – |
| [E-019](019-server-modus-ohne-container.md) | Server-Modus ohne Container: Schnellstart, Sperre, Archiv | 13.12.2026 | vorgeschlagen | Claude (Vorschlag) | ja |
| [E-020](020-images-festhalten.md) | Images festhalten und nie selbst ziehen | 13.12.2026 | vorgeschlagen | Claude (Vorschlag) | – |
| [E-021](021-radiance-container-zurueckgestellt.md) | Container-Variante von Radiance zurückgestellt | 13.12.2026 | ersetzt durch E-036 | Claude (Vorschlag) | ja |
| [E-022](022-ablage-der-downloads.md) | Ablage von Empfehlungsliste, Vermerken, Vorlagen und Modellen | 13.12.2026 | vorgeschlagen | Claude (Vorschlag) | – |
| [E-023](023-vorlagen-zuordnung-der-schluessel.md) | Vorlagen: Zuordnung der Schlüssel und Wahl der Variante | 13.12.2026 | vorgeschlagen | Claude (Vorschlag) | – |
| [E-024](024-kernelversion-aus-osrelease.md) | Kernelversion aus `/proc/sys/kernel/osrelease` | 13.12.2026 | vorgeschlagen | Claude (Vorschlag) | – |
| [E-025](025-freigabe-phase-11.md) | Freigabe der Phase 11 | 13.12.2026 | angenommen | Auftraggeber | – |
| [E-026](026-ansichten-ohne-vorab-entwurf.md) | Ansichten der Phase 11 ohne vorab abgenommenen Entwurf | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, Ansichten am 14.12.2026 an den Bildschirmfotos abgenommen) | – |
| [E-027](027-phase-12-vor-abnahme.md) | Phase 12 auf eigenem Zweig vor der Abnahme der Ansichten | 13.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude, Übernahme nach `main` am 14.12.2026 freigegeben) | – |
| [E-028](028-phase-13-erst-nach-abnahme.md) | Phase 13 beginnt erst nach Abnahme und Wahl des Auftraggebers | 13.12.2026 | ersetzt durch E-029 | Claude (Vorschlag) | ja |
| [E-029](029-linux-weboberflaeche-zuerst.md) | Linux, Weboberfläche und volle Funktion des Dienstes zuerst; Übriges ins Backlog | 14.12.2026 | angenommen | Auftraggeber | ja |
| [E-030](030-radiance-als-vorgabe.md) | Radiance ist die bevorzugte Engine, bis Paiton stabil läuft | 14.12.2026 | angenommen | Auftraggeber | ja |
| [E-031](031-protokoll-im-terminal.md) | Protokoll des Server-Modus im Terminal | 14.12.2026 | vorgeschlagen | Claude, auf Wunsch des Auftraggebers | ja |
| [E-032](032-daten-im-programmordner.md) | Daten des eigenständigen Programms im Programmordner | 14.12.2026 | angenommen | Auftraggeber | – |
| [E-033](033-installationsbefehl-im-terminal.md) | Installationsbefehle per Knopf in einem Terminal | 14.12.2026 | angenommen | Auftraggeber | – |
| [E-034](034-jedes-preset-erreichbar.md) | Jedes Preset ist per Modellname erreichbar, der Endpunkt steht im Mittelpunkt | 17.12.2026 | angenommen | Auftraggeber | – |
| [E-035](035-begriffe-und-reiter.md) | „Template" statt „Preset", fünf Reiter | 17.12.2026 | vorgeschlagen | Claude (Vorschlag) | ja |
| [E-036](036-radiance-im-container.md) | Radiance läuft in der Vorgabe im Container | 17.12.2026 | angenommen | Auftraggeber | ja |
| [E-037](037-werte-der-radiance-templates.md) | Werte der Radiance-Templates nach Modellkarte und Anleitung | 17.12.2026 | vorgeschlagen | Claude, Bestätigung durch den Auftraggeber offen | ja |
| [E-038](038-ein-modellordner-templates-daneben.md) | Ein Modellordner für alle Engines, Templates daneben | 17.12.2026 | angenommen | Auftraggeber (Grundsatz und Vorgabewerte); Einzelheiten von Claude | – |
| [E-039](039-eingaben-im-assistenten-bleiben.md) | Eingaben im Assistenten bleiben erhalten | 17.12.2026 | angenommen | Auftraggeber (Grundsatz); Einzelheiten von Claude | – |
| [E-040](040-llama-cpp-aufgenommen.md) | llama.cpp wird als dritte Engine aufgenommen | 17.12.2026 | angenommen | Auftraggeber (Aufnahme, Vulkan als Empfehlung); Einzelheiten von Claude | ja |
| [E-041](041-standard-templates-je-modell.md) | Standard-Templates je Modell, Marketplace | 17.12.2026 | angenommen | Auftraggeber (Grundsatz und Name „Marketplace“); Einzelheiten von Claude | – |
| [E-042](042-zwei-oberflaechen-mit-umschalter.md) | Neue Oberfläche neben der bisherigen, mit Umschalter | 17.12.2026 | angenommen | Auftraggeber (neue Oberfläche, Umschalter in den Einstellungen); Einzelheiten von Claude | – |
| [E-043](043-bedienkonzept-ein-steckplatz.md) | Bedienkonzept: ein Steckplatz, eine Hervorhebung | 17.12.2026 | vorgeschlagen | Claude (freie Hand durch den Auftraggeber) | – |
| [E-044](044-systempruefung-und-docker-bei-installation.md) | Systemprüfung entlasten, Docker Desktop bei Installation sperren | 18.12.2026 | angenommen | Auftraggeber (im Plan vom 18.12.2026 freigegeben); Einzelheiten von Claude | – |
| [E-045](045-marketplace-aktualisierung-und-muse-glimmer.md) | Marketplace-Aktualisierung, Hugging-Face-Entdeckung und Muse Glimmer 1.5 30B | 21.12.2026 | angenommen | Auftraggeber (Rückfragen vom 21.12.2026); Einzelheiten von Antigravity | – |
| [E-046](046-lokale-statistik-und-auswertung.md) | Lokale Statistik und Auswertung (`analytics.jsonl`, `STAT-001` bis `STAT-004`) | 21.12.2026 | angenommen | Auftraggeber (Planfreigabe am 21.12.2026); Einzelheiten von Antigravity | – |
| [E-047](047-selfheilung-des-endpunkts-der-container-laufzeit.md) | Selbstheilung des Endpunkts der Container-Laufzeit | 22.12.2026 | vorgeschlagen | Claude (Vorschlag) | ja |
| [E-048](048-gruppen-nach-gebrauchsfall.md) | Flag-Gruppen nach Gebrauchsfall und Wirkung | 23.12.2026 | vorgeschlagen | Claude (Vorschlag) | ja |
| [E-049](049-server-gruppe-und-hinweis.md) | Eigene Server-Gruppe und Hinweis auf abweichende Server-Einstellungen | 23.12.2026 | vorgeschlagen | Claude (Vorschlag) | ja |
| [E-050](050-gruppen-navigation.md) | Gruppen als Navigation mit Filterwirkung | 23.12.2026 | vorgeschlagen | Claude (Vorschlag) | ja |
| [E-051](051-favoriten.md) | Flags als Favoriten in der Gruppen-Navigation | 23.12.2026 | vorgeschlagen | Claude (Vorschlag, Defaults vom Auftraggeber am 23.12.2026 bestätigt) | ja |
| [E-052](052-flag-karten.md) | Flag-Karten: kompakt, lesbar, mit ?-Erklärung | 23.12.2026 | vorgeschlagen | Claude (Vorschlag, Defaults vom Auftraggeber am 23.12.2026 bestätigt) | ja |
| [E-053](053-flag-erklaerung.md) | ?-Erklärung: ausführlich und strukturiert | 23.12.2026 | vorgeschlagen | Claude (Vorschlag, Defaults vom Auftraggeber am 23.12.2026 bestätigt) | ja |
| [E-054](054-radiance-gpu-aufteilung.md) | GPU-Speicher-Aufteilung bei Radiance: Preset-Grenze statt „Sonstiges belegt“ | 23.12.2026 | ersetzt durch E-057 | Auftraggeber (Default am 23.12.2026 mit „go“ bestätigt; in Release 0.8.0, `0a01e73`, freigegeben) | ja |
| [E-055](055-reasoning-stufe-in-der-statistik.md) | Reasoning-Stufe je Anfrage in der Statistik | 23.12.2026 | angenommen | Auftraggeber (Vorschlag von Claude; in Release 0.8.0, `0a01e73`, freigegeben) | – |
| [E-056](056-absender-anfrageart-und-spaltenwahl.md) | Absender und Anfrageart in der Statistik, Spaltenwahl in der letzten Anfragen | 23.12.2026 | angenommen | Auftraggeber (Vorschlag von pi; in Release 0.8.0, `0a01e73`, freigegeben) | – |
| [E-057](057-radiance-gpu-aufteilung-gemessen.md) | GPU-Speicher-Aufteilung bei Radiance: gemeldete KV-Cache-Belegung statt Preset-Grenze | 23.12.2026 | angenommen | Auftraggeber (Korrektur des Ansatzes am 23.12.2026; in Release 0.9.0 freigegeben) | ja |
| [E-058](058-draft-akzeptanz-in-der-statistik.md) | Draft-Akzeptanz (MTP/DFlash) in der Statistik | 23.12.2026 | angenommen | Auftraggeber (Vorschlag von pi; in Release 0.9.0 freigegeben) | – |
| [E-059](059-anfrageart-genauer-und-tagesnavigation.md) | Anfrageart genauer und Tagesnavigation im Zeitverlauf | 23.12.2026 | vorgeschlagen | pi (Vorschlag) | – |
| [E-060](060-zusammenlegung-start-und-statistik-neue-oberflaeche.md) | Zusammenlegung von Start und Statistik in der neuen Oberfläche | 24.12.2026 | vorgeschlagen | pi (Vorschlag) | – |
| [E-061](061-kein-abbrechen-laufender-anfragen.md) | Kein Abbrechen laufender Anfragen vor einem Wechsel | 24.12.2026 | vorgeschlagen | pi (Vorschlag) | – |

## Bestätigung des Auftraggebers offen

- [E-016](016-warten-auf-gpu-speicher.md) — Warten auf GPU-Speicher im Zustand „prüft“, Takt 250 ms
- [E-017](017-befehlsnamen-punktschreibweise.md) — Befehle des Dienstes in Punktschreibweise
- [E-018](018-messfenster-stillstand.md) — Messfenster des Stillstandswächters
- [E-019](019-server-modus-ohne-container.md) — Server-Modus ohne Container: Schnellstart, Sperre, Archiv
- [E-020](020-images-festhalten.md) — Images festhalten und nie selbst ziehen
- [E-022](022-ablage-der-downloads.md) — Ablage von Empfehlungsliste, Vermerken, Vorlagen und Modellen
- [E-023](023-vorlagen-zuordnung-der-schluessel.md) — Vorlagen: Zuordnung der Schlüssel und Wahl der Variante
- [E-024](024-kernelversion-aus-osrelease.md) — Kernelversion aus `/proc/sys/kernel/osrelease`
- [E-031](031-protokoll-im-terminal.md) — Protokoll des Server-Modus im Terminal
- [E-035](035-begriffe-und-reiter.md) — „Template" statt „Preset", fünf Reiter
- [E-037](037-werte-der-radiance-templates.md) — Werte der Radiance-Templates nach Modellkarte und Anleitung
- [E-043](043-bedienkonzept-ein-steckplatz.md) — Bedienkonzept: ein Steckplatz, eine Hervorhebung
- [E-047](047-selfheilung-des-endpunkts-der-container-laufzeit.md) — Selbstheilung des Endpunkts der Container-Laufzeit
- [E-048](048-gruppen-nach-gebrauchsfall.md) — Flag-Gruppen nach Gebrauchsfall und Wirkung
- [E-049](049-server-gruppe-und-hinweis.md) — Eigene Server-Gruppe und Hinweis auf abweichende Server-Einstellungen
- [E-050](050-gruppen-navigation.md) — Gruppen als Navigation mit Filterwirkung
- [E-051](051-favoriten.md) — Flags als Favoriten in der Gruppen-Navigation
- [E-052](052-flag-karten.md) — Flag-Karten: kompakt, lesbar, mit ?-Erklärung
- [E-053](053-flag-erklaerung.md) — ?-Erklärung: ausführlich und strukturiert
- [E-059](059-anfrageart-genauer-und-tagesnavigation.md) — Anfrageart genauer und Tagesnavigation im Zeitverlauf
- [E-060](060-zusammenlegung-start-und-statistik-neue-oberflaeche.md) — Zusammenlegung von Start und Statistik in der neuen Oberfläche
- [E-061](061-kein-abbrechen-laufender-anfragen.md) — Kein Abbrechen laufender Anfragen vor einem Wechsel
