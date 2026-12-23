<script lang="ts">
  // Einstellungen (D4): Grenzen in Zeilen und Sitzungen, mit erwartetem Bedarf; jede
  // Einstellung einzeln zurücksetzbar; Bereichsfehler nennen den Bereich (RES-006).
  // Dazu die Systemprüfung (START-005), die Zugangsdaten (MDL-002, DIST-014) und – nur im
  // AppImage – der Eintrag im Anwendungsmenü (DIST-010/AK4). Ordner: SettingsFolders.
  import { formatBytes } from '../lib/format';
  import { checkStatus } from '../lib/remedy';
  import { store } from '../lib/store.svelte';
  import { inDesktopApp, transport } from '../lib/transport';
  import type { Appearance, CheckItem, MenuStatus, SecretList, SettingsResponse as Response, SystemReport } from '../lib/types';
  import { fullVersion } from '../lib/version';
  import Checks from './Checks.svelte';
  import Copy from './Copy.svelte';
  import SettingsFolders from './SettingsFolders.svelte';

  const appearances: Array<[Appearance, string]> = [
    ['system', 'System'],
    ['light', 'Hell'],
    ['dark', 'Dunkel'],
  ];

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
      if (key.startsWith('gateway_')) void store.refreshGateway().catch(() => {});
    } catch (e) {
      errors = { ...errors, [key]: (e as Error).message };
    }
  }

  async function reset(key: string) {
    current = await transport.invoke<Response>('settings.reset', { key });
    errors = { ...errors, [key]: '' };
    if (key.startsWith('gateway_')) void store.refreshGateway().catch(() => {});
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
  // START-008/AK8: Zahl je Ergebnis über der Liste; Schalter für nur Mängel und Warnungen
  const order = ['error', 'warning', 'info', 'ok'] as const;
  const plural: Record<CheckItem['status'], string> = { ok: 'in Ordnung', info: 'Hinweise', warning: 'Warnungen', error: 'Mängel' };
  let onlyProblems = $state(false);
  let counts = $derived.by(() => {
    const c: Record<CheckItem['status'], number> = { ok: 0, info: 0, warning: 0, error: 0 };
    for (const item of report?.items ?? []) c[item.status] += 1;
    return c;
  });
  const isProblem = (item: CheckItem) => item.status === 'error' || item.status === 'warning';
  let areas = $derived.by(() => {
    const out: Array<{ area: string; items: CheckItem[] }> = [];
    for (const item of (report?.items ?? []).filter((i) => !onlyProblems || isProblem(i))) {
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
  // GW-012/AK3: Fristen des Modell-Endpunkts in Sekunden; je Einstellung zurücksetzbar
  const gatewayTimes = [
    { key: 'gateway_drain_s', label: 'Abarbeitungsfrist vor einem Wechsel', hint: 'so lange laufen begonnene Anfragen weiter; 0 bricht sofort ab' },
    { key: 'gateway_load_s', label: 'Ladefrist', hint: 'so lange warten Anfragen, bis das neue Modell bereit ist' },
    { key: 'gateway_min_hold_s', label: 'Mindesthaltezeit', hint: 'so lange bleibt ein geladenes Modell mindestens, bevor gewechselt wird' },
  ] as const;
  // Der Start mit der Anmeldung gilt nur für die Desktop-App (GW-010/AK3).
  let desktop = $derived(store.info?.mode === 'desktop' && !store.info?.container);

  async function setMenu(enabled: boolean) {
    const m = await store.attempt(() => transport.invoke<MenuStatus>('app.menu.set', { enabled }));
    if (m) menu = m;
  }
</script>


{#if current}
  <section class="settings">
    <!-- UI-001/AK1: an erster Stelle; die Wahl liegt beim Dienst (AK4) und wirkt sofort (AK3) -->
    <div class="card" data-testid="appearance">
      <h2>Erscheinungsbild</h2>
      <div class="setting">
        <span class="muted wide">
          „System“ folgt dem Farbschema der Arbeitsumgebung.{#if store.appearance === 'system' && !store.themeReported}
            Das System meldet kein Farbschema; „System“ zeigt deshalb das dunkle Schema.{/if}
        </span>
        <div class="segmented" role="group" aria-label="Erscheinungsbild">
          {#each appearances as [value, label] (value)}
            <button class="choice" aria-pressed={store.appearance === value} onclick={() => store.setAppearance(value)}>{label}</button>
          {/each}
        </div>
      </div>
    </div>
    <!-- UI-011/AK1: zurück zur neuen Oberfläche; wirkt sofort (AK2), gespeichert beim Dienst (AK3) -->
    <div class="card" data-testid="interface">
      <h2>Oberfläche</h2>
      <div class="setting">
        <span class="muted wide">Beide zeigen denselben Dienst; ein laufender Server läuft beim Umschalten weiter.</span>
        <div class="segmented" role="group" aria-label="Oberfläche">
          <button class="choice" aria-pressed={store.ui === 'new'} onclick={() => store.setInterface('new')}>Neu</button>
          <button class="choice" aria-pressed={store.ui !== 'new'} onclick={() => store.setInterface('classic')}>Bisherig</button>
        </div>
      </div>
    </div>
    <SettingsFolders />
    <div class="card" data-testid="system-check">
      <div class="row">
        <h2>Systemprüfung</h2>
        {#if store.info?.version}<span class="muted">{fullVersion(store.info)}</span>{/if}
        <span class="grow"></span>
        {#if report}<button onclick={copyReport}>{copied ? 'Kopiert' : 'Als Text kopieren'}</button>{/if}
        <button class="primary" onclick={check} disabled={checking}>{checking ? 'prüft …' : report ? 'Erneut prüfen' : 'Prüfen'}</button>
      </div>
      {#if report}
        <div class="summary" data-testid="check-summary">
          {#each order as s (s)}
            {#if counts[s]}<span class="tally {s}"><span class="dot"></span>{counts[s]} {counts[s] === 1 ? checkStatus[s] : plural[s]}</span>{/if}
          {/each}
          <span class="grow"></span>
          <button aria-pressed={onlyProblems} onclick={() => (onlyProblems = !onlyProblems)} disabled={!onlyProblems && !counts.error && !counts.warning}>Nur Mängel und Warnungen</button>
        </div>
      {/if}
      {#if report}
        {#each areas as a (a.area)}
          <h3 class="area">{a.area}</h3>
          <Checks items={a.items} recheck={check} />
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
          <span class="mono">HF_TOKEN</span> übergeben. Templates verweisen mit <span class="mono">NAME=@geheim:name</span>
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
    <div class="card" data-testid="gateway-settings">
      <h2>Modell-Endpunkt</h2>
      <div class="setting">
        <label for="gw-port">Port</label>
        <input id="gw-port" type="number" value={current.settings.gateway_port} onchange={(e) => set('gateway_port', Number((e.currentTarget as HTMLInputElement).value))} />
        <span class="muted">nur an 127.0.0.1; Clients verwenden http://127.0.0.1:{current.settings.gateway_port}/v1</span>
        <button onclick={() => reset('gateway_port')}>Standard</button>
        {#if errors.gateway_port}<p class="error-text">{errors.gateway_port}</p>{/if}
      </div>
      {#each gatewayTimes as t (t.key)}
        <div class="setting">
          <label for={t.key}>{t.label} (Sekunden)</label>
          <input id={t.key} type="number" value={current.settings[t.key]} onchange={(e) => set(t.key, Number((e.currentTarget as HTMLInputElement).value))} />
          <span class="muted">{t.hint}</span>
          <button onclick={() => reset(t.key)}>Standard</button>
          {#if errors[t.key]}<p class="error-text">{errors[t.key]}</p>{/if}
        </div>
      {/each}
      <div class="setting">
        <label for="gw-idle">Leerlaufzeit (Sekunden)</label>
        <input id="gw-idle" type="number" placeholder="aus" value={current.settings.gateway_idle_s ?? ''} onchange={(e) => {
          const v = (e.currentTarget as HTMLInputElement).value;
          void set('gateway_idle_s', v === '' ? null : Number(v));
        }} />
        <span class="muted">leer: aus; sonst beendet der Endpunkt einen von ihm gestarteten Server nach so langer Zeit ohne Anfrage</span>
        <button onclick={() => reset('gateway_idle_s')}>Standard</button>
        {#if errors.gateway_idle_s}<p class="error-text">{errors.gateway_idle_s}</p>{/if}
      </div>
      <div class="setting">
        <label for="gw-retry">Während des Wechsels sofort ablehnen</label>
        <input id="gw-retry" type="checkbox" checked={current.settings.gateway_retry_after} onchange={(e) => set('gateway_retry_after', (e.currentTarget as HTMLInputElement).checked)} />
        <span class="muted">aus: Anfragen warten bis zur Ladefrist; ein: Antwort 503 mit „Retry-After“, für Clients, die selbst wiederholen</span>
        <button onclick={() => reset('gateway_retry_after')}>Standard</button>
      </div>
      <div class="setting">
        <label for="gw-body">Größter Körper einer Anfrage (MiB)</label>
        <input id="gw-body" type="number" value={current.settings.gateway_max_body_mib} onchange={(e) => set('gateway_max_body_mib', Number((e.currentTarget as HTMLInputElement).value))} />
        <span class="muted">größere Anfragen werden mit 413 abgelehnt</span>
        <button onclick={() => reset('gateway_max_body_mib')}>Standard</button>
        {#if errors.gateway_max_body_mib}<p class="error-text">{errors.gateway_max_body_mib}</p>{/if}
      </div>
      <div class="setting">
        <label for="gw-origins">Erlaubte Herkünfte</label>
        <input
          id="gw-origins"
          class="mono"
          placeholder="keine"
          value={(current.settings.gateway_allowed_origins ?? []).join(', ')}
          onchange={(e) => set('gateway_allowed_origins', (e.currentTarget as HTMLInputElement).value.split(/[\s,]+/).filter((o) => o))}
        />
        <span class="muted">Seiten im Browser, die den Endpunkt nutzen dürfen, z. B. http://localhost:3000; alle anderen weist er ab. Programme außerhalb des Browsers brauchen keinen Eintrag.</span>
        <button onclick={() => reset('gateway_allowed_origins')}>Standard</button>
        {#if errors.gateway_allowed_origins}<p class="error-text">{errors.gateway_allowed_origins}</p>{/if}
      </div>
      {#if desktop}
        <div class="setting">
          <label for="gw-autostart">Mit der Anmeldung starten</label>
          <input id="gw-autostart" type="checkbox" checked={current.settings.gateway_autostart} onchange={(e) => set('gateway_autostart', (e.currentTarget as HTMLInputElement).checked)} />
          <span class="muted">der Dienst startet als Benutzerdienst von systemd, sodass der Endpunkt ohne geöffnete Oberfläche erreichbar ist</span>
          <button onclick={() => reset('gateway_autostart')}>Standard</button>
          {#if errors.gateway_autostart}<p class="error-text">{errors.gateway_autostart}</p>{/if}
        </div>
      {/if}
    </div>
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
      <div class="setting">
        <label for="analytics-days">Statistik aufbewahren (Tage)</label>
        <input id="analytics-days" type="number" value={current.settings.analytics_retention_days} onchange={(e) => set('analytics_retention_days', Number((e.currentTarget as HTMLInputElement).value))} />
        <span class="muted">ältere Statistikdaten werden bereinigt; 0 schaltet die Aufzeichnung ab · derzeit belegt: {formatBytes(current.analytics_storage_bytes)}</span>
        <button onclick={() => reset('analytics_retention_days')}>Standard</button>
        {#if errors.analytics_retention_days}<p class="error-text">{errors.analytics_retention_days}</p>{/if}
      </div>
      <div class="setting">
        <label for="analytics-usage">Token-Zählung bei Streams anfordern</label>
        <input id="analytics-usage" type="checkbox" checked={current.settings.analytics_include_usage} onchange={(e) => set('analytics_include_usage', (e.currentTarget as HTMLInputElement).checked)} />
        <span class="muted">ergänzt stream_options.include_usage bei gestreamten Anfragen, wenn der Client es nicht selbst setzt</span>
        <button onclick={() => reset('analytics_include_usage')}>Standard</button>
        {#if errors.analytics_include_usage}<p class="error-text">{errors.analytics_include_usage}</p>{/if}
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
        <label for="setup">Einrichtungsassistent beim Öffnen zeigen</label>
        <input id="setup" type="checkbox" checked={store.setupGuide === 'guide'} onchange={(e) => store.setSetupGuide((e.currentTarget as HTMLInputElement).checked ? 'guide' : 'hidden')} />
        <span class="muted">nur, solange keine Engine eingerichtet ist</span>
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
          {current.settings.update_search === 'unasked' ? 'noch nicht entschieden – bis dahin wird nicht gesucht; ' : ''}höchstens einmal in 24 Stunden für Engines und die Marketplace-Liste, nur bei geöffneter Oberfläche; installiert wird nie selbsttätig
        </span>
        <span>{#if errors.update_search}<span class="error-text">{errors.update_search}</span>{/if}</span>
      </div>
      <div class="setting">
        <label for="reco-url">Quelle der Marketplace-Liste</label>
        <input
          id="reco-url"
          class="mono"
          placeholder="aus"
          value={current.settings.recommendations_url}
          onchange={(e) => set('recommendations_url', (e.currentTarget as HTMLInputElement).value)}
        />
        <span class="muted">HTTPS-Adresse einer gepflegten empfehlungen.toml zum Aktualisieren im Marketplace; leer schaltet die Fern-Aktualisierung ab</span>
        <button onclick={() => reset('recommendations_url')}>Standard</button>
        {#if errors.recommendations_url}<p class="error-text">{errors.recommendations_url}</p>{/if}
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
      {#if store.info?.version}
        <div class="setting" data-testid="app-version">
          <span>Version</span>
          <Copy text={fullVersion(store.info)} label="Version kopieren" />
          <span class="muted mono">{fullVersion(store.info)}</span>
          <span></span>
        </div>
      {/if}
    </div>
  </section>
{/if}

<style>
  .settings {
    display: grid;
    gap: var(--gap);
    align-content: start;
    max-width: 900px;
    max-height: 100%;
    overflow: auto;
  }
  .card > h2 {
    margin-bottom: 8px;
  }
  /* Spec §6.3: links Beschriftung und Erklärung, rechts das Bedienelement */
  .setting {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    grid-template-areas:
      'label control reset'
      'hint control reset'
      'note note note';
    gap: 2px 16px;
    align-items: center;
    padding: 12px 0;
  }
  .setting + .setting {
    border-top: 1px solid var(--line);
  }
  .setting > label {
    grid-area: label;
    font-weight: 500;
  }
  .setting > input,
  .setting > .segmented {
    grid-area: control;
  }
  .setting > input[type='number'],
  .setting > input:not([type]) {
    width: 140px;
  }
  .setting > span {
    grid-area: hint;
    font-size: 13px;
  }
  .setting > button {
    grid-area: reset;
  }
  .setting > p {
    grid-area: note;
    margin: 4px 0 0;
  }
  .segmented {
    display: flex;
    gap: 6px;
  }
  h3 {
    margin: 16px 0 4px;
  }
  /* Systemprüfung (START-008/AK8): flache Liste mit Haarlinien; Mängel und Warnungen getönt
     und mit Farbkante, Zustand als Punkt mit Text, Aktionen rechts */
  .summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 18px;
    margin-top: 16px;
    padding: 8px 8px 8px 16px;
    border-radius: var(--radius-field);
    background: var(--surface-2);
  }
  .tally {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
    white-space: nowrap;
  }
  .dot {
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 999px;
    background: var(--muted);
  }
  .ok .dot {
    background: var(--green);
  }
  .info .dot {
    background: var(--blue);
  }
  .warning .dot {
    background: var(--amber);
  }
  .error .dot {
    background: var(--red);
  }
  .tally.ok {
    color: var(--green-text);
  }
  .tally.info {
    color: var(--blue-text);
  }
  .tally.warning {
    color: var(--amber-text);
  }
  .tally.error {
    color: var(--red-text);
  }
  h3.area {
    margin: 20px 0 6px;
    font-size: 12px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  @media (max-width: 639.98px) {
    .setting {
      grid-template-columns: minmax(0, 1fr) auto;
      grid-template-areas:
        'label reset'
        'hint hint'
        'control control'
        'note note';
    }
  }
</style>
