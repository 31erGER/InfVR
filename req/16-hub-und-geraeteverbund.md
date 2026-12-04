# 16 — Hub, virtuelle Modelle, Geräteverbund

Präfixe `HUB` (Online-Dienst zum Teilen von Artefakten), `VMOD` (Modell-Definitionen in `model.yaml`) und `LINK` (LM Link: entfernte Modelle über einen privaten Geräteverbund). Alle Funktionen dieser Datei setzen einen Online-Dienst voraus und sind für den rein lokalen Betrieb entbehrlich.

Quellenbasis: <https://lmstudio.ai/docs/app/presets>, <https://lmstudio.ai/docs/app/modelyaml>, <https://lmstudio.ai/docs/lmlink>, <https://lmstudio.ai/docs/cli/develop-and-publish>, Repository `lmstudio-ai/lmstudio-js`.

## Hub

### HUB-001 — Artefakte beziehen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS im Hub veröffentlichte Artefakte anhand ihres Bezeichners `owner/name` herunterladen und lokal verfügbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein öffentliches Artefakt bezogen wird, DANN ist keine Anmeldung nötig.
  - AK2: WENN ein Preset bezogen wird, DANN steht es in der Presetauswahl; WENN eine Modell-Definition bezogen wird, DANN erscheint das Modell in der Modellliste.
  - AK3: FALLS der Bezeichner nicht existiert oder nicht dem Muster entspricht, DANN wird dies gemeldet.
- **Details:** Artefakttypen: `preset`, `plugin`, `model`, `skill`. Bezeichner: Kleinbuchstaben, Ziffern, Bindestriche; `owner/name`.
- **Abhängigkeiten:** CLI-018, CLI-040
- **Quelle:** https://lmstudio.ai/docs/app/presets/import · https://github.com/lmstudio-ai/lmstudio-js/blob/main/packages/lms-shared-types/src/ArtifactManifest.ts

### HUB-002 — Artefakte veröffentlichen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS ein lokales Artefakt als neue Revision im Hub veröffentlichen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein angemeldeter Benutzer, WENN veröffentlicht wird, DANN entsteht eine neue Revision mit fortlaufender Nummer und frühere Revisionen bleiben erhalten.
  - AK2: WENN der Name eines Artefakts geändert und veröffentlicht wird, DANN entsteht ein neues Artefakt.
  - AK3: FALLS der Benutzer für den angegebenen Eigentümer keine Schreibrechte hat, DANN wird die Veröffentlichung abgelehnt.
- **Abhängigkeiten:** CLI-041, HUB-010
- **Quelle:** https://lmstudio.ai/docs/cli/develop-and-publish/push

### HUB-003 — Preset aus der GUI veröffentlichen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS ein lokales Preset mit Name, Beschreibung und Sichtbarkeit im Hub veröffentlichen.
- **Akzeptanzkriterien:**
  - AK1: WENN veröffentlicht wurde, DANN ist das Preset als veröffentlicht gekennzeichnet und über einen Link teilbar.
  - AK2: WENN die Sichtbarkeit „privat" gewählt ist, DANN ist das Preset für andere Konten nicht abrufbar.
- **Details:** Sichtbarkeiten: öffentlich, privat, organisationsintern. In der Referenz als Vorschau gekennzeichnet.
- **Abhängigkeiten:** PRE-001
- **Quelle:** https://lmstudio.ai/docs/app/presets/publish

### HUB-004 — Änderungen an veröffentlichten Presets hochladen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein veröffentlichtes Preset lokal geändert und gespeichert wurde, MUSS die GUI das Hochladen als neue Revision anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN lokale Änderungen vorliegen, DANN erscheint eine Schaltfläche zum Hochladen; nach dem Hochladen existiert eine neue Revision.
- **Quelle:** https://lmstudio.ai/docs/app/presets/push

### HUB-005 — Neueste Revision abrufen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS für eigene und importierte Presets die neueste Revision aus dem Hub abrufen.
- **Akzeptanzkriterien:**
  - AK1: WENN keine neuere Revision existiert, DANN meldet die GUI, dass das Preset aktuell ist.
  - AK2: FALLS lokale ungespeicherte Änderungen vorliegen, DANN warnt die GUI vor dem Überschreiben.
  - AK3: FALLS lokale und entfernte Änderungen kollidieren, DANN bietet die GUI eine feldweise Auflösung an.
