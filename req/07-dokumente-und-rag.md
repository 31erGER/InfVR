# 07 — Dokumente im Chat (RAG)

Präfix `RAG`. Verwendung angehängter Dokumente als Wissensquelle. Die Referenz kennt nur Anhänge je Chat; dauerhafte Wissensbasen oder Ordnerindizierung sind nicht belegt.

Quellenbasis: <https://lmstudio.ai/docs/app/basics/rag>, Quelltext des eingebauten Plugins `lmstudio/rag-v1` (<https://lmstudio.ai/lmstudio/rag-v1>), Release Notes 0.3.0, UI-Texttabelle.

### RAG-001 — Dokumente anhängen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Dokumente per Dateiauswahl oder Drag-and-drop an eine Chat-Nachricht anhängen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine PDF-, DOCX-, TXT- oder CSV-Datei angehängt und eine Frage gesendet wird, DANN bezieht die Antwort Inhalte der Datei ein.
  - AK2: WENN ein anderes Textformat angehängt wird, DANN wird es als Klartext gelesen.
  - AK3: WENN Dokumente im Chat vorhanden sind, DANN zeigt die GUI deren Anzahl an.
- **Quelle:** https://lmstudio.ai/docs/app/basics/rag · https://lmstudio.ai/blog/lmstudio-v0.3.0

### RAG-002 — Grenzen für Anhänge
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS die Anhänge einer Nachricht die zulässige Anzahl oder Gesamtgröße überschreiten, MUSS die GUI das Anhängen mit einer Meldung ablehnen, die die Grenze nennt.
- **Akzeptanzkriterien:**
  - AK1: WENN mehr Dateien als zulässig gewählt werden, DANN wird keine Datei angehängt und die Meldung nennt die Höchstzahl.
  - AK2: WENN die Gesamtgröße die Grenze übersteigt, DANN nennt die Meldung die Höchstgröße.
- **Details:** Referenzwerte: 5 Dateien je Nachricht, 30 MB gesamt; aktueller Stand *(unbestätigt)*.
- **Quelle:** UI-Texttabelle (onboarding.json, chat.json) · https://lmstudio.ai/blog/lmstudio-v0.3.0

### RAG-003 — Wahl zwischen Volltext und Abruf
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN Dokumente angehängt sind, MUSS das System anhand ihrer Tokenzahl und des freien Kontexts entscheiden, ob der vollständige Inhalt in den Prompt eingefügt oder nur relevante Abschnitte abgerufen werden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN Dokumente, deren Tokenzahl zusammen mit der Frage höchstens 70 % des freien Kontexts beträgt, DANN wird der vollständige Inhalt eingefügt.
  - AK2: GEGEBEN größere Dokumente, DANN werden nur abgerufene Abschnitte eingefügt.
  - AK3: GEGEBEN eine Folgenachricht ohne neue Anhänge in einem Chat mit früheren Dokumenten, DANN wird stets der Abruf verwendet.
  - AK4: SOLANGE die Entscheidung läuft, zeigt die GUI einen Status.
- **Details:** Formel der Referenz: `verfügbar = ⌊freier Kontext × 0,7 × (1 − belegter Anteil)⌋`, Tokenzählung mit dem Tokenizer des geladenen Modells.
- **Quelle:** https://lmstudio.ai/docs/app/basics/rag · https://lmstudio.ai/lmstudio/rag-v1/files/src/promptPreprocessor.ts

### RAG-004 — Einfügen des Volltexts
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN der Volltext verwendet wird, MUSS das System den Inhalt jeder Datei mit deren Namen eindeutig abgegrenzt vor die Benutzerfrage stellen.
- **Akzeptanzkriterien:**
  - AK1: WENN zwei Dateien angehängt sind, DANN sind im Prompt beide Inhalte je mit Dateiname markiert und die Benutzerfrage folgt danach.
- **Quelle:** https://lmstudio.ai/lmstudio/rag-v1/files/src/promptPreprocessor.ts

