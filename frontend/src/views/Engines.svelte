<script lang="ts">
  // Engines (D3): registrierte Installationen, Registrieren über das Programm,
  // Voraussetzungen mit Hinweisen (ENG-005, ENG-006, ENG-015).
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { CachedModel, EngineInstallation, PrereqResult, RegisterResponse } from '../lib/types';

  let program = $state('');
  let name = $state('');
  let busy = $state(false);
  let lastPrereqs = $state<PrereqResult[]>([]);
  let checks = $state<Record<string, PrereqResult[]>>({});

  // Lokale Modelle (MDL-001): aus dem Hugging-Face-Cache, ohne Netzverbindung.
  let models = $state<CachedModel[]>([]);
  void transport.invoke<CachedModel[]>('models.list').then((m) => (models = m ?? []));
  const size = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${(b / 1e6).toFixed(1)} MB`);

  async function register() {
    busy = true;
    const r = await store.attempt(() =>
      transport.invoke<RegisterResponse>('engines.register', {
        program: program.trim(),
        name: name.trim() || program.trim(),
      }),
    );
    busy = false;
    if (r) {
      lastPrereqs = r.prerequisites;
      program = '';
      name = '';
      await store.refreshEngines();
    }
  }

  async function rename(e: EngineInstallation, value: string) {
    await store.attempt(() => transport.invoke('engines.update', { installation: { ...$state.snapshot(e), name: value } }));
    await store.refreshEngines();
  }

  async function setEnv(e: EngineInstallation, text: string) {
    const env: Record<string, string> = {};
    for (const line of text.split('\n')) {
      const i = line.indexOf('=');
      if (i > 0) env[line.slice(0, i).trim()] = line.slice(i + 1);
    }
    await store.attempt(() => transport.invoke('engines.update', { installation: { ...$state.snapshot(e), default_env: env } }));
    await store.refreshEngines();
  }

  async function remove(e: EngineInstallation) {
    if (!confirm(`Registrierung „${e.name}" entfernen? Die Installation selbst bleibt unberührt.`)) return;
    await store.attempt(() => transport.invoke('engines.remove', { id: e.id }));
    await store.refreshEngines();
  }

  async function check(kind: string) {
    const r = await store.attempt(() => transport.invoke<PrereqResult[]>('engines.prerequisites', { kind }));
    if (r) checks = { ...checks, [kind]: r };
  }

  const statusText: Record<PrereqResult['status'], string> = {
    present: 'vorhanden',
    missing: 'fehlt',
    outdated: 'veraltet',
    unverifiable: 'nicht prüfbar',
  };
</script>

{#snippet prereqs(list: PrereqResult[])}
  <table>
    <tbody>
      {#each list as p}
        <tr>
          <td>{p.title}</td>
          <td class="status {p.status}">{statusText[p.status]}</td>
          <td class="mono">{p.found ?? '–'}</td>
          <td class="mono muted">{p.required ?? ''}</td>
          <td>{#if p.hint}<code class="mono hint">{p.hint}</code> <button onclick={() => navigator.clipboard.writeText(p.hint ?? '')}>Kopieren</button>{/if}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/snippet}

<section class="engines">
  <div class="card">
    <h2>Installation registrieren</h2>
    <p class="muted">Pfad zum Programm der Engine, z. B. <span class="mono">~/venvs/vllm/bin/vllm</span>. Erkannt werden Typ, Version und Startbefehl.</p>
    <div class="row">
      <input class="grow mono" placeholder="/pfad/zum/programm" bind:value={program} />
      <input placeholder="Bezeichnung, z. B. vLLM (ROCm)" bind:value={name} />
      <button class="primary" onclick={register} disabled={busy || !program.trim()}>{busy ? 'prüft …' : 'Registrieren'}</button>
    </div>
    {#if lastPrereqs.length}{@render prereqs(lastPrereqs)}{/if}
  </div>

  {#each store.engines as e (e.id)}
    <div class="card">
      <div class="row">
        <input class="title" value={e.name} onchange={(ev) => rename(e, (ev.currentTarget as HTMLInputElement).value)} />
        <span class="muted">{e.kind} {e.detected_version}</span>
        <span class="grow"></span>
        <button onclick={() => check(e.kind)}>Voraussetzungen prüfen</button>
        <button class="danger" onclick={() => remove(e)}>Entfernen</button>
      </div>
      <p class="mono muted">{e.program}</p>
      <label class="env">Standard-Umgebungsvariablen dieser Installation
        <textarea class="mono" rows="2" value={Object.entries(e.default_env).map(([k, v]) => `${k}=${v}`).join('\n')} onchange={(ev) => setEnv(e, (ev.currentTarget as HTMLTextAreaElement).value)} placeholder="HIP_VISIBLE_DEVICES=0"></textarea>
      </label>
      {#if checks[e.kind]}{@render prereqs(checks[e.kind])}{/if}
    </div>
  {:else}
    <p class="muted">Noch keine Engine registriert. Ohne Engine bleibt die App bedienbar, kann aber nichts starten.</p>
  {/each}

  <div class="card">
    <h2>Lokale Modelle</h2>
    {#each models as m (m.id)}
      <div class="row">
        <span class="mono grow">{m.id}</span>
        <span class="muted">{size(m.size_bytes)}</span>
        <span class="muted">für {m.engines.join(', ')}</span>
      </div>
    {:else}
      <p class="muted">Keine Modelle im Hugging-Face-Cache gefunden.</p>
    {/each}
  </div>
</section>

<style>
  .engines {
    display: grid;
    gap: 12px;
    align-content: start;
    overflow: auto;
    height: 100%;
  }
  .card {
    display: grid;
    gap: 8px;
  }
  .title {
    font: 600 16px var(--font-head);
  }
  .env {
    display: grid;
    gap: 4px;
    color: var(--muted);
    font-size: 12px;
  }
  table {
    border-collapse: collapse;
  }
  td {
    padding: 4px 10px 4px 0;
  }
  .status.present {
    color: var(--green);
  }
  .status.missing,
  .status.outdated {
    color: var(--red);
  }
  .status.unverifiable {
    color: var(--muted);
  }
  .hint {
    background: var(--bg);
    padding: 2px 6px;
    border-radius: 4px;
  }
</style>
