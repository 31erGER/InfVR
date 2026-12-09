<script lang="ts">
  // Einstellungen (D4): Grenzen in Zeilen und Sitzungen, mit erwartetem Bedarf; jede
  // Einstellung einzeln zurücksetzbar; Bereichsfehler nennen den Bereich (RES-006).
  // Dazu die Systemprüfung (START-005), die Zugangsdaten (MDL-002, DIST-014) und – nur im
  // AppImage – der Eintrag im Anwendungsmenü (DIST-010/AK4).
  import { store } from '../lib/store.svelte';
  import { inDesktopApp, transport } from '../lib/transport';
  import type { CheckItem, MenuStatus, SecretList, SettingsResponse as Response, SystemReport } from '../lib/types';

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

  // Zugangsdaten (MDL-002): Werte gehen nur in den Schlüsselbund und kommen nie zurück.
  let secrets = $state<SecretList | null>(null);
  let secretName = $state('hf_token');
  let secretValue = $state('');
  let secretError = $state<string | null>(null);
  // DIST-014/AK5: Wo eingegebene Werte einen Neustart nicht überdauern, sagt die
  // Oberfläche das bei der Eingabe. Ein Dienst älteren Stands nennt es nicht.
  let volatile = $derived(secrets?.persistent === false);

  async function loadSecrets() {
    secrets = await transport.invoke<SecretList>('secrets.list');
  }

  async function saveSecret() {
    try {
      await transport.invoke('secrets.set', { name: secretName.trim(), value: secretValue });
      secretValue = '';
      secretError = null;
      await loadSecrets();
    } catch (e) {
      secretError = (e as Error).message;
    }
  }

  async function deleteSecret(name: string) {
    if (!confirm(volatile ? `Geheimen Wert „${name}" vergessen?` : `Geheimen Wert „${name}" aus dem Schlüsselbund löschen?`)) return;
    await store.attempt(() => transport.invoke('secrets.delete', { name }));
    await loadSecrets();
  }

  void loadSecrets();

  // Systemprüfung (START-005): je Punkt ein Ergebnis, bei einem Mangel ein Satz zur
  // Abhilfe (AK1); als Text kopierbar (AK3) – derselbe Text wie `infvr-ctl check` (AK4).
  let report = $state<SystemReport | null>(null);
  let checking = $state(false);
  let copied = $state(false);
  const statusText: Record<CheckItem['status'], string> = { ok: 'in Ordnung', info: 'Hinweis', warning: 'Warnung', error: 'Mangel' };
  let areas = $derived.by(() => {
    const out: Array<{ area: string; items: CheckItem[] }> = [];
    for (const item of report?.items ?? []) {
      const last = out[out.length - 1];
      if (last?.area === item.area) last.items.push(item);
      else out.push({ area: item.area, items: [item] });
    }
    return out;
  });

  async function check() {
    checking = true;
    copied = false;
    const r = await store.attempt(() => transport.invoke<SystemReport>('system.check'));
    if (r) report = r;
    checking = false;
  }

  async function copyReport() {
    if (!report) return;
    await navigator.clipboard.writeText(report.text);
    copied = true;
  }

  // Eintrag im Anwendungsmenü (DIST-010/AK4): nur auf Wahl des Benutzers, nur im AppImage.
  let menu = $state<MenuStatus | null>(null);
  if (inDesktopApp()) {
    void transport
      .invoke<MenuStatus | null>('app.menu.status')
      .then((m) => (menu = m ?? null))
      .catch(() => {});
  }
  async function setMenu(enabled: boolean) {
    const m = await store.attempt(() => transport.invoke<MenuStatus>('app.menu.set', { enabled }));
    if (m) menu = m;
  }
</script>

