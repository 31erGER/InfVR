# E-033 — Installationsbefehle per Knopf in einem Terminal

- **Datum:** 14.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** START-008, ENG-001/AK4, ENG-015/AK4; CLAUDE.md (Engines beziehen); Systemprüfung, Rezepte

## Anlass

In der Systemprüfung auf dem Zielrechner fehlten CMake und Ninja. Der Auftraggeber will solche einfachen Installationen per Knopf anstoßen: Ein Terminal öffnet sich mit dem Befehl, er gibt dort sein Passwort ein und schließt es danach mit einer Taste. Außerdem sollen Mängel, die den Betrieb verhindern, rot statt gelb erscheinen.

## Entscheidung

- **Grundsatz angepasst:** InfVR installiert Systempakete weiter nie selbst. Auf ausdrücklichen Klick öffnet es ein Terminal mit dem Befehl aus dem Rezept; Passwort und Ausführung liegen sichtbar beim Benutzer. InfVR selbst läuft weiter ohne Administratorrechte.
- **Nur Befehle, die die Prüfung anbietet:** aus Rezepten und, seit dem 14.12.2026 auf Wunsch des Auftraggebers, aus der festen Abhilfe der Rechnerprüfung (Docker Desktop → Docker Engine, Gruppe `docker`). Die Anfrage nennt Engine und Kennung; der Dienst führt die Prüfung erneut aus und nimmt den Befehl aus deren Ergebnis. So kann keine Anfrage über die Schnittstelle einen beliebigen Befehl ausführen.
- **Als Befehl gilt** der Eintrag der Distribution unter `hints` (etwa `ubuntu = "sudo apt install cmake"`); `default` bleibt Text.
- **Terminals** stehen in der Datendatei `terminals.toml` mit Aufruf, Quelle und Prüfstand; `INFVR_TERMINAL` wählt ein anderes.
- **Rot** ist eine fehlende Voraussetzung, die jeder Weg zur Engine braucht: für den Start oder für Registrieren und Bezug zugleich. Nur für den Bezug, nur für einzelne Varianten oder nur für selbst installierte Engines bleibt sie gelb und nennt die Varianten (START-008/AK1). Ohne den Bezug bleibt das Registrieren einer selbst installierten Engine.

## Begründung

Das Passwort sieht InfVR nie, und der Benutzer sieht, was ausgeführt wird. Das wahrt die Absicht des alten Grundsatzes (keine stillen Eingriffe ins System) und spart das Abtippen.

## Verworfene Alternativen

- **Befehl über `pkexec` ohne Terminal:** Der Benutzer sähe die Ausgabe nicht, und das Programm würde Administratorrechte anfordern.
- **Befehl als Text aus der Oberfläche schicken:** Über die Schnittstelle ließe sich dann jeder Befehl ausführen.

## Folgen

- CLAUDE.md, ENG-001/AK4 und ENG-015/AK4 nennen die Ausnahme.
- Welche Terminals mit welchem Aufruf funktionieren, ist vorerst ungeprüft und wird auf dem Zielrechner erprobt.
