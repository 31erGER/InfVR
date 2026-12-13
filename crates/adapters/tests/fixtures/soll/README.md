# Solldateien

Vergleichsdateien für Tests der gebildeten Befehle (ENG-026/AK5, ENG-029/AK5, CMD-009/AK7).

| Datei | Inhalt | Stand |
|---|---|---|
| `paiton-qwen4-35b.befehl.txt` | Befehl, den InfVR für die Variante `qwen4-35b` des Rezepts `paiton` bildet (Gruppen 993/992, Render-Gerät renderD128, Benutzer `/home/u`, Kennung des Dienstes `0123456789ab`) | erzeugt aus dem mitgelieferten Rezept |
| `paiton-qwen4-35b.dry-run.txt` | Ausgabe von `run-qwen4-35b.sh --gpu 0 --weights 4bit --max-num-seqs 8 --dry-run` ohne Terminal | **nachgebildet** aus dem am 13.12.2026 gelesenen Startskript (Form: Zeile `GPU: …`, danach der Befehl mit `printf '%q '`); am Zielrechner durch die echte Ausgabe zu ersetzen (E-004, DEV-007) |

Neu schreiben nach einer gewollten Änderung: `INFVR_SOLL_SCHREIBEN=1 cargo test -p infvr-adapters --test rezepte_container`.
