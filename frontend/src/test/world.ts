// Kleine vollständige Welt für Tests der neuen Oberfläche (src/ui): zwei Engines, zwei Templates
// und ein Standard-Template, ein Modell im Katalog, eingeschalteter Modell-Endpunkt. Tests
// ändern `world` vor dem Öffnen.
import type { AnalyticsSummary, AppSettings, GatewayStatus, RequestRecord, ServerInspection, ServerPreset, Telemetry } from '../lib/types';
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
      { id: 'network', title: 'Netz', hint: '', params: [entry('--port'), entry('--host')] },
      { id: 'memory', title: 'Speicher', hint: '', params: [entry('--max-model-len')] },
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
      recommendations_url: 'https://raw.githubusercontent.com/31erGER/InfVR/main/crates/adapters/assets/empfehlungen.toml',
      analytics_retention_days: 90,
      analytics_include_usage: false,
    } as unknown as AppSettings,
    presets: [preset('p1', 'Langer Kontext', 'qwen3-8b'), preset('p2', 'Viele Anfragen', 'qwen3-parallel', { engine_id: 'e2' })],
    standards: [{ preset: preset('s1', 'Qwen ausgewogen', 'qwen-standard'), model: 'Qwen3-8B', model_name: 'qwen-standard', taken_by: null, purpose: 'Für lange Gespräche.', checked: false, source: 'Vorlage', notes: [] }],
    updates: [] as unknown[],
    gateway: { enabled: true, address: 'http://127.0.0.1:8788/v1', error: null, locked: false, running: 1, waiting: 2, models: [], history: [], state: { kind: 'idle' } } as unknown as GatewayStatus,
    telemetry: { samples: 1, notes: [], gpus: [{ index: 0, vendor: 'amd', name: 'Testkarte', vram_used_bytes: 8 * 1024 ** 3, vram_total_bytes: 32 * 1024 ** 3, utilization_pct: 63, temperature_c: 52, power_w: 144 }] } as unknown as Telemetry,
    throughput: { available: true, tokens_per_s: 180, metric: 'tokens_total', note: null } as unknown,
    context: { available: true, min_tokens: 100000, max_tokens: 100000, slots: 1, source: '/slots', note: null } as unknown,
    kvCache: { available: false, kv_bytes: null, kv_tokens: null, source: null, note: 'Die Engine meldet keine KV-Cache-Belegung' } as unknown,
    /** Antwort auf das Speichern; ein Fehler lässt die Eingaben stehen */
    saveError: null as string | null,
    /** Antwort auf `system.check`, wenn ein Test die Systemprüfung öffnet */
    systemCheck: null as unknown,
    analyticsSummary: {
      range: '7d',
      model_filter: null,
      generated_at_ms: 1_766_304_000_000,
      available_models: ['Langer Kontext', 'Viele Anfragen'],
      overview: {
        requests: 12,
        ok_requests: 11,
        error_requests: 1,
        aborted_requests: 0,
        rejected_requests: 0,
        prompt_tokens: 4800,
        completion_tokens: 1600,
        cached_tokens: 1200,
        reasoning_tokens: 240,
        draft_accepted: 120,
        draft_proposed: 160,
        draft_acceptance_avg: 0.75,
        mean_acceptance_length_avg: 2.0,
        cache_hit_pct: 25.0,
        ttft_avg_ms: 210,
        ttft_p50_ms: 190,
        ttft_p95_ms: 380,
        tps_avg: 64.5,
        tps_p50: 66.0,
        tps_p95: 79.2,
        duration_avg_ms: 2400,
        queue_wait_avg_ms: 15,
        switches: 2,
        switch_avg_ms: 4200,
        stalls: 0,
        stall_restarts: 0,
        guard_triggers: 1,
        active_runtime_s: 3600,
        energy_wh: 185.5,
        power_avg_w: 185.5,
        power_max_w: 245.0,
        vram_peak_bytes: 24 * 1024 ** 3,
        temp_peak_c: 69,
        gpu_util_avg_pct: 72,
      },
      buckets: [
        { bucket_ms: 1_766_217_600_000, label: '2025-12-20', requests: 5, errors: 0, prompt_tokens: 2000, completion_tokens: 700, cached_tokens: 500, tps_avg: 62.0, energy_wh: 80.0, gpu_util_avg: 68 },
        { bucket_ms: 1_766_304_000_000, label: '2025-12-21', requests: 7, errors: 1, prompt_tokens: 2800, completion_tokens: 900, cached_tokens: 700, tps_avg: 67.0, energy_wh: 105.5, gpu_util_avg: 75 },
      ],
      models: [
        { preset_name: 'Langer Kontext', engine_kind: 'radiance', requests: 10, errors: 0, prompt_tokens: 4000, completion_tokens: 1400, cached_tokens: 1200, ttft_p50_ms: 180, tps_p50: 68.0, runtime_s: 3000, energy_wh: 150.0 },
        { preset_name: 'Viele Anfragen', engine_kind: 'vllm', requests: 2, errors: 1, prompt_tokens: 800, completion_tokens: 200, cached_tokens: 0, ttft_p50_ms: 340, tps_p50: 52.0, runtime_s: 600, energy_wh: 35.5 },
      ],
      hardware: {
        gpu_util_avg: 72,
        gpu_util_max: 98,
        vram_avg_bytes: 20 * 1024 ** 3,
        vram_max_bytes: 24 * 1024 ** 3,
        vram_total_bytes: 32 * 1024 ** 3,
        temp_avg_c: 62,
        temp_max_c: 69,
        power_avg_w: 185.5,
        power_max_w: 245.0,
        energy_wh: 185.5,
        sample_seconds: 3600,
      },
    } as AnalyticsSummary,
    analyticsRecent: [
      {
        at_ms: 1_766_303_900_000,
        model_alias: 'qwen3-8b',
        preset_id: 'p1',
        preset_name: 'Langer Kontext',
        engine_kind: 'radiance',
        path: '/v1/chat/completions',
        client: 'paperclip',
        request_kind: 'chat_tools',
        tool_count: 12,
        stream: true,
        status: 200,
        outcome: 'ok',
        queue_wait_ms: 12,
        ttft_ms: 185,
        duration_ms: 1900,
        prompt_tokens: 420,
        completion_tokens: 140,
        cached_tokens: 120,
        reasoning_tokens: 20,
        reasoning_effort: 'high',
        draft_accepted: 8,
        draft_proposed: 10,
        draft_acceptance_rate: 0.8,
        mean_acceptance_length: 2.0,
        tokens_per_s: 71.5,
      },
    ] as RequestRecord[],
    serverInspection: {
      infvr_process: {
        pid: 1001,
        name: 'infvr-server',
        rss_bytes: 24 * 1024 ** 2,
        anon_bytes: 14 * 1024 ** 2,
        file_bytes: 10 * 1024 ** 2,
        shmem_bytes: 0,
        locked_bytes: 0,
        threads: 8,
        process_count: 1,
      },
      engine_process: {
        pid: 2002,
        name: 'InfVR',
        rss_bytes: 12 * 1024 ** 3,
        anon_bytes: 11.8 * 1024 ** 3,
        file_bytes: 20 * 1024 ** 2,
        shmem_bytes: 100 * 1024 ** 2,
        locked_bytes: 0,
        threads: 64,
        process_count: 1,
      },
      files: [
        { path: '/m/Qwen3-8B.rad', kind: 'model', size_bytes: 18 * 1024 ** 3, source: 'Modell-Datei (geladen)' },
        { path: '/run/user/1000/infvr/server.yaml', kind: 'config', size_bytes: 640, source: 'Erzeugte Engine-Konfiguration' },
      ],
      explanation: 'InfVR selbst nutzt nur ca. 24 MiB RAM. Die 12.0 GiB belegt der laufende Engine-Prozess (größtenteils Arbeitsspeicher-Puffer wie Host-Pools, Prefix-Cache, Checkpoints, Aktivierungspuffer und GPU-Treiber).',
    } as ServerInspection,
  };
}
export type World = ReturnType<typeof makeWorld>;

