# E-009 — Engines im Container: gesteuert über die Kommandozeile der Laufzeit, vom Rechner aus

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026); dass Engines im Container laufen, verlangt der Steering-Brief §2 und §3
- **Betrifft:** ENG-025 bis ENG-029, DIST-019, START-007; ENG-010; Spec v1.10 §2

## Anlass

Der Brief sieht die Engines als Container vor (Paiton, Radiance), die Steuerungsebene läuft direkt auf dem Rechner. Bisher startet InfVR nur lokal installierte Programme; der Container als Laufzeit der Engine war nach dem MVP eingeplant (ENG-010).

## Entscheidung

1. Eine Installation trägt eine **Laufzeit**: „lokal" oder „Container". Der Container-Teil von ENG-010 wird nach Phase 10 vorgezogen (ENG-025).
2. InfVR steuert die Container-Laufzeit über ihr **Kommandozeilenprogramm** (`docker`, wählbar `podman`): `run`, `stop`, `rm`, `ps`, `pull`, `image inspect`. Es spricht nicht selbst mit dem Socket der Laufzeit.
3. Der gestartete `run`-Prozess ist der überwachte Prozess; seine Ausgabe ist die Terminalausgabe. Der Container trägt einen festen Namen und eine Marke des Dienstes, damit Reste eines früheren Laufs gefunden und entfernt werden.
4. Der Dienst, der Container-Engines startet, läuft **auf dem Rechner** (`infvr-server` ohne Container, DIST-019). Aus dem Container-Image von InfVR heraus werden keine Engine-Container gestartet; die Systemprüfung sagt das.

## Begründung

- Das Kommandozeilenprogramm ist bei jedem vorhanden, der Container nutzt, braucht keine weitere Bibliothek im Programm und lässt sich für Tests durch ein simuliertes Programm ersetzen, wie die simulierte Engine.
- Start, Stopp und Ausgabe sehen für die Kernlogik aus wie bei einem lokalen Prozess; Zustandsmodell und Vermittler bleiben unverändert.
- Den Socket der Laufzeit in den Container von InfVR zu reichen, gäbe diesem Container die Rechte des Rechners.

## Verworfene Alternativen

- **Schnittstelle des Sockets direkt ansprechen:** zusätzliche Abhängigkeit, an Docker gebunden, schwerer zu simulieren.
- **Startskripte der Anbieter als lokales Programm ausführen** (etwa `run-qwen4-35b.sh` von Paiton): Name, Marken und Stopp des Containers lägen dann beim Skript; InfVR könnte den Container nicht sicher zuordnen und beenden.
- **Engine-Container aus dem InfVR-Container starten:** siehe Punkt 4.

## Folgen

- Das Container-Image von InfVR bleibt für das Ausprobieren und für Engines, die darin installiert werden (bisheriger Weg). Für den Zielrechner mit Container-Engines ist der Server-Modus ohne Container der Hauptweg.
- Docker Desktop unter Linux führt Container in einer virtuellen Maschine ohne die Gerätedateien der GPU aus (beobachtet am 10.12.2026, `docs/fehlersuche.md`); die Systemprüfung weist darauf hin (START-007/AK2). InfVR installiert die Laufzeit nie selbst.
- Für Paiton bildet InfVR den Befehl des Startskripts des Anbieters nach; die Übereinstimmung wird gegen dessen Ausgabe mit `--dry-run` geprüft (ENG-029/AK5).

## Offen

- Ob der Container sicher endet, wenn der `run`-Prozess ein Signal erhält oder der Dienst unerwartet endet, ist an der eingesetzten Laufzeit zu belegen (ENG-025/AK4).
