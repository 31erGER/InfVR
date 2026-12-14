# E-030 — Radiance ist die bevorzugte Engine, bis Paiton stabil läuft

- **Datum:** 14.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** CMD-009, GW-016, DL-001; E-004; Vorlagen `radiance-qwen4-*.toml`, `empfehlungen.toml`; `docs/erster-test-linux.md`

## Anlass

Der Zielrechner läuft mit Kernel `7.0.0-48-generic` (E-004). Für Paiton auf Kernel 7.0.x berichtet der Steering-Brief einen Hänger („0 tok/s“), und die Anleitung von Paiton nennt nur Linux 6.17 als geprüft. In E-004 stand die bevorzugte Engine für das Ziel des festen Modellnamens noch als „keine Vorgabe“.

## Entscheidung

Radiance ist die bevorzugte Engine, bis Paiton auf dem Zielrechner stabil läuft oder der Kernel gepatcht ist (Aussage des Auftraggebers vom 14.12.2026). Umgesetzt in Datendateien, nicht im Programm:

- **Vorlagen:** Die mitgelieferten Vorlagen für Radiance tragen `default_target = true`. Entsteht aus ihnen ein Preset und hat der feste Modellname `local-default` noch kein Ziel, wird das neue Preset sein Ziel (CMD-009/AK9). Ein schon gewähltes Ziel bleibt unverändert, auch ein Paiton-Preset.
- **Empfehlungsliste:** Radiance steht vor Paiton. Das Image von Paiton ist als „Alternative“ eingestuft und nennt den Grund.
- **Testanleitung:** zuerst Radiance, danach Paiton.

## Begründung

Der Hänger von Paiton auf Kernel 7.0.x ist unbelegt, aber für Radiance ist kein solcher Hinweis bekannt. Mit Radiance als Vorgabe zeigt ein Client über `local-default` auf den Weg mit der geringeren Unsicherheit, ohne dass Paiton gesperrt wird.

## Verworfene Alternativen

- **Paiton bei Kernel 7.0.x sperren:** Ungeprüftes blockiert nie (CLAUDE.md, E-015); der Hinweis der Systemprüfung bleibt.
- **Bevorzugte Engine als Einstellung im Programm:** Wissen über Engines gehört in Datendateien; die Vorlagen tragen es bereits.

## Folgen

- Läuft Paiton stabil oder ist der Kernel gepatcht: `default_target` in die Paiton-Vorlagen übernehmen oder dort setzen, die Einstufung in der Empfehlungsliste zurücknehmen; dafür eine neue Entscheidung.
- Wer schon ein Ziel gewählt hat, behält es; die Vorgabe wirkt nur, solange `local-default` kein Ziel hat.

## Offen

- Ob Paiton auf Kernel 7.0.0-48 Token erzeugt (erster Test, `docs/erster-test-linux.md`).
