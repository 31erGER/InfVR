# E-015 — Umgang mit ungeprüften Angaben des Steering-Briefs

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026); wendet die Regel aus CLAUDE.md an, Angaben zu Engines zu prüfen und Ungeprüftes zu kennzeichnen
- **Betrifft:** ENG-029, ENG-030, CMD-009, GW-019, GW-020, DL-001; Spec v1.8 §6

## Anlass

Der Steering-Brief enthält viele Angaben zu Engines, Modellen und zum Kernel: Image-Namen und Marken, Dateinamen und Größen, Parameterwerte, Sampling-Vorgaben, Fehlerbilder. Eine Stichprobe an den Anleitungen am 13.12.2026 hat Übereinstimmungen und Abweichungen ergeben (Liste in Spec v1.8 §6).

## Entscheidung

1. Keine Angabe des Briefs wird ungeprüft als Tatsache übernommen. In Requirements und Specs steht bei jeder, ob und woran sie geprüft ist.
2. In den Datendateien (E-008) trägt jede Angabe ihre Quelle und einen Vermerk „geprüft" oder „ungeprüft". Die Abfrage und später die Oberfläche zeigen den Vermerk.
3. Eine ungeprüfte Prüfung des Rechners hat höchstens die Schwere „Hinweis" und blockiert nichts (ENG-030/AK3).
4. Wo eine Anleitung dem Brief widerspricht, gilt die Anleitung; die Abweichung steht in Spec v1.8 §6.
5. Mitgelieferte Vorlagen und Regelsätze mit ungeprüften Werten sind als vorläufig gekennzeichnet und werden nie stillschweigend angewandt: Der Benutzer wählt sie.

## Begründung

Der Brief stammt aus einem Gespräch mit einem anderen Sprachmodell. Drei der geprüften Angaben standen so nicht in den Anleitungen: Paiton wird über ein eigenes Startprogramm im Image gestartet und nicht über `vllm serve`, der dortige Vorgabewert für die Gewichte ist 3 Bit und nicht 4 Bit, und der Wert `fp16` für den KV-Zwischenspeicher von Radiance kommt in dessen Hilfeausgabe nicht vor. Die Prüfung `cwsr_enable` und der Hinweis auf Kernel 7.0.x sind in keiner der gelesenen Anleitungen belegt; würden sie den Start blockieren, wäre ein lauffähiger Rechner womöglich ausgesperrt.

## Verworfene Alternativen

- **Alles übernehmen und auf dem Zielrechner sehen, was nicht stimmt:** Fehler zeigten sich erst spät und mit echter GPU.
- **Alles erst prüfen, dann schreiben:** Ein Teil ist nur am Zielrechner oder mit einem Image von über 40 GB prüfbar.

## Folgen

- Die Liste der geprüften und ungeprüften Angaben wird in Spec v1.8 §6 geführt und bei jeder Prüfung fortgeschrieben.
- Vor der Umsetzung eines Rezepts, einer Vorlage oder eines Regelsatzes werden dessen Angaben an Dokumentation oder Installation geprüft, soweit das ohne Zielrechner geht.
