<script lang="ts">
  // Einstellungen (D4): Grenzen in Zeilen und Sitzungen, mit erwartetem Bedarf; jede
  // Einstellung einzeln zurücksetzbar; Bereichsfehler nennen den Bereich (RES-006).
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { AppSettings } from '../lib/types';

  interface Response {
    settings: AppSettings;
    describe_ring: string;
  }

  let current = $state<Response | null>(null);
  let errors = $state<Record<string, string>>({});

  async function load() {
    current = await transport.invoke<Response>('settings.get');
  }

  async function set(key: string, value: unknown) {
    try {
      current = await transport.invoke<Response>('settings.set', { key, value });
      errors = { ...errors, [key]: '' };
      if (key === 'ring_lines') store.terminal.setMaxLines(Number(value));
    } catch (e) {
      errors = { ...errors, [key]: (e as Error).message };
    }
  }

  async function reset(key: string) {
    current = await transport.invoke<Response>('settings.reset', { key });
    errors = { ...errors, [key]: '' };
  }

  void load();
</script>

{#if current}
  <section class="settings">
    <div class="card">
      <h2>Terminalverlauf</h2>
      <div class="setting">
        <label for="ring">Zeilen im Speicher</label>
        <input id="ring" type="number" value={current.settings.ring_lines} onchange={(e) => set('ring_lines', Number((e.currentTarget as HTMLInputElement).value))} />
        <span class="muted">{current.describe_ring}</span>
        <button onclick={() => reset('ring_lines')}>Standard</button>
        {#if errors.ring_lines}<p class="error-text">{errors.ring_lines}</p>{/if}
      </div>
    </div>
    <div class="card">
      <h2>Sitzungsprotokolle</h2>
      <div class="setting">
        <label for="logs">Vollständige Ausgabe je Sitzung in Dateien schreiben</label>
        <input id="logs" type="checkbox" checked={current.settings.session_logs} onchange={(e) => set('session_logs', (e.currentTarget as HTMLInputElement).checked)} />
        <span></span>
        <button onclick={() => reset('session_logs')}>Standard</button>
      </div>
      <div class="setting">
        <label for="keep">Aufbewahrte Sitzungen</label>
        <input id="keep" type="number" value={current.settings.log_sessions_kept} onchange={(e) => set('log_sessions_kept', Number((e.currentTarget as HTMLInputElement).value))} />
        <span class="muted">ältere Protokolle werden entfernt</span>
        <button onclick={() => reset('log_sessions_kept')}>Standard</button>
        {#if errors.log_sessions_kept}<p class="error-text">{errors.log_sessions_kept}</p>{/if}
      </div>
    </div>
    <div class="card">
      <h2>Beenden</h2>
      <div class="setting">
        <label for="grace">Frist bis zum Zwangsbeenden (Sekunden)</label>
        <input id="grace" type="number" placeholder="Frist des Adapters" value={current.settings.stop_grace_ms ? current.settings.stop_grace_ms / 1000 : ''} onchange={(e) => {
          const v = (e.currentTarget as HTMLInputElement).value;
          void set('stop_grace_ms', v === '' ? null : Math.round(Number(v) * 1000));
        }} />
        <span class="muted">leer: Frist der Engine (vLLM 10 s)</span>
        <button onclick={() => reset('stop_grace_ms')}>Standard</button>
        {#if errors.stop_grace_ms}<p class="error-text">{errors.stop_grace_ms}</p>{/if}
      </div>
    </div>
  </section>
{/if}

<style>
  .settings {
    display: grid;
    gap: 12px;
    align-content: start;
    max-width: 900px;
  }
  .setting {
    display: grid;
    grid-template-columns: 1fr 140px 1fr auto;
    gap: 6px 12px;
    align-items: center;
    padding: 8px 0;
  }
  .setting p {
    grid-column: 1 / -1;
    margin: 0;
  }
</style>
