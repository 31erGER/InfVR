# Backlog

Was zurückgestellt ist und später nachgezogen wird. Vorrang hat bis dahin: Linux, eine benutzbare Weboberfläche (Server-Modus) und die volle Funktion des Dienstes (E-029, 14.12.2026).

Ein Eintrag wird wieder aufgenommen, indem der Auftraggeber ihn freigibt. Dann bekommt das Requirement in `req/18` wieder den Status „Entwurf“ und eine Phase; erst danach wird gebaut.

| Eintrag | Requirements | Zurückgestellt | Vor dem Aufnehmen zu klären |
|---|---|---|---|
| Native Desktop-Anwendung über die Hülle hinaus | DIST-020 (Details, langfristiges Ziel) | E-029 | Was sie über die Hülle aus Tauri und WebKitGTK hinaus bringen muss. Die Messung in `docs/leistung.md` zeigt: Den Speicher bestimmt die Web-Ansicht, nicht der Dienst. |
| Pakete für macOS und Windows | DIST-007 | E-029 | Bauumgebung: Ein `.dmg` entsteht nur auf macOS, ein `.msi` nur mit WiX unter Windows; Rust läuft im Projekt nur im Linux-Container. Etwa Bau-Rechner bei GitHub Actions. |
| Zweite Teildatei geteilter GGUF-Modelle bereitstellen | DL-010 | E-012, E-029, E-040 | Ob es einen Anlass gibt: `llama-server` findet Teile mit den üblichen Namen selbst, und die Empfehlungsliste nennt keine GGUF-Dateien. llama.cpp selbst ist seit dem 17.12.2026 aufgenommen (E-040). |
| Laufzeitumgebungen über SSH und im Linux-Subsystem von Windows | ENG-010 | E-029 (Zuordnung durch Claude, Bestätigung offen) | Welche Umgebung zuerst; Anmeldung (SSH-Agent, Schlüssel im Schlüsselbund); ob Werte der GPU und Freigabe des GPU-Speichers (PROC-014) auch entfernt gelten. Container als Laufzeit gibt es seit Phase 10 (ENG-025). |
| Mehrere Server gleichzeitig | PROC-004, TERM-004 | Spec v1.0 („vorerst höchstens ein Server“) | Wie sich ein Modell zur Zeit (GW-016 ff.) und der Modell-Endpunkt mit mehreren Servern vertragen. |

Die Desktop-Pakete für Linux (`.deb`, AppImage) bleiben bestehen und laufen in der Gesamtprüfung weiter mit; sie werden nur nicht erweitert, bis der Auftraggeber den Eintrag „Native Desktop-Anwendung“ freigibt.
