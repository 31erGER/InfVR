import { describe, expect, it } from 'vitest';
import {
  aliasesFromText,
  aliasesText,
  catalogStart,
  deleteWarning,
  durationText,
  gatewayStateText,
  maxOutputTokensOf,
  paramSummary,
  resultText,
} from './gateway';
import type { GatewayStatus, ServerPreset } from './types';

const base: GatewayStatus = {
  enabled: true,
  address: 'http://127.0.0.1:8788/v1',
  error: null,
  state: { kind: 'idle' },
  locked: false,
  running: 0,
  waiting: 0,
  models: [],
  history: [],
};

function preset(name: string, standard = false): ServerPreset {
  return {
    id: name,
    name,
    engine_id: 'e',
    settings: { model_ref: null, values: {}, env: {}, raw_extra: [], secret_env: {} },
    schema_version_snapshot: '',
    updated_at: '',
    default_for_model: standard,
  };
}

describe('Modell-Endpunkt', () => {
  it('GW-012/AK1: Zustand aus, bereit, mit Modell, wechselt mit Stufe, gesperrt', () => {
    expect(gatewayStateText({ ...base, enabled: false, address: null, state: { kind: 'off' } })).toBe('aus');
    expect(gatewayStateText({ ...base, state: { kind: 'off' }, address: null, error: 'Port 8788 ist belegt' })).toBe(
      'nicht verfügbar',
    );
    expect(gatewayStateText(base)).toBe('bereit, kein Modell geladen');
    expect(gatewayStateText({ ...base, state: { kind: 'ready', preset: 'Qwen' } })).toBe('bereit mit „Qwen“');
    expect(gatewayStateText({ ...base, state: { kind: 'switching', to: 'Qwen', stage: 'draining' } })).toBe(
      'wechselt zu „Qwen“ – arbeitet laufende Anfragen ab',
    );
    expect(gatewayStateText({ ...base, state: { kind: 'switching', to: 'Qwen', stage: 'stopping' } })).toContain('beendet');
    expect(gatewayStateText({ ...base, state: { kind: 'switching', to: 'Qwen', stage: 'starting' } })).toContain('lädt');
    expect(gatewayStateText({ ...base, locked: true, state: { kind: 'ready', preset: 'Qwen' } })).toBe(
      'bereit mit „Qwen“ · Wechsel gesperrt',
    );
  });

  it('GW-012/AK2: Dauer und Ergebnis eines Wechsels lesbar', () => {
    expect(durationText(null)).toBe('–');
    expect(durationText(850)).toBe('0,9 s');
    expect(durationText(83_000)).toBe('1 min 23 s');
    expect(resultText({ kind: 'running' })).toBe('läuft');
    expect(resultText({ kind: 'ok' })).toBe('erfolgreich');
    expect(resultText({ kind: 'failed', message: 'Absturz' })).toBe('gescheitert: Absturz');
  });

  it('GW-003/AK1: Aliase als Text, getrennt durch Komma oder Leerraum, ohne Doppelte', () => {
    expect(aliasesFromText(' schnell, coder  coder,,klein ')).toEqual(['schnell', 'coder', 'klein']);
    expect(aliasesFromText('')).toEqual([]);
    expect(aliasesText(['a', 'b'])).toBe('a, b');
    expect(aliasesText(undefined)).toBe('');
  });

  it('CMD-008/AK3: „Starten“ im Katalog nimmt das bevorzugte Template oder verlangt eines', () => {
    const a = preset('A');
    const b = preset('B', true);
    expect(catalogStart([a, b])).toEqual({ kind: 'start', preset: b });
    // ein einziges Template ist eindeutig
    expect(catalogStart([a])).toEqual({ kind: 'start', preset: a });
    const c = preset('C');
    expect(catalogStart([a, c])).toEqual({ kind: 'choose', presets: [a, c] });
    expect(catalogStart([])).toEqual({ kind: 'create' });
  });

  it('CMD-008/AK4: vor dem Löschen des bevorzugten Templates ein Hinweis', () => {
    expect(deleteWarning(preset('A'))).toBe('Template „A“ löschen?');
    expect(deleteWarning(preset('B', true))).toContain('bevorzugte Template');
    expect(deleteWarning({ ...preset('B', true), aliases: ['qwen'] })).toContain('Anfragen nach „qwen“ erreichen danach kein Modell mehr.');
  });

  it('paramSummary: kompakte Kennwerte für Radiance, llama.cpp und Paiton', () => {
    const rad = preset('Qwen3.8');
    rad.settings.values = {
      'models[qwen3.8-27b].max-model-len': 200000,
      'models[qwen3.8-27b].kv-cache-dtype': 'i8',
      'models[qwen3.8-27b].max-num-seqs': 4,
    };
    expect(paramSummary(rad)).toEqual(['200k Kontext', 'KV i8', '4 parallel']);

    const single = preset('Lang');
    single.settings.values = {
      'models[qwen4].max-num-seqs': 1,
      'models[qwen4].ngram-placement': 'ram',
    };
    expect(paramSummary(single)).toEqual(['1 Sitzung', 'N-Gramm ram']);

    const llama = preset('GGUF');
    llama.settings.values = { '--ctx-size': 65536, '--n-gpu-layers': 'all' };
    expect(paramSummary(llama)).toEqual(['66k Kontext', 'GPU all']);

    const paiton = preset('Paiton');
    paiton.settings.values = { '--weights': '4bit', '--kv': 'fp8' };
    expect(paramSummary(paiton)).toEqual(['KV fp8', '4bit']);
  });

  it('maxOutputTokensOf: explizite Begrenzung geht vor, sonst konservativ aus Kontextlänge abgeleitet', () => {
    const rad = preset('Qwen3.8');
    rad.settings.values = { 'models[qwen3.8-27b].max-model-len': 160000 };
    expect(maxOutputTokensOf(rad)).toBe(32768);

    rad.settings.values['models[qwen3.8-27b].max-tokens-cap'] = 24576;
    expect(maxOutputTokensOf(rad)).toBe(24576);

    const small = preset('Klein');
    small.settings.values = { '--ctx-size': 16384 };
    expect(maxOutputTokensOf(small)).toBe(8192);

    const none = preset('Leer');
    expect(maxOutputTokensOf(none)).toBeNull();
  });
});
