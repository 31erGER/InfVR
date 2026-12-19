// Kleine vollständige Welt für Tests der neuen Oberfläche (src/ui): zwei Engines, zwei Templates
// und ein Standard-Template, ein Modell im Katalog, eingeschalteter Modell-Endpunkt. Tests
// ändern `world` vor dem Öffnen.
import type { AppSettings, GatewayStatus, ServerPreset, Telemetry } from '../lib/types';
import type { Handler } from './backend';
import { RpcFailure } from './backend';

export function preset(id: string, name: string, alias: string, extra: Partial<ServerPreset> = {}): ServerPreset {
  return {
    id,
    name,
    engine_id: 'e1',
    settings: { model_ref: '/m/Qwen3-8B', model_entry: 'c1', values: { '--port': 8001 }, env: {}, raw_extra: [], secret_env: {} },
    schema_version_snapshot: '1.0.0',
    updated_at: '',
    aliases: alias ? [alias] : [],
    default_for_model: false,
    single_model: false,
    ...extra,
  } as ServerPreset;
}

const engine = (id: string, name: string) => ({ id, name, kind: 'mock', program: `/opt/${id}/engine`, detected_version: '1.0.0', fingerprint: id, default_env: {}, origin: { kind: 'external' } });
const param = (name: string, kind: string, def: unknown, help: string) => ({ name, aliases: [], value_type: { kind }, default: def, help, deprecated: false });
const entry = (name: string, basic = true) => ({ key: name, section: '', name, priority: 1, basic, is_new: false });

export const schema = {
  schema: {
    source: 'introspection',
    sections: [{ key: '', repeatable: false, params: [param('--port', 'integer', 8000, 'Port des Servers.'), param('--host', 'string', null, 'Adresse.'), param('--max-model-len', 'integer', null, 'Kontextlänge.')] }],
  },
  from_cache: true,
  version: '1.0.0',
  changes: null,
  grouping: {
    warnings: [],
    groups: [
      { id: 'network', title: 'Netz', params: [entry('--port'), entry('--host')] },
      { id: 'memory', title: 'Speicher', params: [entry('--max-model-len')] },
    ],
  },
};

export function makeWorld() {
  return {
    settings: {
      interface: 'new',
      appearance: 'dark',
      gateway_enabled: true,
      gateway_port: 8788,
      gateway_fixed_name: 'local-default',
      gateway_active_name: 'active',
      gateway_drain_s: 60,
      gateway_load_s: 600,
      gateway_min_hold_s: 0,
      gateway_retry_after: false,
      gateway_autostart: false,
      gateway_max_body_mib: 256,
      gateway_allowed_origins: [],
      setup_guide: 'hidden',
      update_search: 'denied',
      ring_lines: 5000,
      session_logs: false,
      log_sessions_kept: 20,
      stall_after_s: 60,
      stall_gpu_idle_percent: 5,
      stall_restart: false,
      stall_restart_window_s: 600,
      gpu_release_tolerance_mib: 512,
      gpu_release_wait_s: 30,
      gpu_release_on_timeout: 'fail',
      download_dir: '',
      download_reserve_gb: 10,
      template_dir: '',
      engine_model_dirs: {},
    } as unknown as AppSettings,
    presets: [preset('p1', 'Langer Kontext', 'qwen3-8b'), preset('p2', 'Viele Anfragen', 'qwen3-parallel', { engine_id: 'e2' })],
    standards: [{ preset: preset('s1', 'Qwen ausgewogen', 'qwen-standard'), model: 'Qwen3-8B', model_name: 'qwen-standard', taken_by: null, purpose: 'Für lange Gespräche.', checked: false, source: 'Vorlage', notes: [] }],
    updates: [] as unknown[],
    gateway: { enabled: true, address: 'http://127.0.0.1:8788/v1', error: null, locked: false, running: 1, waiting: 2, models: [], history: [], state: { kind: 'idle' } } as unknown as GatewayStatus,
    telemetry: { samples: 1, notes: [], gpus: [{ index: 0, vendor: 'amd', name: 'Testkarte', vram_used_bytes: 8 * 1024 ** 3, vram_total_bytes: 32 * 1024 ** 3, utilization_pct: 63, temperature_c: 52, power_w: 144 }] } as unknown as Telemetry,
    throughput: { available: true, tokens_per_s: 180, metric: 'tokens_total', note: null } as unknown,
    /** Antwort auf das Speichern; ein Fehler lässt die Eingaben stehen */
    saveError: null as string | null,
    /** Antwort auf `system.check`, wenn ein Test die Systemprüfung öffnet */
    systemCheck: null as unknown,
  };
}
export type World = ReturnType<typeof makeWorld>;