### RAG-005 — Abruf relevanter Abschnitte
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN der Abruf verwendet wird, MUSS das System die Dokumente in Abschnitte zerlegen, Embeddings bilden und die zur Frage ähnlichsten Abschnitte in den Prompt einfügen.
- **Akzeptanzkriterien:**
  - AK1: WENN abgerufen wird, DANN werden höchstens so viele Abschnitte eingefügt wie das eingestellte Abruflimit.
  - AK2: WENN die Ähnlichkeit eines Abschnitts unter der eingestellten Schwelle liegt, DANN wird er nicht eingefügt.
  - AK3: FALLS kein Abschnitt die Schwelle erreicht, DANN wird das Modell angewiesen mitzuteilen, dass nichts Relevantes gefunden wurde.
  - AK4: SOLANGE verarbeitet wird, zeigt die GUI je Datei die Phasen Laden, Zerlegen, Einbetten mit Fortschritt.
- **Details:** Abruflimit 1–10 (Default 3); Schwelle 0–1 (Default 0,5); Zerlegung rekursiv, Abschnitt 512 Tokens, Überlappung 100.
- **Quelle:** https://lmstudio.ai/lmstudio/rag-v1/files/src/config.ts · SDK-Schema

### RAG-006 — Mitgeliefertes Embedding-Modell
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS ein Embedding-Modell mitliefern, sodass der Abruf ohne zusätzlichen Download funktioniert.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine frische Installation ohne Netz und ein geladenes LLM, WENN ein großes Dokument angehängt wird, DANN funktioniert der Abruf.
- **Details:** Referenz: `nomic-embed-text-v1.5` (GGUF).
- **Quelle:** https://lmstudio.ai/lmstudio/rag-v1/files/src/promptPreprocessor.ts

### RAG-007 — Quellenangaben
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN Abschnitte abgerufen wurden, MUSS die GUI sie als Quellenangaben an der Antwort anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN abgerufen wurde, DANN zeigt die GUI die Zahl gefundener Quellen und zu jeder den Dateinamen und den Textauszug.
- **Quelle:** https://lmstudio.ai/lmstudio/rag-v1/files/src/promptPreprocessor.ts

### RAG-008 — Einsicht in den aufbereiteten Prompt
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS zwischen der ursprünglichen Benutzernachricht und der um Dokumentinhalte ergänzten Fassung umschalten lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN umgeschaltet wird, DANN ist der vollständige an das Modell gesendete Nachrichtentext sichtbar.
  - AK2: Die aufbereitete Fassung ist nicht bearbeitbar.
- **Quelle:** UI-Texttabelle (chat.json)

### RAG-009 — Lokale Verarbeitung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Dokumente ausschließlich lokal parsen, einbetten und durchsuchen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN keine Netzverbindung, WENN ein Dokument angehängt und befragt wird, DANN funktioniert der Vorgang vollständig.
  - AK2: WENN ein Dokument verarbeitet wird, DANN entsteht kein ausgehender Netzwerkverkehr.
- **Abhängigkeiten:** NFR-001
- **Quelle:** https://lmstudio.ai/docs/app/offline

### RAG-010 — Austauschbarer Dokumentparser
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS den verwendeten Dokumentparser wählbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN in den Runtime-Einstellungen ein anderer installierter Parser gewählt wird, DANN wird er für nachfolgend angehängte Dokumente verwendet.
- **Quelle:** UI-Texttabelle (developer.json)

### RAG-011 — RAG als austauschbarer Verarbeitungsschritt
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Dokumentverarbeitung MUSS als Prompt-Vorverarbeiter über dieselbe Plugin-Schnittstelle realisiert sein, die auch Dritten offensteht.
- **Akzeptanzkriterien:**
  - AK1: WENN der eingebaute Vorverarbeiter deaktiviert wird, DANN werden Anhänge nicht mehr automatisch in den Prompt eingefügt.
  - AK2: WENN ein anderer Vorverarbeiter installiert und aktiviert wird, DANN übernimmt er die Verarbeitung.
- **Abhängigkeiten:** PLG-003
- **Quelle:** https://lmstudio.ai/docs/typescript/plugins/prompt-preprocessor
