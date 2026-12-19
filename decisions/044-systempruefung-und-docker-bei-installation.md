# E-044 — Systemprüfung entlasten, Docker Desktop bei Installation sperren

- **Datum:** 18.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (im Plan vom 18.12.2026 freigegeben); Einzelheiten von Claude
- **Betrifft:** START-008/AK1, AK9, ENG-014/AK2, ENG-032/AK3; `crates/core/src/syscheck.rs`, `crates/core/src/setup.rs`, `crates/daemon/src/app.rs`, `crates/daemon/src/app/container.rs`, `frontend/src/ui/SystemCheck.svelte`, `frontend/src/views/InstallDialog.svelte`

## Anlass

Auf dem Zielrechner (Kubuntu 26.04, R9700, Radiance „Ohne Docker, vorgebaut“) meldete die Systemprüfung vier gelbe Warnungen gleichzeitig: Docker Desktop, ROCm (nur für Radiance „Aus dem Quellcode“), `memlock` (Hinweis, nur für `ngram-placement: ram`) und Paiton (Kernel 7.0.x, nicht installiert, ungeprüft). Zugleich prüfte der Installationsdialog unter „Engines → Hinzufügen“ (`InstallDialog`) weder Docker Desktop noch eine unbrauchbare Container-Laufzeit und erlaubte das Laden von Images in die virtuelle Maschine von Docker Desktop.

## Entscheidung

- Voraussetzungen nicht installierter Engines sowie ungenutzter Installationsvarianten erscheinen in der Systemprüfung abgesetzt unter „Weitere Engines & Varianten“ mit dem Status `Info` (Hinweis) und in der Oberfläche eingeklappt.
- Voraussetzungen mit `severity = "hint"` oder `checked = false` erhalten ebenfalls den Status `Info` statt `Warning`, sodass der Filter „nur Mängel und Warnungen“ echte Probleme zeigt.
- Docker Desktop erscheint im Abschnitt „Rechner“ als `Info`, solange keine Container-Engine installiert ist, und als `Warning`, sobald eine installiert ist. Dabei prüft InfVR lokal den Kontext `default` (`docker --context default version`), um die passende Abhilfe anzubieten (Wechsel, Gruppe `docker`, Start oder Hinweis auf die Docker Engine der Distribution).
- Beim Installieren einer Container-Variante prüfen sowohl die Vorschau (`engines.install.preview`, mit Abhilfe-Knopf in `InstallDialog`) als auch der Start des Bezugs (`container_install`) die Container-Laufzeit und sperren die Installation, bis die Laufzeit nutzbar ist.

## Begründung

Die Systemprüfung soll echte Handlungsbedarfe des eingerichteten Systems sichtbar machen, ohne durch optionale Bau-Varianten oder ungenutzte Engines Warnungs-Müdigkeit auszulösen. Umgekehrt darf die Installation einer Container-Engine erst starten, wenn die GPU durchgereicht werden kann, statt erst gigabytegroße Images in Docker Desktop zu laden.

## Verworfene Alternativen

- **Unbenutzte Engines komplett ausblenden:** Der Benutzer soll weiterhin nachsehen können, was eine andere Engine bräuchte; der eingeklappte Abschnitt bewahrt diese Auskunft ohne Lärm.
- **Docker Desktop global weiter als Warnung ohne Installationssperre:** Hätte den Fehler beim Installieren über „Engines → Hinzufügen“ bestehen lassen und Nutzer rein nativer Engines weiter mit einer gelben Warnung belastet.

## Folgen

- `START-008/AK1`, `START-008/AK9` und `ENG-014/AK2` in `req/18` werden angepasst; die zugehörigen Tests in `infvr-core`, `infvr-daemon` und der Oberfläche werden aktualisiert und ergänzt.
- `InstallPreview` erhält optionale `CheckItem`-Einträge (`checks`), damit `InstallDialog` dieselben Abhilfe-Knöpfe wie Systemprüfung und Assistent anbietet.