{#if current}
  <section class="settings">
    <div class="card" data-testid="system-check">
      <div class="row">
        <h2>Systemprüfung</h2>
        {#if store.info}<span class="muted">InfVR {store.info.version} · {store.info.container ? 'Container' : { desktop: 'Desktop', server: 'Server', dev: 'Entwicklung' }[store.info.mode]}</span>{/if}
        <span class="grow"></span>
        {#if report}<button onclick={copyReport}>{copied ? 'Kopiert' : 'Als Text kopieren'}</button>{/if}
        <button class="primary" onclick={check} disabled={checking}>{checking ? 'prüft …' : report ? 'Erneut prüfen' : 'Prüfen'}</button>
      </div>
      {#if report}
        {#each areas as a (a.area)}
          <h3>{a.area}</h3>
          {#each a.items as item}
            <div class="check {item.status}">
              <span class="status">{statusText[item.status]}</span>
              <span class="what">{item.title}</span>
              <span class="mono muted">{item.detail}</span>
              {#if item.remedy}<p class="remedy">{item.remedy}</p>{/if}
            </div>
          {/each}
        {/each}
      {:else}
        <p class="muted">Zeigt, ob GPU, Engines, Voraussetzungen, Verzeichnisse, Ports und Schlüsselbund betriebsbereit sind, und nennt bei einem Mangel die Abhilfe. Das Ergebnis enthält keine Geheimnisse.</p>
      {/if}
    </div>
    {#if secrets}
      <div class="card">
        <h2>Zugangsdaten</h2>
        <p class="muted">
          Ablage: {secrets.store}. Ein Wert namens <span class="mono">hf_token</span> wird jedem Start als
          <span class="mono">HF_TOKEN</span> übergeben. Presets verweisen mit <span class="mono">NAME=@geheim:name</span>
          oder über „geheim“ an einem Parameter darauf.
        </p>
        {#each secrets.secrets as s (s.name)}
          <div class="row">
            <span class="mono grow">{s.name}</span>
            <span class={s.stored ? 'muted' : 'error-text'}>{s.stored ? 'hinterlegt' : volatile ? 'fehlt' : 'fehlt im Schlüsselbund'}</span>
            <button class="danger" onclick={() => deleteSecret(s.name)}>Löschen</button>
          </div>
        {/each}
        {#if volatile}
          <p class="changed" data-testid="secrets-volatile">
            Hier eingegebene Werte gelten nur bis zum Neustart und werden nicht gespeichert. Dauerhaft kommen sie von
            außen: als Umgebungsvariable oder als eingehängte Geheimnis-Datei.
          </p>
        {/if}
        <div class="row">
          <input class="mono" bind:value={secretName} aria-label="Name des geheimen Werts" />
          <input class="grow" type="password" bind:value={secretValue} placeholder="Wert" autocomplete="off" aria-label="Geheimer Wert" />
          <button onclick={saveSecret} disabled={!secretName.trim() || !secretValue}>{volatile ? 'Bis zum Neustart übernehmen' : 'Im Schlüsselbund speichern'}</button>
        </div>
        {#if secretError}<p class="error-text">{secretError}</p>{/if}
      </div>
    {/if}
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
    <div class="card">
      <h2>Oberfläche</h2>
      <div class="setting">
        <label for="setup">Erste Schritte auf dem Dashboard zeigen</label>
        <input id="setup" type="checkbox" checked={store.setupGuide !== 'hidden'} onchange={(e) => store.setSetupGuide((e.currentTarget as HTMLInputElement).checked ? 'guide' : 'hidden')} />
        <span class="muted">die Liste verschwindet von selbst, sobald alle Schritte erledigt sind</span>
        <span></span>
      </div>
      <!-- ENG-019/AK6: die Entscheidung zur selbsttätigen Suche, jederzeit umstellbar -->
      <div class="setting">
        <label for="updates">Beim Öffnen selbsttätig nach Engine-Updates suchen</label>
        <input
          id="updates"
          type="checkbox"
          checked={current.settings.update_search === 'allowed'}
          onchange={async (e) => {
            await set('update_search', (e.currentTarget as HTMLInputElement).checked ? 'allowed' : 'denied');
            store.updateSearch = current?.settings.update_search ?? store.updateSearch;
          }}
        />
        <span class="muted">
          {current.settings.update_search === 'unasked' ? 'noch nicht entschieden – bis dahin wird nicht gesucht; ' : ''}höchstens einmal in 24 Stunden, nur bei geöffneter Oberfläche; installiert wird nie selbsttätig
        </span>
        <span>{#if errors.update_search}<span class="error-text">{errors.update_search}</span>{/if}</span>
      </div>
      {#if menu?.available}
        <div class="setting" data-testid="menu-entry">
          <label for="menu">Im Anwendungsmenü anzeigen</label>
          <input id="menu" type="checkbox" checked={menu.installed} onchange={(e) => setMenu((e.currentTarget as HTMLInputElement).checked)} />
          <span class="muted">
            {#if menu.installed && !menu.current}
              Der Eintrag zeigt auf einen früheren Ort der Datei; aus- und wieder einschalten richtet ihn neu ein.
            {:else if menu.installed}
              Eintrag: <span class="mono">{menu.file}</span>
            {:else}
              Ohne diese Wahl schreibt das AppImage nichts außerhalb seiner eigenen Verzeichnisse.
            {/if}
          </span>
          <span></span>
        </div>
      {/if}
    </div>
  </section>
{/if}

<style>
  .settings {
    display: grid;
    gap: 12px;
    align-content: start;
    max-width: 900px;
    max-height: 100%;
    overflow: auto;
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
  h3 {
    margin: 12px 0 4px;
    font-size: 13px;
    color: var(--muted);
  }
  .check {
    display: grid;
    grid-template-columns: 90px minmax(160px, 1fr) 2fr;
    gap: 2px 12px;
    padding: 4px 0;
    border-top: 1px solid var(--line);
  }
  .check .status {
    color: var(--muted);
  }
  .check.ok .status {
    color: var(--green);
  }
  .check.warning .status {
    color: var(--amber-text);
  }
  .check.error .status {
    color: var(--red);
  }
  .remedy {
    grid-column: 2 / -1;
    margin: 0;
  }
</style>
