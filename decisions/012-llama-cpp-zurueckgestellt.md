# E-012 — llama.cpp mit Vulkan wird als dritte Engine zurückgestellt

- **Datum:** 13.12.2026
- **Status:** ersetzt durch E-040
- **Entschieden von:** Auftraggeber (Vorschlag von Claude, bestätigt am 13.12.2026)
- **Betrifft:** ENG-031, DL-010; CLAUDE.md („Kein Vulkan im MVP"); Spec v1.10 §11

## Anlass

Der Steering-Brief nennt `llama-server` aus llama.cpp mit Vulkan als wahlweise dritte Engine, samt geteilter GGUF-Dateien, deren zweiter Teil per Verknüpfung bereitgestellt wird.

## Entscheidung

Der Adapter für llama.cpp und die Verknüpfung geteilter GGUF-Dateien werden als Requirements aufgenommen (ENG-031, DL-010), aber mit Priorität KANN und in Phase 13 nach den übrigen Arbeiten der Nachsteuerung. Die mitgelieferte Empfehlungsliste enthält bis dahin keine Einträge dafür.

## Begründung

- Der Brief selbst nennt die Engine „optional".
- Sie wäre eine dritte Form der Konfiguration neben vLLM und Radiance; CLAUDE.md schließt Vulkan für das MVP aus.
- Paiton und Radiance decken die drei Arbeitslasten des Briefs ab. Ein Adapter, der nur als Rückfall dient, sollte die Phasen 9 bis 11 nicht verlängern.
- GGUF-Downloads ohne Engine, die sie lädt, wären in der Liste irreführend.

## Verworfene Alternativen

- **Sofort mitbauen:** mehr Umfang in Phase 10 ohne Nutzen für die Hauptlast.
- **Ganz streichen:** Der Brief nennt sie ausdrücklich; als KANN bleibt sie sichtbar.

## Folgen

- Alle Angaben des Briefs zu llama.cpp (Vulkan mit RADV, kein ROCm auf der R9700, keine teilweise Auslagerung, Dateinamen und Größen der GGUF-Dateien) sind ungeprüft und werden erst geprüft, wenn ENG-031 angegangen wird.
- Die allgemeinen Bausteine der Phase 10 (Container-Laufzeit, Empfehlungsliste, Vorlagen) sind so gebaut, dass eine dritte Engine ohne Änderung der Kernlogik hinzukommt (ENG-004).
