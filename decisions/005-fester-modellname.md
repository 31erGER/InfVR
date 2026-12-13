# E-005 — Ein fester Modellname für alle Clients

- **Datum:** 13.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Steering-Brief §1)
- **Betrifft:** GW-016, GW-017, UI-006; GW-007; Spec v1.9 §2

## Anlass

Clients wie Paperclip und Pi sollen weder Engine noch Modell kennen. Der Brief verlangt eine dauerhafte OpenAI-kompatible Adresse und einen festen logischen Namen (`local-default` oder `active`); die Steuerungsebene ersetzt ihn durch den Namen, den die laufende Engine kennt.

## Entscheidung

Der bestehende Modell-Endpunkt (GW-001) bekommt einen festen Modellnamen. Er zeigt auf ein vom Benutzer gewähltes Ziel-Preset. Eine Anfrage mit diesem Namen wird behandelt wie eine Anfrage an das Ziel-Preset; läuft es nicht, wird nach den bestehenden Regeln gewechselt (GW-004). In der Anfrage wird nur das Feld `model` ersetzt.

## Begründung

Der Modell-Endpunkt leistet das Wechseln, Warten und Durchleiten bereits. Es fehlt nur ein Name, der nicht an einem Preset hängt, und eine Einstellung, wohin er zeigt.

## Verworfene Alternativen

- **Clients nennen weiter Preset-Namen:** Dann muss jeder Client umgestellt werden, wenn Engine oder Modell wechseln. Genau das soll entfallen.
- **Ein eigener, zweiter Endpunkt nur für den festen Namen:** ein zweiter Port ohne Mehrwert.

## Folgen

- Preset-Namen (GW-003) bleiben daneben nutzbar; der feste Name darf mit keinem davon zusammenfallen.
- Wer ein anderes Preset von Hand startet, ändert das Ziel nicht; die nächste Anfrage mit dem festen Namen wechselt zurück. Die Oberfläche zeigt das später an und bietet an, das Ziel umzusetzen (UI-006).

## Einzelheiten

Vorschläge von Claude, vom Auftraggeber am 13.12.2026 bestätigt:

- **Zwei Namen mit verschiedener Bedeutung.** `local-default` meint das Ziel-Preset und kann einen Wechsel auslösen (GW-016). `active` meint den gerade laufenden Server, löst nie einen Wechsel aus und antwortet mit 503, wenn keiner läuft (GW-017). Der Brief nennt beide Namen als Beispiele für einen; die Trennung macht aus dem „oder" zwei nützliche Fälle.
- **Port.** Der Brief nennt `http://127.0.0.1:8000/v1` als Beispiel. Die Vorgabe bleibt 8788: Radiance und der Paiton-Starter verwenden selbst 8000 als Vorgabe (an deren Anleitungen geprüft am 13.12.2026), der Endpunkt würde mit der Engine zusammenstoßen. Der Port ist einstellbar.
- **Antworten bleiben unverändert.** Das Feld `model` in der Antwort trägt weiter den Namen der Engine, nicht den festen Namen.
