import { describe, expect, it } from 'vitest';
import { clientConfigs } from './clients';

const address = 'http://127.0.0.1:8788/v1';
const [openai, pi, paperclip] = clientConfigs(address, ['qwen4', 'glm']);

describe('Client verbinden', () => {
  it('UI-009/AK5: Adresse und alle Modellnamen für jeden OpenAI-kompatiblen Client', () => {
    expect(openai.text).toContain(address);
    expect(openai.text).toContain('qwen4');
    expect(openai.text).toContain('glm');
  });

  it('UI-009/AK5: models.json für Pi in der geprüften Form', () => {
    const p = JSON.parse(pi.text).providers.infvr;
    expect(p).toMatchObject({ baseUrl: address, api: 'openai-completions', apiKey: 'keiner' });
    expect(p.models.map((m: { id: string }) => m.id)).toEqual(['qwen4', 'glm']);
    // ohne cost.* lehnt Pi den Eintrag ab (tools/pi-lauf.sh)
    expect(p.models[0].cost).toEqual({ input: 0, output: 0, cacheRead: 0, cacheWrite: 0 });
    expect(pi.note).toContain('Geprüft mit Pi 1.10.0');
  });

  it('UI-009/AK5: zwei Umgebungsvariablen für Paperclip, als ungeprüft gekennzeichnet', () => {
    const [providers, models] = paperclip.text.split('\n').map((l) => JSON.parse(l.slice(l.indexOf("'") + 1, -1)));
    expect(paperclip.text).toMatch(/^PAPERCLIP_PI_PROVIDERS='.*'\nPAPERCLIP_ADAPTER_MODELS='.*'$/);
    expect(providers.infvr.baseUrl).toBe(address);
    expect(models).toEqual({ pi_local: [{ id: 'infvr/qwen4' }, { id: 'infvr/glm' }] });
    expect(paperclip.note).toContain('nicht geprüft');
  });
});