- **Quelle:** https://lmstudio.ai/docs/app/presets/pull

### HUB-006 — Import per Hub-URL
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN im Importdialog eine Hub-URL eingefügt wird, MUSS die GUI das zugehörige Preset herunterladen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine gültige URL eines öffentlichen Presets eingefügt wird, DANN steht das Preset danach zur Auswahl.
- **Quelle:** https://lmstudio.ai/docs/app/presets/import

### HUB-010 — Konto und Organisationen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Anmeldung an einem Hub-Konto über den Browser erlauben und das Veröffentlichen unter Organisationen ermöglichen, in denen das Konto Schreibrechte hat.
- **Akzeptanzkriterien:**
  - AK1: WENN die Anmeldung gestartet wird, DANN öffnet sich der Browser und nach Erfolg zeigt die Anwendung das angemeldete Konto.
  - AK2: WENN als Eigentümer eines Artefakts eine Organisation gesetzt ist, DANN wird unter dieser veröffentlicht.
  - AK3: WENN abgemeldet wird, DANN sind die lokalen Anmeldedaten entfernt.
- **Abhängigkeiten:** CLI-038
- **Quelle:** https://lmstudio.ai/docs/cli/develop-and-publish/login · https://lmstudio.ai/blog/free-for-work

## Virtuelle Modelle

### VMOD-001 — Modell-Definition
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Modelle über eine deklarative Definitionsdatei beschreiben können, die einen eigenen Modellschlüssel mit einem oder mehreren Basismodellen verbindet, ohne Gewichte zu enthalten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Definition mit `model: publisher/name` und einem lokal vorhandenen Basismodell, DANN erscheint ein Modell unter diesem Schlüssel und ist ladbar.
  - AK2: WENN die Basis auf eine andere Definition verweist, DANN wird die Kette aufgelöst.
  - AK3: FALLS die Definition fehlerhaft ist, ein Basismodell fehlt oder ein Zirkelbezug besteht, DANN wird das Modell als fehlerhaft mit Ursache ausgewiesen.
- **Details:** Referenz: `model.yaml` mit `model` und `base` (Liste konkreter Quellen `{key, sources:[{type:"huggingface", user, repo}]}` oder Verweis auf ein virtuelles Modell). Spezifikation: <https://modelyaml.org>. In der Referenz als Entwurf gekennzeichnet.
- **Quelle:** https://lmstudio.ai/docs/app/modelyaml

### VMOD-002 — Mehrere Quellen je Modell
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO eine Definition mehrere Basismodelle in verschiedenen Formaten oder Varianten nennt, MUSS das System die zur Hardware und zu den installierten Engines passende Quelle wählen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Definition mit je einer Quelle für zwei Formate, WENN nur für eines eine Engine installiert ist, DANN wird diese Quelle zum Download angeboten.
- **Abhängigkeiten:** MOD-023
- **Quelle:** https://lmstudio.ai/docs/app/modelyaml

### VMOD-003 — Metadaten überschreiben
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Eine Definition MUSS die angezeigten Metadaten des Modells überschreiben können, ohne dessen Verhalten zu ändern.
- **Akzeptanzkriterien:**
  - AK1: WENN `metadataOverrides` Fähigkeiten wie Bildeingabe, Reasoning oder Tool-Nutzung setzt, DANN zeigen Liste und API diese Kennzeichen.
- **Details:** Felder: `domain`, `architectures`, `compatibilityTypes`, `paramsStrings`, `minMemoryUsageBytes`, `contextLengths`, `vision`, `reasoning`, `trainedForToolUse`.
- **Quelle:** https://lmstudio.ai/docs/app/modelyaml

### VMOD-004 — Eingebaute Konfiguration und Zusatzfelder
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Eine Definition MUSS Standardwerte für Lade- und Inferenzparameter sowie eigene Einstellfelder mit definierter Wirkung mitliefern können.
- **Akzeptanzkriterien:**
  - AK1: WENN `config.operation` eine Temperatur setzt, DANN ist sie Standard für Vorhersagen mit diesem Modell.
  - AK2: WENN `config.load` eine Kontextlänge setzt, DANN ist sie Standard beim Laden.
  - AK3: WENN ein Zusatzfeld mit der Wirkung „Template-Variable setzen" deklariert ist, DANN erscheint es als Einstellfeld und steuert die Variable.
