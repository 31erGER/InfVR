# E-038 — Ein Modellordner für alle Engines, Templates daneben

- **Datum:** 17.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Grundsatz und Vorgabewerte); Einzelheiten von Claude
- **Betrifft:** MDL-018, CMD-005/AK5 und AK6, START-003/AK9, UI-010/AK6, DL-007/AK1

## Anlass

Der Auftraggeber gab im Assistenten seinen Ordner mit allen Modellen an. InfVR nahm den Pfad ungeprüft als einzelnes Modell und im nächsten Schritt als Namen des Templates. Er will einen Ordner für alle Engines, eine sofortige Prüfung mit der Zahl der gefundenen und der passenden Modelle und die Templates in einem eigenen Ordner daneben.

## Entscheidung

- Es gibt einen **Modellordner** für alle Engines. Er wird durchsucht, und Downloads landen dort. Der Assistent fragt im Schritt „Modell“ zuerst danach.
- Je Engine-Art kann ein anderer Ordner gelten, einstellbar in den Einstellungen.
- **Templates** liegen nach Vorgabe in `templates` neben dem Modellordner: zu `/home/benutzer/ai/models` gehört `/home/benutzer/ai/templates`.

Einzelheiten (Claude):

- Ein abweichender Ordner einer Engine ersetzt den Modellordner als Ziel ihrer Downloads; durchsucht werden beide. Ein Modell im gemeinsamen Ordner bleibt so auch für diese Engine wählbar.
- Der Vorschlag für die Templates gilt erst, wenn der Benutzer im Assistenten speichert. Vorhandene Templates ziehen mit um; bei einem Konflikt geschieht nichts.
- Wo neben dem Modellordner nicht geschrieben werden darf oder InfVR im Container läuft, bleibt es beim Ordner im Konfigurationsverzeichnis.
- GGUF-Dateien werden gezählt und im Katalog geführt, obwohl noch keine Engine in InfVR sie liest. Sonst stünde bei einem Ordner voller Modelle „0 gefunden“.

## Begründung

Modelle belegen viel Platz und gehören dem Benutzer, nicht einer Engine. Ein Ordner für alles entspricht der Ablage, die er schon hat.

## Verworfene Alternativen

- **Ordner der Templates bei jeder Änderung des Modellordners von selbst mitziehen:** Templates verschwänden aus der Sicht des Benutzers, ohne dass er sie angefasst hat.
- **Abweichender Ordner blendet den gemeinsamen aus:** Modelle wären unauffindbar, obwohl die Engine sie lesen kann.

## Folgen

- Abweichung von E-032: Die Templates liegen dann nicht mehr im Programmordner.
- Neue Einstellungen `engine_model_dirs` und `template_dir`; `download_dir` heißt in der Oberfläche „Modellordner“.
