<script lang="ts">
  // Einstellungen nach Themen (UI-012/AK9): links die Themen, rechts eines davon. Jede Änderung
  // gilt sofort. Auch was bisher nur `infvr-ctl` setzen konnte, steht hier.
  import { store } from '../lib/store.svelte';
  import { inDesktopApp, transport } from '../lib/transport';
  import { formatBytes } from '../lib/format';
  import type { Appearance, MenuStatus, ReleaseTimeout } from '../lib/types';
  import { fullVersion } from '../lib/version';
  import SettingsFolders from '../views/SettingsFolders.svelte';
  import Confirm from './Confirm.svelte';
  import CopyButton from './CopyButton.svelte';
  import { editor } from './draft.svelte';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import Secrets from './Secrets.svelte';
  import { settings } from './settings.svelte';
  import { SETTINGS, ui } from './state.svelte';
  import SystemCheck from './SystemCheck.svelte';

  void settings.load();
  let v = $derived(settings.values);
  let current = $derived(SETTINGS.find((s) => s.id === ui.settings)!);
  // STAT-004/AK3: aktuelle Speicherbelegung der Statistik direkt an der Aufbewahrungsfrist
  let analyticsUsage = $derived(settings.current ? `Derzeit belegt: ${formatBytes(settings.current.analytics_storage_bytes)}` : '');

  const LOOKS: Array<[Appearance, string]> = [
    ['system', 'System'],
    ['light', 'Hell'],
    ['dark', 'Dunkel'],
  ];
  const TIMEOUTS: Array<[ReleaseTimeout, string]> = [
    ['fail', 'Start abbrechen'],
    ['start', 'Trotzdem starten'],
  ];

  // UI-011/AK2: Ungespeichertes geht nicht stillschweigend verloren.
  let switching = $state(false);
  function classic() {
    if (editor.dirty) switching = true;
    else void store.setInterface('classic');
  }
  async function saveAndSwitch() {
    switching = false;
    if (await editor.save()) await store.setInterface('classic');
  }

  // Der Start mit der Anmeldung gilt nur für die Desktop-App (GW-010/AK3).
  let desktop = $derived(store.info?.mode === 'desktop' && !store.info?.container);
  // Eintrag im Anwendungsmenü (DIST-010/AK4): nur im AppImage
  let entry = $state<MenuStatus | null>(null);
  if (inDesktopApp())
    void transport
      .invoke<MenuStatus | null>('app.menu.status')
      .then((m) => (entry = m ?? null))
      .catch(() => {});
  async function setEntry(enabled: boolean) {
    entry = (await store.attempt(() => transport.invoke<MenuStatus>('app.menu.set', { enabled }))) ?? entry;
  }
</script>

