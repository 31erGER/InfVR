# E-040 — llama.cpp wird als dritte Engine aufgenommen

- **Datum:** 17.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Aufnahme, Vulkan als Empfehlung); Einzelheiten von Claude
- **Betrifft:** ENG-031, DL-010, ENG-005, MDL-018, CMD-009; Spec v1.12 §8; `backlog.md`; CLAUDE.md („Kein Vulkan im MVP"); löst E-012 ab und den Punkt llama.cpp aus E-029

## Anlass

Auf dem Zielrechner liegen viele GGUF-Modelle. InfVR zählt sie seit E-038, aber keine Engine liest sie. Der Auftraggeber hat den Eintrag aus dem Backlog freigegeben.

## Entscheidung

1. `llama-server` aus llama.cpp wird eine mitgelieferte Engine (ENG-031, jetzt Phase 13).
2. Bezogen wird sie als veröffentlichtes Image von ggml-org, in zwei Varianten: **Vulkan** (empfohlen) und **ROCm**. „Kein Vulkan im MVP" gilt damit nicht mehr für llama.cpp.
3. Die Empfehlung über alle Engines hinweg bleibt Radiance (E-030).

Einzelheiten (Claude):

- Das mitgelieferte Template gilt für jedes GGUF-Modell. Es lagert alle Schichten auf die GPU aus (`n-gpu-layers = "all"`) und schaltet die Kennzahlen ein; die Kontextlänge bleibt ungesetzt, llama.cpp passt sie an den freien Speicher an.
- Kann ein Teil des Modells auf der CPU landen, sagt das ein Hinweis vor dem Start. Er verhindert nichts, denn teilweises Auslagern kann Absicht sein.
- Der Container erhält die Geräte, die die Anleitung nennt: für Vulkan Render- und Card-Gerät der gewählten GPU, für ROCm `/dev/kfd` und das Render-Gerät.
- Eine lokal installierte `llama-server` lässt sich wie jede Engine registrieren. Einen Bezug ohne Container gibt es nicht: Fertige Pakete erscheinen nur als tägliche Vorabversionen.
- DL-010 (Verknüpfung der zweiten Teildatei) bleibt zurückgestellt. `llama-server` findet die weiteren Teile neben der ersten Datei selbst, und die Empfehlungsliste nennt keine GGUF-Dateien.

## Begründung

- Zu laden sind für Vulkan 322 MB, für ROCm 7,8 GB. Das Image für Vulkan bringt den Treiber Mesa (RADV) mit, das für ROCm ist auch für `gfx1201`, also die R9700, gebaut.
- Die Angabe des Steering-Briefs, auf der R9700 gehe kein ROCm, ist damit widerlegt (`.devops/rocm.Dockerfile`, gelesen am 17.12.2026). Welche Variante schneller ist, zeigt erst der Zielrechner.
- Der Container-Weg hält das Versprechen, keine Systempakete zu installieren, und die bestehenden Bausteine (E-009) reichen dafür.

## Verworfene Alternativen

- **Nur ROCm:** 24-mal so groß, ohne belegten Vorteil.
- **Fertige Pakete statt Image:** Es gibt sie nur als tägliche Vorabversionen; was sie auf dem Rechner voraussetzen, nennt die Anleitung nicht.
- **Router-Modus von llama-server** (mehrere Modelle in einem Server): Den Wechsel steuert der Modell-Endpunkt (GW-002); zwei Stellen dafür wären eine zu viel.

## Folgen

- ENG-031 ist MUSS in Phase 13, Spec v1.12 §8 beschreibt die Anbindung; E-012 ist ersetzt.
- Kernlogik: getrennte Übergabe negativer Werte, Namensliste mit Komma, Platzhalter `{card}`, Einhängen aller Teile eines geteilten Modells.
- GGUF-Repositories im Hugging-Face-Cache bleiben ungenutzt; wählbar sind Dateien aus Modellordnern.

## Offen

- Nur auf dem Zielrechner prüfbar: ob beide Images die R9700 finden, ob alle Schichten ausgelagert werden, Geschwindigkeit, Freigabe des GPU-Speichers beim Wechsel, große, geteilte und multimodale Modelle.
