# E-026 — Ansichten der Phase 11 ohne vorab abgenommenen Entwurf

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, Ansichten am 14.12.2026 an den Bildschirmfotos abgenommen)
- **Betrifft:** UI-006 bis UI-008; Spec v1.11 §1, §3; `design/`

## Anlass

Spec v1.11 §1 sieht vor, den Aufbau der Ansichten der Phase 11 vor Beginn als Entwurf in `design/` zu zeichnen und vom Auftraggeber abnehmen zu lassen, wie bei Phase 8. Der Auftraggeber ist abwesend und hat angewiesen, selbstständig mit Phase 11 fortzufahren.

## Entscheidung

- Die Ansichten entstehen ohne vorab abgenommenen Entwurf, im Aufbau der Reihe D und im Stil nach Entwurf E1 (Spec v1.7, UI-001 bis UI-005), aus vorhandenen Bausteinen der Oberfläche.
- Umschalter für das Ziel (UI-006) als Kachel im Rahmen über der Preset-Leiste; „Empfehlungen“ (UI-007) als eigener Reiter; Steuerungsebene (UI-008) im Dashboard (Ereignisse, Durchsatz), im Parameter-Editor (Regelsatz am Preset) und in der Systemprüfung (Tatsachen des Rechners).
- Abgenommen wird nachträglich an Bildschirmfotos in beiden Farbschemata (`tools/bildschirmfotos.sh`), wie bei UI-003/AK5. Was der Auftraggeber anders will, wird danach geändert.

## Begründung

- Die Steuerschnittstelle (CTL-001 bis CTL-003) braucht keinen Entwurf; die Ansichten sind dünn und greifen auf fertige Befehle zu, eine Änderung des Aufbaus ist billig.
- Warten hielte die Phasen 11 und 12 auf, obwohl der Auftraggeber das Fortfahren angewiesen hat.

## Verworfene Alternativen

- **Erst Entwürfe auf der Leinwand zeichnen und auf die Abnahme warten:** entspricht der Spec, hält aber bis zur Rückkehr des Auftraggebers an.

## Folgen

- Spec v1.11 §1 nennt diese Entscheidung als Abweichung.
- Die Abnahme der Ansichten bleibt offen, bis der Auftraggeber die Bildschirmfotos gesehen hat.

## Einzelheiten

- 14.12.2026: Der Auftraggeber hat die Ansichten UI-006 bis UI-008 an den Bildschirmfotos aus `tools/bildschirmfotos.sh` (Stand nach Commit `a7e8948`, beide Farbschemata, drei Breiten) abgenommen und die Übernahme der Phase 12 nach `main` freigegeben (E-027).
