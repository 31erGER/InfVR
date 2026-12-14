# E-004 — Rechnerabhängige Vorgaben erst nach Erhebung am Zielrechner

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Steering-Brief §0, Gate 2)
- **Betrifft:** DEV-007, ENG-030, START-007, CMD-009; Spec v1.8 §4

## Anlass

Der Auftraggeber ist derzeit nicht am Zielrechner (Kubuntu 26, AMD Radeon AI PRO R9700). Einige Vorgaben hängen von Tatsachen ab, die nur dort zu ermitteln sind.

## Entscheidung

- Die Arbeit an den Phasen 9 und 10 wartet nicht auf den Zielrechner.
- Vorgaben, die vom Rechner abhängen, werden nicht geraten und stehen nicht im Programm. Sie stehen in Vorlagen (CMD-009) und Rezepten (ENG-030) und sind dort als vorläufig gekennzeichnet.
- Tatsachen des Rechners liest das Programm über austauschbare Schnittstellen; Tests setzen hinterlegte Dateien und Ausgaben ein.
- Bevor Vorgaben festgeschrieben werden oder ein Test mit echter GPU läuft, werden die Tatsachen beim Auftraggeber erhoben.

## Begründung

Eine falsche Vorgabe für gleichzeitige Anfragen oder Speicherreserve führt auf dem Zielrechner zu Speichermangel oder verschenkter Leistung. Ohne den Rechner lässt sich die Logik trotzdem vollständig bauen und prüfen.

## Verworfene Alternativen

- **Warten, bis der Rechner erreichbar ist:** hält die gesamte Arbeit auf, obwohl nur wenige Werte betroffen sind.
- **Werte aus dem Brief übernehmen:** Sie sind dort selbst als zu bestätigen gekennzeichnet.

## Folgen

Zu erhebende Tatsachen (bis die Systemprüfung sie selbst ausgibt, START-007):

| Tatsache | Befehl | Wofür |
|---|---|---|
| Kernelversion | `uname -r` | Hinweis für Paiton laut Brief (Kernel 7.0.x); in der Anleitung von Paiton nicht belegt |
| Modulparameter `cwsr_enable` | `cat /sys/module/amdgpu/parameters/cwsr_enable` | laut Brief Voraussetzung für Radiance; in der Anleitung von Radiance nicht belegt |
| Bildschirme | hängen die Monitore an der Grafik des Prozessors oder an der R9700? | Vorgaben für gleichzeitige Anfragen und Speicherreserve |

Stand der Erhebung:

- **Bildschirme:** Die Monitore hängen an der R9700 (Auskunft des Auftraggebers vom 13.12.2026). Es gelten die Fassungen „Bildschirm an der GPU"; die Systemprüfung belegt das später am Rechner (START-007).
- **Kernelversion:** `7.0.0-48-generic` (Auskunft des Auftraggebers vom 14.12.2026, `uname -r`). Damit trifft die Prüfung „Kernel 7.0.x meiden“ des Rezepts für Paiton zu; sie zeigt einen Hinweis und blockiert nicht, weil der berichtete Hänger („0 tok/s“) unbelegt ist und die Anleitung von Paiton nur Linux 6.17 als geprüft nennt. Ob Paiton auf diesem Kernel läuft, zeigt der erste Test des Auftraggebers.
- **`cwsr_enable`:** `1` (Auskunft des Auftraggebers vom 14.12.2026). Die laut Steering-Brief nötige Einstellung für Radiance ist damit gesetzt; ob Radiance sie braucht, bleibt unbelegt.
- **GPUs:** zwei Grafikgeräte (Auskunft vom 14.12.2026, `ls -l /dev/dri/by-path/`): `pci-0000:03:00.0` → `card1`, `renderD128`; `pci-0000:7b:00.0` → `card0`, `renderD129`. Die R9700 ist `0000:03:00.0` (`lspci -nn -s 03:00.0` nennt `[1002:7551]`, Auskunft vom 14.12.2026); das andere Gerät ist die Grafik des Prozessors. Die Vorgabe „GPU mit dem ersten Render-Gerät“ trifft damit die R9700. Folge: Die Nummern von `card*` und `renderD*` laufen gegenläufig, und Vorlagen müssen die Karte der genutzten GPU selbst finden (CMD-009/AK3).

Offene Vorgaben, die erst nach Messung am Zielrechner festgelegt werden:

| Vorgabe | Vorläufig | Hängt ab von |
|---|---|---|
| gleichzeitige Anfragen (`max-num-seqs`) für Radiance | 4, weil die Bildschirme an der GPU hängen (Wert des Briefs, nicht gemessen) | Messung |
| Speicherreserve der GPU und Datentyp des KV-Zwischenspeichers | keine Vorgabe; wegen der Bildschirme an der GPU eher knapp zu wählen | Messung |
| bevorzugte Engine für das Ziel des festen Modellnamens | Radiance, bis Paiton stabil läuft (E-030, 14.12.2026) | Kernelversion, Messung |
| Schwere der Prüfungen `cwsr_enable` und Kernel | „Hinweis" | Beleg an Dokumentation oder Rechner (E-015) |

## Offen

- Ob Paiton auf Kernel 7.0.0-48 Token erzeugt.
- Messwerte für die offenen Vorgaben.
