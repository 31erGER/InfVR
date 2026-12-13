# E-011 — GPU-Speicher wird vor dem nächsten Start geprüft; Stillstand wird erkannt

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Steering-Brief §2, §3 A, §5 Nr. 4)
- **Betrifft:** PROC-014, GW-022; GW-004, RES-003; Spec v1.9 §5, §6

## Anlass

Der Zielrechner hat eine GPU mit 32 GB. Der Brief verlangt: Beim Wechsel wird die laufende Engine beendet, die Freigabe des GPU-Speichers wird geprüft, erst dann startet die nächste. Außerdem soll ein Wächter erkennen, wenn Anfragen offen sind, die Engine aber nichts liefert und die GPU unbeschäftigt ist.

## Entscheidung

- **Freigabe.** Bisher galt ein Wechsel als sicher, sobald der alte Prozess beendet war (GW-004/AK2). Künftig wartet der Dienst zusätzlich, bis der belegte GPU-Speicher wieder bei der Belegung vor dem Start der alten Engine liegt, zuzüglich einer Toleranz (PROC-014).
- **Stillstand.** Der Modell-Endpunkt meldet einen Stillstand, wenn alle offenen Anfragen länger als eine Frist keine Daten von der Engine erhalten haben und die GPU in dieser Zeit unbeschäftigt war (GW-022). In der Vorgabe wird nur gemeldet; ein selbsttätiger Neustart ist einschaltbar.

## Begründung

- Wie schnell der Speicher nach dem Ende einer Engine frei ist, war bisher als ungeprüft geführt (`req/18`, Abweichung 20). Die Prüfung macht den Wechsel davon unabhängig.
- Die Belegung vor dem Start als Bezugswert berücksichtigt, dass eine GPU, die auch den Bildschirm treibt, nie ganz leer ist.
- Die Auslastung der GPU unterscheidet einen Stillstand von einer langen Eingabe, die noch verarbeitet wird.

## Verworfene Alternativen

- **Feste Wartezeit nach dem Stopp:** entweder zu kurz oder unnötig lang.
- **Feste Schwelle in MiB:** passt nicht zugleich zu Rechnern mit und ohne Bildschirm an der GPU.
- **Stillstand allein aus der Zeit ohne Antwort:** würde lange Eingaben (bis 262 000 Token laut Brief) als Stillstand melden.

## Folgen

- Der Dienst fragt die Telemetrie in zwei Fällen ab, ohne dass eine Oberfläche verbunden ist: beim Warten auf die Freigabe und solange eine Anfrage auffällig lange schweigt (Ausnahme zu RES-003/AK7).
- Ohne ermittelbare Werte entfällt die Prüfung der Freigabe mit einem Vermerk; nichts wird blockiert.

## Offen

Die Vorgaben sind als Ausgangswerte bestätigt (Auftraggeber, 13.12.2026) und am Zielrechner zu messen: Toleranz 512 MiB, Wartefrist 30 s, bei Ablauf der Frist schlägt der Start fehl (umstellbar auf „trotzdem starten"); Stillstand nach 60 s ohne Daten bei höchstens 5 % Auslastung; höchstens ein selbsttätiger Neustart in 10 Minuten.
