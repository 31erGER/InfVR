# Requirements

Dieser Ordner ist die Eingangsgröße für spec-getriebene Entwicklung: Jede Anforderung ist atomar, eindeutig identifiziert, testbar formuliert und auf eine Quelle rückführbar, sodass daraus ohne Rückfragen eine Spezifikation, ein Plan und Tasks abgeleitet werden können.

Er hat zwei Ebenen:

| Ebene | Dateien | Rolle |
|---|---|---|
| **Spec** | [`../spec/infvr-v1.0.md`](../spec/infvr-v1.0.md), [`../spec/infvr-v1.1-aenderungen.md`](../spec/infvr-v1.1-aenderungen.md) | Requirements- und Architekturspezifikation des Auftraggebers (Draft v1.0) und die abgenommenen Änderungen dazu (v1.1). Legen Umfang, Architektur, Datenmodell und Phasen fest; v1.1 geht v1.0 vor. Dazu als Entwürfe [`v1.2`](../spec/infvr-v1.2-modellkatalog.md) (Modellkatalog), [`v1.3`](../spec/infvr-v1.3-inbetriebnahme.md) (Inbetriebnahme), [`v1.4`](../spec/infvr-v1.4-installationswege.md) (Installationswege), [`v1.5`](../spec/infvr-v1.5-engine-verwaltung.md) (Engines verwalten), [`v1.6`](../spec/infvr-v1.6-modellwechsel.md) (Modellwechsel auf Anfrage), [`v1.7`](../spec/infvr-v1.7-oberflaechenstil.md) (Oberflächenstil) und zur Nachsteuerung vom 13.12.2026 [`v1.8`](../spec/infvr-v1.8-nachsteuerung.md) (Rahmen, Web zuerst, Phasen 9 bis 13), [`v1.9`](../spec/infvr-v1.9-steuerungsebene.md) (Steuerungsebene), [`v1.10`](../spec/infvr-v1.10-container-engines-und-downloads.md) (Engines im Container, Empfehlungsliste, Downloads) und [`v1.11`](../spec/infvr-v1.11-steuerschnittstelle-und-oberflaeche.md) (Steuerschnittstelle und Ansichten). |
| **Entscheidungen** | [`../decisions/`](../decisions/index.md) | Jede Entscheidung als eigene Datei mit Status; Vorschläge, die der Auftraggeber noch bestätigen muss, sind dort gekennzeichnet (DEV-008). |
| **Zielprodukt** | [18](18-zielprodukt-engine-launcher.md) | **Verbindlich.** Die Spec als einzeln testbare Requirements mit stabilen IDs, Akzeptanzkriterien und Phase; dazu eine Liste der Abweichungen, Lücken und Risiken. |
| **Abgleich** | [19](19-zielabgleich.md) | Ordnet jeden Referenzbereich dem Ziel zu: ersetzt, Sache der Engine, sinngemäß, entfällt. |
| **Referenz** | 00–17 | Funktionsumfang von **LM Studio** (Inference Engine, lokaler Server, Desktop-GUI). Nachschlagewerk und Ideenvorrat, kein Auftrag. |

Stand der Recherche: **2026-12-04**. Quellen der Referenz sind die offizielle LM-Studio-Dokumentation, der Blog/Changelog und die öffentlichen Repositories der Organisation `lmstudio-ai`; Quellen des Zielprodukts sind die Spec, `CLAUDE.md`, `REQUEST_TO_SPEC.md`, Präzisierungen des Auftraggebers und die Dokumentation der Engines.

**Pflege:** Ändert sich die Spec, wird Datei 18 nachgezogen (Zuordnungstabelle Spec → Requirements dort am Anfang). Datei 18 darf die Spec präzisieren und Lücken benennen, ihr aber nicht widersprechen.

## Aufbau

