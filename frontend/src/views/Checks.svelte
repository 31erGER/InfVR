<script lang="ts">
  // Prüfpunkte der Systemprüfung und des Einrichtungsassistenten (START-005, START-008,
  // START-003/AK7): Ergebnis, Einzelheiten, Abhilfe und Knöpfe, die sie ausführen.
  import { checkStatus, segments } from '../lib/remedy';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { CheckItem, FixAction, SystemFix } from '../lib/types';

  interface Props {
    items: CheckItem[];
    /** erneut prüfen, etwa nach einer Installation im Terminal */
    recheck: () => void | Promise<void>;
  }
  let { items, recheck }: Props = $props();

  // START-008/AK3, AK4: Installationsbefehl in einem Terminal auf dem Rechner; die Anfrage
  // nennt nur Engine und Voraussetzung.
  let fixing = $state(false);
  let note = $state<string | null>(null);
  let recheckOnFocus = false;
  async function fix(action: FixAction) {
    fixing = true;
    const r = await store.attempt(() => transport.invoke<SystemFix>('system.fix', { engine: action.engine, prereq: action.prereq }));
    fixing = false;
    if (!r) return;
    note = `Terminal ${r.terminal} geöffnet mit „${r.command}“. Nach der Installation prüft InfVR erneut, sobald dieses Fenster wieder aktiv ist.`;
    recheckOnFocus = true;
  }
  // Befehl kopieren (START-008/AK8)
  let copied = $state<string | null>(null);
  async function copy(command: string) {
    await navigator.clipboard.writeText(command);
    copied = command;
  }
  // START-008/AK9: Verweis auf eine Ansicht
  const views = ['start', 'templates', 'models', 'engines', 'settings'] as const;
  function goTo(view: string) {
    const tab = views.find((v) => v === view);
    if (tab) store.navigate = { tab };
  }

  // START-008/AK6: zurück im Fenster der Oberfläche erneut prüfen
  function onWindowFocus() {
    if (!recheckOnFocus) return;
    recheckOnFocus = false;
    note = null;
    void recheck();
  }
</script>

<svelte:window onfocus={onWindowFocus} />

{#if note}<p class="fix-note" role="status">{note}</p>{/if}
<ul class="checks">
  {#each items as item, i (i)}
    <li class="check {item.status}" data-testid={item.fix ? 'fix' : undefined}>
      <span class="state"><span class="dot"></span>{checkStatus[item.status]}</span>
      <div class="body">
        <span class="what">{item.title}</span>
        <span class="detail">{item.detail}</span>
        {#if item.remedy && item.remedy !== item.fix?.command}
          <p class="remedy">
            {#each segments(item.remedy) as seg, k (k)}{#if seg.kind === 'code'}<code>{seg.text}</code>{:else if seg.kind === 'link'}<a href={seg.text} target="_blank" rel="noreferrer">{seg.text}</a>{:else}{seg.text}{/if}{/each}
          </p>
        {/if}
        {#if item.fix}
          <div class="cmd">
            <code>{item.fix.command}</code>
            <button class="link copy" onclick={() => item.fix && copy(item.fix.command)}>{copied === item.fix.command ? 'Kopiert' : 'Kopieren'}</button>
          </div>
          {#if item.fix.unavailable}<p class="locked">Knopf gesperrt: {item.fix.unavailable}</p>{/if}
        {/if}
      </div>
      {#if item.fix || item.view}
        <div class="actions">
          {#if item.fix}
            <button
              class:primary={item.status === 'error'}
              onclick={() => item.fix && fix(item.fix)}
              disabled={fixing || !!item.fix.unavailable}
              title={item.fix.unavailable ?? 'Öffnet ein Terminal mit diesem Befehl; ein Passwort gibst du dort ein.'}>{item.fix.label}</button
            >
          {/if}
          {#if item.view}<button onclick={() => item.view && goTo(item.view.view)}>{item.view.label}</button>{/if}
        </div>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .fix-note {
    margin: 12px 0 0;
    padding: 10px 16px;
    border-radius: var(--radius-field);
    background: var(--blue-tint);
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
  .check.ok .state {
    color: var(--green-text);
  }
  .check.info .state {
    color: var(--blue-text);
  }
  .check.warning .state {
    color: var(--amber-text);
  }
  .check.error .state {
    color: var(--red-text);
  }
  .checks {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .check {
    display: grid;
    grid-template-columns: 112px minmax(0, 1fr) auto;
    gap: 6px 16px;
    align-items: start;
    padding: 11px 14px 11px 11px;
    border-top: 1px solid var(--line);
    border-left: 3px solid transparent;
  }
  .check.warning,
  .check.error {
    margin: 4px 0;
    border-top-color: transparent;
    border-radius: var(--radius-field);
  }
  .check.warning + .check,
  .check.error + .check {
    border-top-color: transparent;
  }
  .check.warning {
    border-left-color: var(--amber);
    background: color-mix(in srgb, var(--amber) 9%, transparent);
  }
  .check.error {
    border-left-color: var(--red);
    background: color-mix(in srgb, var(--red) 10%, transparent);
  }
  .state {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-height: 22px;
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
    white-space: nowrap;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  .what {
    font-weight: 600;
    line-height: 22px;
  }
  .detail {
    font-family: var(--font-mono);
    font-size: 12.5px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .remedy {
    margin: 4px 0 0;
  }
  .remedy code {
    padding: 1px 6px;
    border-radius: 6px;
    background: var(--surface-2);
    font-family: var(--font-mono);
    font-size: 12.5px;
  }
  .remedy a {
    overflow-wrap: anywhere;
  }
  .cmd {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 6px;
    padding: 6px 14px;
    border-radius: var(--radius-field);
    background: var(--well);
    color: var(--well-text);
  }
  .cmd code {
    flex: 1;
    min-width: 0;
    padding: 4px 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    font-size: 12.5px;
    line-height: 20px;
    user-select: all;
  }
  .cmd code::before {
    content: '$ ';
    color: var(--term-dim);
    user-select: none;
  }
  .cmd .copy {
    color: var(--term-blue);
    font-size: 12.5px;
  }
  .locked {
    margin: 2px 0 0;
    font-size: 12.5px;
    color: var(--muted);
  }
  .actions {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
    min-width: 150px;
  }
  @media (max-width: 639.98px) {
    .check {
      grid-template-columns: 1fr;
    }
    .actions {
      flex-direction: row;
      flex-wrap: wrap;
      min-width: 0;
    }
  }
</style>
