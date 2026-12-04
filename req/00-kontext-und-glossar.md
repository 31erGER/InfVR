# 00 — Kontext, Abgrenzung, Glossar

Dieses Dokument enthält keine Anforderungen. Es legt fest, worauf sich der **Referenzkatalog** (Dateien 01–17) bezieht, was bewusst ausgeklammert ist und welche Begriffe verwendet werden. Das zu bauende Produkt steht in `18-zielprodukt-engine-launcher.md`, seine Zuordnung zur Referenz in `19-zielabgleich.md`.

## Referenzstand

| | |
|---|---|
| Referenzprodukt | LM Studio (Desktop-App), <https://lmstudio.ai> |
| Stabile Version | 0.4.29 Build 2 vom 25.11.2026 |
| Beta | 0.4.30 Build 1 |
| Recherchedatum | 04.12.2026 |

## Bestandteile des Referenzprodukts

| Bestandteil | Beschreibung | Requirement-Dateien |
|---|---|---|
| Desktop-App | GUI für Chat, Modellsuche, Modellverwaltung, Server- und Runtime-Verwaltung | 01–08, 15 |
| Lokaler Server | HTTP-Server mit vier API-Familien auf einem Port (Default 1234) | 09–12 |
| Headless-Daemon (`llmster`) | Derselbe Kern ohne GUI, für Server, CI, Cloud | 09 |
| CLI (`lms`) | Steuerung von App und Daemon aus dem Terminal | 13 |
| SDKs | TypeScript und Python | 14 |
| Runtimes | Getrennt versionierte Inference Engines (llama.cpp, MLX, Splash) | 15 |
| Hub | Online-Dienst zum Teilen von Presets, Plugins, Modell-Definitionen | 16 |
| LM Link | Privater, verschlüsselter Geräteverbund für entfernte Modelle | 16 |

## Abgrenzung

Nicht Teil dieses Katalogs:

- **LM Studio Bionic** — separates Agenten-Produkt (seit 16.07.2026) auf derselben Runtime. Berücksichtigt ist nur, was davon in die klassische App zurückwirkt.
- **LM Studio Secure Cloud** und Cloud-Modelle — bezahlter Online-Dienst.
- **Locally** (iOS/iPadOS-Client) — erwähnt nur als Gegenstelle von LM Link.
- **Enterprise-Verwaltung** (SSO, Modell- und MCP-Freigaben, Admin-Konsole) — öffentlich nicht dokumentiert; nur als KANN-Platzhalter in NFR erfasst.
- Unterstützung einzelner Modellfamilien (Chat-Templates, Tool-Formate je Modell). Der Katalog fordert die Mechanismen, nicht die Liste der Modelle.

## Engine-Bezug

LM Studio bindet Modelle über austauschbare Engines an: **llama.cpp** (Format GGUF, alle Plattformen), **MLX** (Apple Silicon) und seit 0.4.25 **Splash** (Apple Silicon ab M3). Viele Lade- und Leistungsparameter existieren nur für eine dieser Engines. Solche Anforderungen sind über das Attribut *Engine-Bezug* gekennzeichnet.

Für ein Produkt mit anderer Ziel-Engine gilt je engine-gebundener Anforderung eine von drei Entscheidungen, die in der Spec festzuhalten ist:

1. **Übernehmen** — die Ziel-Engine bietet dasselbe Konzept.
2. **Abbilden** — das Ziel (z. B. „Speicherbedarf begrenzen") wird mit einem anderen Mechanismus der Ziel-Engine erreicht.
3. **Verwerfen** — das Konzept hat in der Ziel-Engine keine Entsprechung.

Hinweis: Das Konfigurationsschema des offenen LM-Studio-SDK definiert bereits Engine-Bereiche für weitere Engines (u. a. vLLM, OpenVINO, ONNX, transformers); eine Freischaltung in der GUI ist nicht belegt.

## Quellenlage und Vertrauensgrad

- Die offizielle App-Dokumentation hat für mehrere Themen nur Platzhalterseiten (u. a. Lade- und Inferenzparameter, Verzweigen, Runtimes, Tastaturkürzel). Dort stützen sich die Anforderungen auf Release Notes, die offizielle UI-Texttabelle (`lmstudio-ai/localization`) und das Konfigurationsschema des SDK (`lmstudio-js`).
- Einige Dokumentationsseiten sind gegenüber dem Changelog veraltet (z. B. drei UI-Modi statt zwei, „Power User", parallele Anfragen unter MLX „coming soon"). Bei Widerspruch folgt der Katalog dem neueren Changelog.
- Die Recherche las Webseiten über ein zusammenfassendes Abrufwerkzeug. **Exakte Zeichenketten (Feldnamen, Pfade, Defaults) sind vor dem Einfrieren in einer Spec an der genannten Quelle gegenzuprüfen.**
- Nicht aus offizieller Quelle belegte Angaben sind mit *(unbestätigt)* markiert, nur im Quellcode belegte mit *(nur Quellcode)*.

## Offene Punkte aus der Recherche

Folgendes ließ sich nicht aus offiziellen Quellen klären und ist bei Bedarf am laufenden Produkt zu prüfen:

- Standardstufe und Schwellenwerte der Speicherschutzprüfung beim Laden.
- Aktuelle Grenzen für Dokumentanhänge (Anzahl, Größe).
- Pausieren/Fortsetzen und Warteschlange im Download-Manager.
- Umfang der Berechtigungen eines API-Tokens, Tokenformat, Ablauf.
- Aufbewahrung und Löschung serverseitig gespeicherter Chats (`response_id`).
- TLS am lokalen Server (nicht dokumentiert; als nicht vorhanden anzunehmen).
- Grenzen der Anfragewarteschlange, Timeouts, Rate Limiting.
- Strukturierte Ausgabe außerhalb von `/v1/chat/completions`.
- Feldname für Presets in API-Anfragen.
- Installation fremder Plugins aus dem Hub durch Endbenutzer.

## Glossar

| Begriff | Bedeutung |
|---|---|
| Artefakt | Im Hub veröffentlichbare Einheit: Preset, Plugin, Modell-Definition, Skill. |
| Auto-Evict | Beim bedarfsgesteuerten Laden wird das zuvor so geladene Modell entladen. |
| Draft-Modell | Kleines Modell, das beim spekulativen Dekodieren Tokens vorschlägt. |
| Engine / Runtime | Austauschbare Inferenzkomponente; als Paket getrennt von der App versioniert. |
| GGUF | Dateiformat für quantisierte Modelle der Engine llama.cpp. |
| Guardrail (Speicherschutz) | Prüfung vor dem Laden, ob das Modell die Systemressourcen überlastet. |
| Hub | Online-Dienst für Artefakte und Konten. |
| Instanz | Ein geladenes Modell mit eigener Konfiguration und eigenem Bezeichner. |
| JIT-Laden | Ein Modell wird durch die erste Anfrage geladen, die es benennt. |
| KV-Cache | Zwischenspeicher der Attention-Zustände; ermöglicht Wiederverwendung verarbeiteter Prompts. |
| MCP | Model Context Protocol; Standard zur Anbindung externer Tools. |
| Modellschlüssel | Eindeutiger Name eines Modells, `publisher/modell`, optional `@variante`. |
| Preset | Gespeichertes Bündel aus Systemprompt und Inferenzparametern. |
| Quantisierung / Variante | Kompressionsstufe eines Modells (z. B. Q4_K_M); bestimmt Größe und Qualität. |
| Reasoning | Vom Modell getrennt ausgegebener Denkabschnitt vor der eigentlichen Antwort. |
| TTL | Leerlaufzeit, nach der ein geladenes Modell automatisch entladen wird. |
| Virtuelles Modell | Modell-Definition (`model.yaml`), die Basismodelle mit Konfiguration bündelt, ohne Gewichte zu kopieren. |