<div class="settings">
  <nav class="card" aria-label="Themen der Einstellungen">
    {#each SETTINGS as s (s.id)}
      <button class="topic" aria-current={ui.settings === s.id ? 'page' : undefined} onclick={() => (ui.settings = s.id)}><Icon name={s.icon} />{s.label}</button>
    {/each}
    {#if store.info?.version}
      <p class="nav-ver mono muted" data-testid="settings-version">{fullVersion(store.info)}</p>
    {/if}
  </nav>

  <section class="card body" aria-label={current.label} data-testid="settings-{ui.settings}">
    <h2>{current.label}</h2>
    {#if ui.settings === 'look'}
      <div class="lined">
        <!-- UI-001/AK1, AK3, AK4 -->
        <div class="setting" data-testid="appearance">
          <div>
            <p class="name">Farbschema</p>
            <p class="hint">„System“ folgt der Arbeitsumgebung.{#if store.appearance === 'system' && !store.themeReported} Sie meldet kein Farbschema, deshalb ist es jetzt dunkel.{/if}</p>
          </div>
          <div class="seg" role="group" aria-label="Farbschema">
            {#each LOOKS as [value, label] (value)}<button aria-pressed={store.appearance === value} onclick={() => store.setAppearance(value)}>{label}</button>{/each}
          </div>
        </div>
        <!-- UI-011/AK1 -->
        <div class="setting" data-testid="interface">
          <div>
            <p class="name">Oberfläche</p>
            <p class="hint">Die bisherige bleibt vollständig erhalten. Beide zeigen denselben Dienst; ein geladenes Modell läuft beim Umschalten weiter.</p>
          </div>
          <div class="seg" role="group" aria-label="Oberfläche">
            <button aria-pressed={store.ui !== 'classic'} onclick={() => store.setInterface('new')}>Neu</button>
            <button aria-pressed={store.ui === 'classic'} onclick={classic}>Bisherig</button>
          </div>
        </div>
        <label class="setting">
          <div>
            <p class="name">Einrichtungsassistent beim Öffnen zeigen</p>
            <p class="hint">Nur solange keine Engine eingerichtet ist.</p>
          </div>
          <input type="checkbox" checked={store.setupGuide === 'guide'} onchange={(e) => store.setSetupGuide(e.currentTarget.checked ? 'guide' : 'hidden')} />
        </label>
        {#if entry?.available}
          <label class="setting" data-testid="menu-entry">
            <div>
              <p class="name">Im Anwendungsmenü anzeigen</p>
              <p class="hint">
                {#if entry.installed && !entry.current}Der Eintrag zeigt auf einen früheren Ort der Datei. Aus- und wieder einschalten richtet ihn neu ein.
                {:else if entry.installed}Eintrag: <span class="mono">{entry.file}</span>
                {:else}Ohne diese Wahl schreibt das AppImage nichts außerhalb seiner eigenen Verzeichnisse.{/if}
              </p>
            </div>
            <input type="checkbox" checked={entry.installed} onchange={(e) => setEntry(e.currentTarget.checked)} />
          </label>
        {/if}
        {#if store.info?.version}
          <div class="setting" data-testid="app-version">
            <div>
              <p class="name">Version</p>
              <p class="hint mono">{fullVersion(store.info)}</p>
            </div>
            <CopyButton text={fullVersion(store.info)} label="Version kopieren" />
          </div>
        {/if}
      </div>
    {:else if ui.settings === 'folders'}
      <div class="embed"><SettingsFolders /></div>
      {#if v}<div class="after"><Field key="download_reserve_gb" label="Freier Platz, der bleiben muss" hint="Ein Download beginnt nur, wenn danach noch so viel frei ist." unit="GB" /></div>{/if}
    {:else if ui.settings === 'secrets'}<Secrets />
    {:else if ui.settings === 'check'}<SystemCheck />
    {:else if v}
      <div class="lined">
        {#if ui.settings === 'gateway'}
          <label class="setting">
            <div>
              <p class="name">Adresse eingeschaltet</p>
              <p class="hint">Nur an diesem Rechner erreichbar: <span class="mono">http://127.0.0.1:{v.gateway_port}/v1</span></p>
            </div>
            <input type="checkbox" checked={store.gateway?.enabled ?? v.gateway_enabled} onchange={(e) => store.setGatewayEnabled(e.currentTarget.checked)} />
          </label>
          <Field key="gateway_port" label="Port" />
          <Field key="gateway_fixed_name" kind="text" label="Fester Modellname" placeholder="aus" hint="Clients mit diesem Namen bekommen das Template, das auf „Start“ als Ziel gesetzt ist. Leer schaltet ihn ab." />
          <Field key="gateway_active_name" kind="text" label="Name für das gerade geladene Modell" placeholder="aus" hint="Anfragen mit diesem Namen lösen nie einen Wechsel aus. Leer schaltet ihn ab." />
          <Field key="gateway_drain_s" label="Vor einem Wechsel auf laufende Anfragen warten" hint="0 bricht sie sofort ab." unit="Sekunden" />
          <Field key="gateway_load_s" label="Höchstens auf das neue Modell warten" hint="Danach bekommt die Anfrage einen Fehler." unit="Sekunden" />
          <Field key="gateway_min_hold_s" label="Geladenes Modell mindestens behalten" hint="Verhindert schnelles Hin und Her zwischen zwei Clients." unit="Sekunden" />
          <Field key="gateway_idle_s" optional label="Bei Leerlauf entladen nach" placeholder="nie" hint="Gilt nur für Modelle, die eine Anfrage geladen hat." unit="Sekunden" />
          <Field key="gateway_retry_after" kind="switch" label="Während eines Wechsels sofort ablehnen" hint="Antwort 503 mit „Retry-After“ statt zu warten, für Clients, die selbst wiederholen." />
          <Field key="gateway_max_body_mib" label="Größte Anfrage" hint="Größere werden mit 413 abgelehnt." unit="MiB" />
          <Field key="gateway_allowed_origins" kind="list" label="Erlaubte Webseiten" placeholder="keine" hint="Seiten im Browser, die das Modell nutzen dürfen, etwa http://localhost:3000. Programme außerhalb des Browsers brauchen keinen Eintrag." />
          {#if desktop}<Field key="gateway_autostart" kind="switch" label="Mit der Anmeldung starten" hint="Die Adresse ist dann auch ohne geöffnete Oberfläche erreichbar." />{/if}
        {:else if ui.settings === 'history'}
          <Field key="ring_lines" label="Ausgabe im Speicher" hint={settings.current?.describe_ring} unit="Zeilen" />
          <Field key="session_logs" kind="switch" label="Vollständige Ausgabe in Dateien schreiben" hint="Je Lauf eine Datei." />
          <Field key="log_sessions_kept" label="Aufbewahrte Protokolle" hint="Ältere werden entfernt." unit="Läufe" />
          <Field key="stop_grace_ms" optional factor={1000} label="Frist beim Stoppen" placeholder="der Engine" hint="Danach wird die Engine hart beendet. Leer gilt ihre eigene Frist." unit="Sekunden" />
          <Field key="analytics_retention_days" label="Statistik aufbewahren" hint={`Ältere Statistikdaten werden bereinigt. 0 schaltet die Aufzeichnung ab.${analyticsUsage ? ` ${analyticsUsage}` : ''}`} unit="Tage" />
          <Field key="analytics_include_usage" kind="switch" label="Token-Zählung bei Streams anfordern" hint="Ergänzt stream_options.include_usage bei gestreamten Anfragen, wenn der Client das Feld nicht selbst angibt." />
        {:else if ui.settings === 'guard'}
          <Field key="stall_after_s" label="Als stehen geblieben melden nach" hint="So lange liefert die Engine auf eine laufende Anfrage nichts mehr." unit="Sekunden" />
          <Field key="stall_gpu_idle_percent" label="GPU gilt als unbeschäftigt bis" hint="Arbeitet die GPU stärker, ist die Engine nicht stehen geblieben." unit="Prozent" />
          <Field key="stall_restart" kind="switch" label="Stehen gebliebenes Modell neu starten" hint="Laufende Anfragen brechen dabei ab." />
          <Field key="stall_restart_window_s" label="Höchstens ein solcher Neustart in" unit="Sekunden" />
          <Field key="gpu_release_wait_s" label="Auf freien GPU-Speicher warten" hint="Vor einem Start muss der Speicher des vorigen Modells frei sein." unit="Sekunden" />
          <Field key="gpu_release_tolerance_mib" label="Zulässiger Rest" hint="So viel darf gegenüber der Zeit vor dem letzten Start belegt bleiben." unit="MiB" />
          <div class="setting" data-testid="setting-gpu_release_on_timeout">
            <div>
              <p class="name">Wird der Speicher nicht frei</p>
              {#if settings.errors.gpu_release_on_timeout}<p class="error-text">{settings.errors.gpu_release_on_timeout}</p>{/if}
            </div>
            <div class="seg" role="group" aria-label="Wird der Speicher nicht frei">
              {#each TIMEOUTS as [value, label] (value)}<button aria-pressed={v.gpu_release_on_timeout === value} onclick={() => settings.set('gpu_release_on_timeout', value)}>{label}</button>{/each}
            </div>
          </div>
        {:else if ui.settings === 'updates'}
          {#if store.info?.version}
            <div class="setting" data-testid="app-version">
              <div>
                <p class="name">InfVR-Version</p>
                <p class="hint mono">{fullVersion(store.info)}</p>
              </div>
              <CopyButton text={fullVersion(store.info)} label="Version kopieren" />
            </div>
          {/if}
          <!-- ENG-019/AK6: jederzeit umstellbar -->
          <label class="setting" data-testid="setting-update_search">
            <div>
              <p class="name">Beim Öffnen nach Updates suchen</p>
              <p class="hint">{v.update_search === 'unasked' ? 'Noch nicht entschieden, bis dahin wird nicht gesucht. ' : ''}Prüft Engine-Updates und die kuratierte Marketplace-Liste höchstens einmal in 24 Stunden. Installiert wird nie von selbst.</p>
            </div>
            <input type="checkbox" checked={v.update_search === 'allowed'} onchange={(e) => settings.set('update_search', e.currentTarget.checked ? 'allowed' : 'denied')} />
          </label>
          <Field key="recommendations_url" kind="text" label="Quelle der Marketplace-Liste" placeholder="aus" hint="HTTPS-Adresse einer gepflegten empfehlungen.toml zum Aktualisieren im Marketplace. Leer schaltet die Fern-Aktualisierung ab." />
        {/if}
      </div>
    {/if}
  </section>
</div>

{#if switching}
  <Confirm
    title="Ungespeichertes Template"
    text="„{editor.draft?.name}“ hat Änderungen, die in der bisherigen Oberfläche nicht zu sehen sind."
    confirm="Ohne Speichern umschalten"
    other={editor.standard ? undefined : { label: 'Speichern und umschalten', onselect: () => void saveAndSwitch() }}
    onconfirm={() => {
      switching = false;
      void store.setInterface('classic');
    }}
    oncancel={() => (switching = false)}
  />
{/if}

<style>
  .settings {
    display: grid;
    grid-template-columns: 270px minmax(0, 1fr);
    align-items: start;
    gap: var(--gap);
  }
  nav {
    position: sticky;
    top: 0;
    display: grid;
    gap: 2px;
    padding: 14px;
  }
  .topic {
    justify-content: flex-start;
    gap: 14px;
    min-height: 46px;
    padding: 0 16px;
    border-radius: 16px;
    background: none;
    color: var(--muted);
  }
  .topic:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }
  .topic[aria-current='page'] {
    background: var(--selected-bg);
    color: var(--selected-text);
  }
  .nav-ver {
    margin-top: 8px;
    padding: 12px 16px 4px;
    border-top: 1px solid var(--line);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  .body > h2 {
    font-size: 21px;
  }
  .setting {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px 28px;
    padding: 16px 0;
  }
  label.setting {
    cursor: pointer;
  }
  .name {
    font-weight: 700;
  }
  .hint {
    max-width: 62ch;
    font-size: 13px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  /* geteilter Baustein ohne eigene Karte und ohne doppelte Überschrift */
  .embed :global(.card) {
    padding: 0;
    border-radius: 0;
    background: none;
  }
  .embed :global(h2) {
    display: none;
  }
  .embed :global(label[for^='folder-']) {
    font-weight: 700;
  }
  .after {
    border-top: 1px solid var(--line);
  }
  @media (max-width: 899.98px) {
    .settings {
      grid-template-columns: minmax(0, 1fr);
    }
    nav {
      position: static;
      display: flex;
      flex-wrap: wrap;
    }
    .topic {
      min-height: 40px;
      padding: 0 14px;
      gap: 8px;
    }
    .nav-ver {
      flex-basis: 100%;
      grid-column: 1 / -1;
      margin-top: 4px;
      padding: 10px 14px 2px;
    }
  }
  @media (max-width: 759.98px) {
    nav {
      display: grid;
      grid-template-columns: 1fr 1fr;
    }
    .topic {
      min-height: 44px;
      padding: 0 10px;
      text-align: left;
      white-space: normal;
      line-height: 1.2;
    }
    .setting {
      grid-template-columns: minmax(0, 1fr);
    }
    .setting input {
      justify-self: start;
    }
  }
</style>
