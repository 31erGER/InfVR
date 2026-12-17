// „Client verbinden“ (UI-009/AK5): fertige Angaben aus Adresse und Modellnamen.
//
// Pi: Form der models.json wie in tools/pi-lauf.sh, dort gegen Pi 1.10.0 geprüft.
// Paperclip: Umgebungsvariablen nach https://docs.paperclip.ing/reference/adapters/pi/
// (über die Anleitung des Auftraggebers vom 16.12.2026), mit InfVR nicht geprüft.

export type ClientId = 'openai' | 'pi' | 'paperclip';

export interface ClientConfig {
  id: ClientId;
  title: string;
  /** wohin der Text gehört */
  where: string;
  text: string;
  /** was dazu zu wissen ist, samt Prüfstand */
  note: string;
}

const PROVIDER = 'infvr';

/** Anbieter in der Form von Pi; Paperclip verwendet dieselbe. */
function piProviders(address: string, models: string[]) {
  return {
    [PROVIDER]: {
      name: 'InfVR',
      baseUrl: address,
      api: 'openai-completions',
      apiKey: 'keiner',
      models: models.map((id) => ({
        id,
        name: `${id} (InfVR)`,
        cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 },
      })),
    },
  };
}

export function clientConfigs(address: string, models: string[]): ClientConfig[] {
  return [
    {
      id: 'openai',
      title: 'Allgemein',
      where: 'In den Einstellungen des Clients, Schnittstelle „OpenAI-kompatibel“:',
      text: `Adresse (Base URL): ${address}\nModell:             ${models.join('\n                    ')}\nAPI-Schlüssel:      beliebig`,
      note: 'Ein anderer Modellname in der Anfrage genügt, um das Modell zu wechseln. Einen Schlüssel verlangt nur eine Engine, in deren Template einer gesetzt ist.',
    },
    {
      id: 'pi',
      title: 'Pi',
      where: 'In ~/.pi/agent/models.json:',
      text: JSON.stringify({ providers: piProviders(address, models) }, null, 2),
      note: 'Geprüft mit Pi 1.10.0. Hat ein Template weniger Kontext, als Pi annimmt, gehört am Modell „contextWindow“ dazu.',
    },
    {
      id: 'paperclip',
      title: 'Paperclip',
      where: 'Als Umgebungsvariablen des Paperclip-Servers (Adapter „pi_local“):',
      text: [
        `PAPERCLIP_PI_PROVIDERS='${JSON.stringify(piProviders(address, models))}'`,
        `PAPERCLIP_ADAPTER_MODELS='${JSON.stringify({ pi_local: models.map((m) => ({ id: `${PROVIDER}/${m}` })) })}'`,
      ].join('\n'),
      note: 'Form nach der Dokumentation von Paperclip, mit InfVR noch nicht geprüft. Jeder Agent wählt sein Modell; InfVR lädt es, sobald er fragt.',
    },
  ];
}