| Datei | Präfix | Inhalt |
|---|---|---|
| [00-kontext-und-glossar.md](00-kontext-und-glossar.md) | – | Referenzstand, Abgrenzung, Quellenlage, offene Punkte, Glossar |
| [01-app-und-oberflaeche.md](01-app-und-oberflaeche.md) | `APP` | Navigation, UI-Modi, Sprache, Themes, Updates, Datenablage |
| [02-chat.md](02-chat.md) | `CHAT` | Unterhaltungen, Nachrichten, Anhänge, Reasoning, Darstellung, Suche, Export |
| [03-modellsuche-und-download.md](03-modellsuche-und-download.md) | `DISC` | Katalogsuche, Variantenwahl, Download-Manager |
| [04-modellverwaltung.md](04-modellverwaltung.md) | `MOD` | Lokaler Bestand, Verzeichnisstruktur, Voreinstellungen je Modell |
| [05-modell-laden-und-ressourcen.md](05-modell-laden-und-ressourcen.md) | `LOAD` | Laden/Entladen, GPU und Speicher, Speicherschutz, spekulatives Dekodieren, Parallelität |
| [06-inferenzparameter-und-presets.md](06-inferenzparameter-und-presets.md) | `INF`, `PRE` | Sampling, Kontextüberlauf, strukturierte Ausgabe, Reasoning, Prompt-Template, Presets |
| [07-dokumente-und-rag.md](07-dokumente-und-rag.md) | `RAG` | Dokumentanhänge, Volltext vs. Abruf, Quellenangaben |
| [08-tools-mcp-und-plugins.md](08-tools-mcp-und-plugins.md) | `MCP`, `PLG` | MCP-Host, Tool-Bestätigung, Plugin-System |
| [09-server-und-betrieb.md](09-server-und-betrieb.md) | `SRV` | Server, Authentifizierung, JIT/TTL, Parallelität, Headless, Logs |
| [10-openai-kompatible-api.md](10-openai-kompatible-api.md) | `OAI` | `/v1/models`, Chat Completions, Tools, Embeddings, Responses |
| [11-native-rest-api.md](11-native-rest-api.md) | `API` | `/api/v1/chat`, Streaming-Ereignisse, serverseitige Tools, Modellverwaltung |
| [12-weitere-kompatible-apis.md](12-weitere-kompatible-apis.md) | `ANT`, `DEC` | Anthropic-kompatibler Endpunkt, Entscheidungsmodelle |
| [13-cli.md](13-cli.md) | `CLI` | Kommandozeile |
| [14-sdk.md](14-sdk.md) | `SDK` | TypeScript- und Python-SDK |
| [15-runtimes-und-hardware.md](15-runtimes-und-hardware.md) | `RT`, `HW` | Engine-Pakete, Kompatibilität, Hardware-Erkennung |
| [16-hub-und-geraeteverbund.md](16-hub-und-geraeteverbund.md) | `HUB`, `VMOD`, `LINK` | Teilen von Artefakten, virtuelle Modelle, entfernte Geräte |
| [17-nichtfunktionale-anforderungen.md](17-nichtfunktionale-anforderungen.md) | `NFR` | Offline-Betrieb, Datenschutz, Sicherheit, Plattformen, Konsistenz |
| [18-zielprodukt-engine-launcher.md](18-zielprodukt-engine-launcher.md) | `ENG`, `PROC`, `FLAG`, `CMD`, `TERM`, `RES`, `MDL`, `SMK`, `GW`, `START`, `UI`, `DEV`, `DIST`, `DL`, `CTL` | **Zielprodukt:** Engine-Anbindung und -Verwaltung, Prozesssteuerung, Parameter-Oberfläche, Presets, Terminalausgabe, Telemetrie, Modell-Cache und Modellkatalog, Smoke-Test, Modell-Endpunkt mit festem Modellnamen und Leitplanken, Inbetriebnahme, Auslieferung und Installationswege, Empfehlungsliste und Downloads, Steuerschnittstelle |
| [19-zielabgleich.md](19-zielabgleich.md) | – | Zuordnung der Referenz (01–17) zum Zielprodukt |
| [index.md](index.md) | – | Erzeugte Gesamtliste aller IDs mit Priorität, Engine-Bezug und Status |

Stand: siehe [index.md](index.md).

### Index und Prüfung

`index.md` wird aus den Requirement-Dateien erzeugt und nicht von Hand gepflegt:

```powershell
pwsh req/_tools/build-index.ps1
```

Das Skript prüft dabei: eindeutige IDs, Pflichtfelder (Priorität, Engine-Bezug, Status, Anforderungssatz, mindestens ein Akzeptanzkriterium, Quelle) und dass jede referenzierte ID existiert. Bei Verstößen endet es mit Exit-Code 1. Es ist nach jeder Änderung am Katalog auszuführen.

## ID-Schema

`<PRÄFIX>-<NNN>`, z. B. `CHAT-012`. IDs sind stabil: Sie werden nie neu vergeben oder umnummeriert. Entfällt eine Anforderung, bleibt der Eintrag mit Status `verworfen` stehen. Neue Anforderungen bekommen die nächste freie Nummer ihres Präfixes.

## Requirement-Template

```markdown
### <ID> — <Kurztitel>
- **Priorität:** MUSS | SOLL | KANN  ·  **Engine-Bezug:** neutral | llama.cpp | MLX  ·  **Status:** Entwurf
- **Anforderung:** <ein Satz nach EARS-Muster>
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN <Vorbedingung> WENN <Auslöser> DANN <beobachtbares Ergebnis>
  - AK2: …
- **Details:** <Parameter, Wertebereiche, Defaults, Formate — nur wo nötig>
- **Abhängigkeiten:** <IDs>
- **Quelle:** <URL>
```

`Details` und `Abhängigkeiten` sind optional, alle anderen Felder Pflicht. Akzeptanzkriterien werden als `<ID>/AK<n>` referenziert, z. B. `SRV-020/AK3`.

