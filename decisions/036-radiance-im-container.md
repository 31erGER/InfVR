# E-036 — Radiance läuft in der Vorgabe im Container

- **Datum:** 17.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber
- **Betrifft:** ENG-032, ENG-023; E-021; Spec v1.12 §6; `radiance-recipe.toml`

## Anlass

E-021 stellte die Container-Variante zurück, weil die Optionen nicht belegt waren. Am 17.12.2026 waren `docs/DOCKER.md` und `deploy/compose/tp1.yaml` lesbar, und der Auftraggeber betreibt Radiance auf dem Zielrechner in Docker (`docs/Radiance-auf-Kubuntu-26-einrichten.md`).

## Entscheidung

Das Rezept bekommt die Variante „Container" mit den Optionen der Anleitung; sie ist die empfohlene, wenn die Container-Laufzeit erreichbar ist und GPU-Geräte durchreicht. „Vorgebaut ohne Docker" und „Quellcode" bleiben wählbar. Statt des Netzes des Rechners wird nur der Port des Presets veröffentlicht, und nur die gewählte GPU wird hineingereicht.

## Begründung

Es ist der Weg, den die Entwickler von Radiance beschreiben und der Auftraggeber nutzt; die Grenze für gesperrten Speicher setzt der Container, ohne dass der Rechner umgestellt wird.

## Verworfene Alternativen

- **Netz des Rechners wie in der Anleitung:** öffnet mehr als nötig und widerspricht ENG-025/AK5.
- **Nur noch Container:** Auf Rechnern ohne Docker Engine, etwa mit Docker Desktop, gäbe es dann keinen Weg.

## Folgen

- E-021 ist ersetzt.

## Offen

- Betrieb mit einem einzelnen Render-Gerät statt `/dev/dri` ist erst auf dem Zielrechner zu prüfen.
