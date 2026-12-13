# E-019 — Server-Modus ohne Container: Schnellstart, Sperre, Archiv

- **Datum:** 13.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** DIST-019, START-001, START-002, DIST-008/AK1; README, `tools/schnellstart.sh`, `tools/server-archiv.sh`, `tools/server-frisch.sh`, `tools/release.sh`, `crates/dev-server/src/program.rs`

## Anlass

DIST-019/AK6 verlangt, dass die Prüfung der Dokumentation den neuen Weg abdeckt (START-002). START-002 prüft die Befehle des Schnellstarts, und START-001 kannte nur drei Wege. Außerdem lassen AK1 und AK5 offen, wie das Archiv heißt, wo die Sperre liegt und wie ein zweiter Start endet.

## Entscheidung

1. **Vierter Weg im Schnellstart.** Die README führt „Eigenständiges Programm“ als ersten Weg des Schnellstarts (Web zuerst, E-001): Archiv laden, entpacken, starten. START-001 gilt für jeden Installationsweg. `tools/server-frisch.sh` führt die Befehle wörtlich auf frischem Debian 13 und Ubuntu 24.04 aus.
2. **Archiv.** `infvr-server-<Version>-x86_64-linux.tar.gz` und derselbe Inhalt unter dem gleichbleibenden Namen `infvr-server-x86_64-linux.tar.gz` (DIST-008/AK1, für die Adressen `…/latest/download/…`). Darin der Ordner `infvr-server` mit `infvr-server`, `infvr-ctl` und `LIZENZ`. Gebaut in der Stufe „build“ von `container/Dockerfile`, also mit demselben Schritt wie das Container-Image.
3. **Eine Instanz je Datenverzeichnis.** Die Sperre ist eine Dateisperre (`flock`) auf `infvr-server.lock` im Datenverzeichnis; die Datei nennt die Adresse der laufenden Instanz. Ein zweiter Start nennt diese Adresse und endet mit Exit-Code 0, denn das Gewünschte, eine laufende Instanz, liegt vor. Die bisherige Sperre über das Laufzeitverzeichnis bleibt bestehen.
4. **Benutzerdienst.** `infvr-server dienst einrichten [Schalter]` schreibt `~/.config/systemd/user/infvr-server.service` (Schalter wörtlich in `ExecStart`, keine Geheimnisse) und ruft `systemctl --user daemon-reload` und `enable --now` auf. `dienst entfernen` ruft `disable --now` auf und löscht die Datei. Ohne `systemctl` bleibt die Datei mit einem Hinweis liegen, Exit-Code ungleich 0.

## Begründung

Der Server-Modus ist seit E-001 der Hauptweg; ohne Eintrag im Schnellstart wäre er der einzige Weg ohne geprüfte Anleitung. Die Dateisperre im Datenverzeichnis trifft AK5 wörtlich und fällt mit dem Ende des Prozesses von selbst.

## Verworfene Alternativen

- Prüfung nur der Installationsanleitung ohne Schnellstart: START-002 prüft ausdrücklich den Schnellstart.
- Zweiter Start mit Fehler: Skripte und der Benutzerdienst würden einen Normalfall als Störung melden.

## Offen

- Im Quellstand liegen keine Lizenztexte, nur die Angabe `MIT OR Apache-2.0` in `Cargo.toml`. `LIZENZ` im Archiv nennt diese Angabe. Die vollständigen Texte (`LICENSE-MIT`, `LICENSE-APACHE`) fügt der Auftraggeber hinzu; danach kommen sie ins Archiv.

## Folgen

START-001 nennt vier Wege; die README hat einen Abschnitt „Installation als eigenständiges Programm“; die Veröffentlichung enthält das Archiv unter beiden Namen.
