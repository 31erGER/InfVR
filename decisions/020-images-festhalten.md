# E-020 — Images festhalten und nie selbst ziehen

- **Datum:** 13.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** ENG-026, ENG-027, ENG-028, ENG-029/AK5; Spec v1.10 §2.2, §2.4, §2.6; `crates/core/src/container.rs`, `crates/daemon/src/app/container.rs`

## Anlass

ENG-028/AK4 verlangt, dass ein Start das festgehaltene Image verwendet, auch bei einer beweglichen Marke wie `latest`. Offen war, woran das Image festgehalten wird und wie verhindert wird, dass `docker run` ein fehlendes oder neueres Image von selbst lädt.

## Entscheidung

- Zu jeder Container-Installation steht die Kennung in der Registry (`<repository>@sha256:…` aus `RepoDigests`), ersatzweise die lokale Kennung (`Id`). Start, Schema und Version verwenden diese Kennung, nicht die Marke.
- Jeder `docker run` trägt `--pull never`. Fehlt das Image, scheitert der Start mit dem Hinweis auf den Bezug.
- Bezug und Aktualisierung eines Images sind Download-Aufträge (`docker pull`, DL-003). Nach der Aktualisierung bleibt das vorige Image als Vorversion mit Kennung, Version und Größe an der Installation. „Zurückgehen“ tauscht beide; „Vorversion entfernen“ ruft `docker image rm` mit der Kennung der Vorversion auf.
- Die Eingaben der Variante (etwa die Marke) stehen an der Installation (`ContainerInstall.inputs`), damit Start und Aktualisierung sie ohne Rückfrage kennen.
- Eine Container-Installation sucht nach Updates mit der Abfrage `latest` ihrer Variante (ENG-018); eine neue Marke ersetzt die Marke im Image.
- Der Vergleich mit dem Startskript des Anbieters (ENG-029/AK5) übergeht `--pull`, `--label`, `--name`, die Terminal-Option und die Reihenfolge der Optionen vor dem Image; das Image wird ohne Marke verglichen.

## Begründung

- Eine bewegliche Marke zeigt nach einem `pull` auf anderen Inhalt; nur die Kennung des Inhalts hält das Image fest.
- `--pull never` macht die Regel „Netz nur auf ausdrückliche Aktion“ für den Start überprüfbar.

## Verworfene Alternativen

- **Marke speichern und vor dem Start vergleichen:** erkennt eine Änderung erst nachträglich und lädt bei `docker run` womöglich doch.
- **Vorversion selbst als Archiv sichern:** verdoppelt den Platzbedarf; die Laufzeit behält das vorige Image ohnehin unter seiner Kennung.

## Folgen

- Der gebildete Befehl enthält `--pull never` (Solldateien, Spec v1.10 §2.4).
- ENG-029/AK5 nennt die zulässigen Abweichungen ausdrücklich.