export function handlerFor(world: () => World): Handler {
  return (method, params) => {
    const w = world();
    const settings = () => ({ settings: { ...w.settings }, estimate: null, describe_ring: 'etwa 1 MB' });
    switch (method) {
      case 'settings.get':
        return settings();
      case 'settings.set':
        if (params.key === 'stall_after_s' && params.value < 5) throw new RpcFailure({ kind: 'bad_request', message: 'stall_after_s: 5 bis 3600' });
        (w.settings as Record<string, unknown>)[params.key] = params.value;
        return settings();
      case 'settings.reset':
        return settings();
      case 'engines.list':
        return [engine('e1', 'vLLM stabil'), engine('e2', 'vLLM Nightly')];
      case 'engines.updates':
        return w.updates;
      case 'engines.schema':
        return schema;
      case 'presets.list':
        return { groups: [{ model: 'Qwen3-8B', entry: 'c1', presets: structuredClone(w.presets) }], errors: [], standards: structuredClone(w.standards) };
      case 'presets.save': {
        if (w.saveError) throw new RpcFailure({ kind: 'bad_request', message: w.saveError });
        const i = w.presets.findIndex((p) => p.id === params.preset.id);
        if (i >= 0) w.presets[i] = params.preset;
        else w.presets.push(params.preset);
        return params.preset;
      }
      case 'presets.delete':
        w.presets = w.presets.filter((p) => p.id !== params.id);
        return {};
      case 'presets.check':
        return [];
      case 'command.preview':
        return { line: 'engine serve /m/Qwen3-8B --port 8001', segments: [{ kind: 'program', text: 'engine serve' }, { kind: 'model', text: '/m/Qwen3-8B' }, { kind: 'flag', text: '--port' }, { kind: 'value', text: '8001' }], config_file: null, endpoint_url: '' };
      case 'vram.estimate':
      case 'catalog.estimate':
        return { reason: 'unbekannt', estimate: null };
      case 'guards.list':
      case 'recipes.list':
      case 'events.list':
        return [];
      case 'gateway.status':
        return w.gateway;
      case 'gateway.target':
        return { fixed_name: w.settings.gateway_fixed_name, active_name: 'active', target: { id: 'p1', name: 'Langer Kontext' }, target_missing: false };
      case 'telemetry.read':
        return w.telemetry;
      case 'server.throughput':
        return w.throughput;
      case 'catalog.list':
        return {
          items: [
            {
              name: 'Qwen3-8B',
              entry: { id: 'c1', location: { kind: 'path', path: '/m/Qwen3-8B' }, origin: { kind: 'manual' }, tags: [], added_at: '' },
              state: 'present',
              facts: { formats: ['hf-ordner'], size_bytes: 16e9, architecture: 'Qwen3', max_context: 40960, dtype: null, quantization: null, weight_files: 2, modified: null, fingerprint: '', problems: [] },
              source: 'Modellordner',
              engines: [{ engine_id: 'e1', name: 'vLLM stabil', kind: 'mock', usable: true }],
              preset_count: 2,
              last_used: null,
              running: false,
            },
          ],
          sources: [],
          scan: { running: false, visited: 0, found: 0, current: null, skipped: [], finished_at: null, cancelled: false },
          file_error: null,
          total_bytes: 16e9,
          hidden: [],
          formats: [{ id: 'hf-ordner', title: 'Hugging-Face-Ordner' }],
        };
      case 'folders.get':
        return { models: '/m', models_chosen: true, templates: '/t', templates_chosen: false, template_count: 2, templates_suggested: null, engines: [] };
      case 'secrets.list':
        return { store: 'Schlüsselbund', persistent: true, secrets: [] };
      case 'system.info':
        return { version: '0.2.0', build: '0708cdf', mode: 'server', container: false };
      case 'system.check':
        return w.systemCheck;
      default:
        return null;
    }
  };
}