export function handlerFor(world: () => World): Handler {
  return (method, params) => {
    const w = world();
    const settings = () => ({ settings: { ...w.settings }, estimate: null, describe_ring: 'etwa 1 MB', analytics_storage_bytes: 2048 });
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
      case 'server.context':
        return w.context;
      case 'server.kv_cache':
        return w.kvCache;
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
      case 'analytics.summary':
        return {
          ...w.analyticsSummary,
          range: params?.range ?? '7d',
          model_filter: params?.model ?? null,
        };
      case 'analytics.recent':
        return w.analyticsRecent;
      case 'analytics.export':
        return {
          filename: `infvr-statistik-${params?.range ?? 'all'}.${params?.format ?? 'json'}`,
          mime: params?.format === 'csv' ? 'text/csv;charset=utf-8' : 'application/json;charset=utf-8',
          content: params?.format === 'csv' ? 'at_ms,model_alias\n1,qwen3-8b\n' : '{"requests":[]}',
        };
      case 'analytics.reset':
        w.analyticsSummary = {
          ...w.analyticsSummary,
          overview: {
            ...w.analyticsSummary.overview,
            requests: 0,
            ok_requests: 0,
            error_requests: 0,
            aborted_requests: 0,
            rejected_requests: 0,
            prompt_tokens: 0,
            completion_tokens: 0,
            cached_tokens: 0,
            reasoning_tokens: 0,
            switches: 0,
            active_runtime_s: 0,
            energy_wh: 0,
          },
          buckets: [],
          models: [],
          hardware: { ...w.analyticsSummary.hardware, energy_wh: 0, sample_seconds: 0 },
        };
        w.analyticsRecent = [];
        return true;
      case 'server.inspect':
        return w.serverInspection;
      default:
        return null;
    }
  };
}