- **Details:** Feldtypen: boolesch, Text, Auswahl, Zahl. Wirkungen: Template-Variable setzen; Systemprompt voran- oder nachstellen.
- **Abhängigkeiten:** INF-050
- **Quelle:** https://lmstudio.ai/docs/app/modelyaml · https://github.com/lmstudio-ai/lmstudio-js/blob/main/packages/lms-shared-types/src/VirtualModelDefinition.ts

## Geräteverbund (LM Link)

### LINK-001 — Privater Geräteverbund
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Geräte desselben Kontos zu einem privaten, Ende-zu-Ende-verschlüsselten Verbund zusammenschließen, über den Modelle eines Geräts von einem anderen genutzt werden können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN zwei Geräte mit demselben angemeldeten Konto und aktivem Verbund, DANN sieht jedes Gerät das andere mit Name und Verbindungszustand.
  - AK2: Die Geräte müssen dafür nicht im selben Netz sein und keinen Port ins öffentliche Internet öffnen.
  - AK3: Der vermittelnde Dienst erhält weder Prompts noch Antworten noch Modelllisten.
  - AK4: WENN der Verbund in den Einstellungen deaktiviert wird, DANN ist das Gerät für andere nicht mehr erreichbar.
- **Details:** Seit 0.4.5; technisch auf Tailscale aufgebaut; kostenloser Plan bis 5 Geräte.
- **Abhängigkeiten:** HUB-010, CLI-044
- **Quelle:** https://lmstudio.ai/docs/lmlink · https://lmstudio.ai/docs/lmlink/basics/faq

### LINK-002 — Entfernte Modelle im Modelllader
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO der Verbund aktiv ist, MUSS der Modelllader Modelle entfernter Geräte mit Gerätename anzeigen und mit denselben Bedienelementen laden lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Lader geöffnet wird, DANN sind entfernte Modelle mit Gerätename aufgeführt und nach lokal, entfernt oder allen filterbar.
  - AK2: WENN ein entferntes Modell geladen wird, DANN wird es auf dem entfernten Gerät geladen und ist im lokalen Chat nutzbar.
- **Abhängigkeiten:** LOAD-001
- **Quelle:** https://lmstudio.ai/docs/lmlink/basics/add-device

### LINK-003 — Entfernte Modelle über den lokalen Server
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO der Verbund aktiv ist, MUSS der lokale Server Anfragen an entfernte Modelle über dieselben Endpunkte und Modellschlüssel bedienen wie für lokale Modelle.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein nur auf einem entfernten Gerät vorhandenes Modell, WENN die lokale API es benennt, DANN wird die Anfrage dort ausgeführt und die Antwort lokal gestreamt.
  - AK2: Clients benötigen keine Kenntnis davon, auf welchem Gerät das Modell liegt.
- **Quelle:** https://lmstudio.ai/docs/developer/core/lmlink

### LINK-004 — Bevorzugtes Gerät
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Gerät ein bevorzugtes Gerät festlegen lassen, das verwendet wird, wenn ein Modell auf mehreren Geräten vorhanden ist.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell auf zwei Geräten und ein bevorzugtes Gerät, WENN die API das Modell benennt, DANN wird es auf dem bevorzugten Gerät ausgeführt.
- **Quelle:** https://lmstudio.ai/docs/lmlink/basics/preferred-device

### LINK-005 — Geräteverwaltung
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS die Geräte des Verbunds mit Zustand und Modellen anzeigen und Gerätename sowie Hinzufügen weiterer Geräte anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Gerät gewählt wird, DANN zeigt die GUI dessen Modelle und geladene Instanzen.
  - AK2: FALLS ein Gerät eine inkompatible Version hat, DANN wird dies angezeigt.
  - AK3: WENN ein Gerät ohne GUI beitreten soll, DANN genügen Anmeldung und Aktivierung über die CLI.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.29 · https://lmstudio.ai/changelog/lmstudio-v0.4.7

### LINK-006 — Begrenzung des Zugriffs
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Verbund MUSS entfernten Geräten ausschließlich Zugriff auf Modelle und die Inferenz-API gewähren, nicht auf Betriebssystem oder Dateien.
- **Akzeptanzkriterien:**
  - AK1: WENN ein verbundenes Gerät andere Ports oder Dienste des Zielgeräts anspricht, DANN kommt keine Verbindung zustande.
- **Quelle:** https://lmstudio.ai/docs/lmlink/basics/faq