### Formulierungsregeln

Die Anforderungssätze folgen EARS (Easy Approach to Requirements Syntax):

| Muster | Form |
|---|---|
| Ubiquitär | Das System MUSS `<Verhalten>`. |
| Ereignisgesteuert | WENN `<Auslöser>`, MUSS das System `<Verhalten>`. |
| Zustandsgesteuert | SOLANGE `<Zustand>`, MUSS das System `<Verhalten>`. |
| Optionales Merkmal | WO `<Merkmal vorhanden>`, MUSS das System `<Verhalten>`. |
| Fehlerfall | FALLS `<unerwünschte Bedingung>`, MUSS das System `<Verhalten>`. |

- Ein Requirement beschreibt genau **ein** beobachtbares Verhalten. „und" im Anforderungssatz ist ein Hinweis, dass geteilt werden sollte.
- Beschrieben wird das **Was**, nicht das Wie. Technologie- und Architekturentscheidungen gehören in die Spec.
- Akzeptanzkriterien sind so formuliert, dass sie sich direkt in Tests übersetzen lassen (GEGEBEN/WENN/DANN).
- „Das System" meint das zu bauende Produkt als Ganzes; wo eine Teilkomponente gemeint ist, wird sie benannt (GUI, Server, CLI, SDK).

### Attribute

- **Priorität** in der Referenz (01–17) ist ein *Vorschlag* und spiegelt, wie zentral die Funktion in LM Studio ist:
  `MUSS` = Kernfunktion, ohne die das Produkt nicht als LM-Studio-Äquivalent gilt · `SOLL` = verbreitet genutzte Erweiterung · `KANN` = Rand- oder Ökosystemfunktion. Sie sagt nichts über die Geltung für das Zielprodukt; dafür ist Datei 19 maßgeblich.
  Im Zielprodukt (18) gilt: in Spec oder `CLAUDE.md` gefordert = `MUSS`, dort als optional bezeichnet = `SOLL`, Abgeleitetes nach Einschätzung.
- **Phase** (nur Datei 18) nennt die Phase des Phasenplans der Spec (§7), in der die Anforderung vollständig nachweisbar wird: 1–3 bilden das MVP, 4 bis 8 sind Ausbaustufen (Modellkatalog, Installationswege und Inbetriebnahme, Engine-Verwaltung, Modell-Endpunkt, Oberflächenstil), 9 folgt danach.
- **Engine-Bezug** kennzeichnet, ob das Verhalten unabhängig von der Inference Engine ist (`neutral`) oder an eine konkrete Engine gebunden ist (Referenz: `llama.cpp`, `MLX`; Zielprodukt: `vLLM`, `Radiance`). Das Zielprodukt soll engine-neutral sein; ein Engine-Bezug dort ist die begründete Ausnahme.
- **Status:** `Entwurf` → `abgestimmt` → `spezifiziert` → `umgesetzt` → `verifiziert`; daneben `verworfen` (gilt nicht mehr) und `zurückgestellt` (bewusst auf später verschoben, nicht Teil der laufenden Phasen).
- **Quelle:** Fundstelle in der LM-Studio-Dokumentation. Angaben, die sich nicht aus offizieller Quelle belegen ließen, sind mit `(unbestätigt)` markiert.

## Spec-getriebener Arbeitsablauf

1. **Auswählen** — Die Requirements der anstehenden Phase (siehe [index.md](index.md), „Zielprodukt nach Phase") werden in zusammenhängenden Gruppen gewählt und auf `abgestimmt` gesetzt. Punkte aus „Abweichungen, Lücken und Risiken" in Datei 18, die die Gruppe betreffen, werden vorher geklärt.
2. **Spezifizieren** — Wo die Spec für die Gruppe nicht genau genug ist, wird sie ergänzt oder ein Detaildokument unter `spec/` angelegt, das jede betroffene ID referenziert und Entwurfsentscheidungen festhält. Wo Datei 19 auf die Referenz verweist, dient diese als Vorlage für Details.
3. **Planen** — Die Spec wird in Tasks zerlegt; jeder Task nennt die IDs, die er erfüllt.
4. **Testen, dann umsetzen (TDD)** — Jedes Akzeptanzkriterium (`<ID>/AK<n>`) wird zuerst zu einem fehlschlagenden Test, der die Kennung trägt; danach folgt die Implementierung (DEV-003). Ein Requirement gilt als `verifiziert`, wenn alle seine AKs durch Tests abgedeckt und grün sind.
5. **Rückführen** — Tests, Commits und Spec-Abschnitte referenzieren die Requirement-ID; so bleibt die Kette Quelle → Requirement → Spec → Task → Test nachvollziehbar.

Änderungen am Katalog erfolgen nur über die Requirement-Dateien selbst; Specs dürfen Anforderungen präzisieren, aber nicht stillschweigend abändern.
