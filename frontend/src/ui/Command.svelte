<script lang="ts">
  // Befehl eines Templates (FLAG-006, FLAG-008, FLAG-010): Vorschau, Bearbeitung in beide
  // Richtungen, Freitext-Argumente und Umgebungsvariablen.
  import Confirm from './Confirm.svelte';
  import CopyButton from './CopyButton.svelte';
  import { editor } from './draft.svelte';
  import Menu from './Menu.svelte';

  let preview = $derived(editor.preview);
  let kind = $derived<'command' | 'config'>(preview?.config_file != null ? 'config' : 'command');
  let source = $derived(kind === 'config' ? (preview?.config_file ?? '') : (preview?.line ?? ''));
  let text = $state<string | null>(null);
  let error = $state<string | null>(null);
  let reveal = $state(false);

  let duplicates = $derived.by(() => {
    const s = editor.draft?.settings;
    if (!s) return [];
    const set = new Set(Object.keys(s.values));
    return s.raw_extra.filter((t) => t.startsWith('-') && set.has(t.split('=')[0]));
  });

  async function apply() {
    if (text === null) return;
    error = await editor.parse(kind, text);
    if (!error) text = null;
  }
  async function copyRevealed() {
    reveal = false;
    const line = await editor.revealedLine();
    if (line) await navigator.clipboard.writeText(line);
  }
</script>

{#if editor.draft}
  <div class="command">
    <section>
      <div class="row">
        <h3 class="grow">So startet InfVR die Engine</h3>
        <CopyButton text={preview?.line ?? ''} label="Befehl kopieren" />
        <Menu label="Weitere Wege zu kopieren" items={[{ label: 'Mit geheimen Werten kopieren', icon: 'key', onselect: () => (reveal = true) }]} />
      </div>
      {#if preview}
        <p class="mono output line" data-testid="command-preview">{#each preview.segments as seg}<span class="part {seg.kind}">{seg.text}</span>{' '}{/each}</p>
      {/if}
      {#if editor.previewError}<p class="error-text">{editor.previewError}</p>{/if}
    </section>

    <section>
      <h3><label for="edit-command">{kind === 'config' ? 'Konfigurationsdatei bearbeiten' : 'Befehl bearbeiten'}</label></h3>
      <p class="muted small">{kind === 'config' ? 'Geänderter Text wird in die Bedienelemente übernommen.' : 'Einen vorhandenen Befehl einfügen; seine Werte erscheinen danach unter „Parameter“.'}</p>
      <textarea
        id="edit-command"
        class="mono"
        rows={kind === 'config' ? 14 : 5}
        value={text ?? source}
        oninput={(e) => (text = e.currentTarget.value)}
      ></textarea>
      {#if error}<p class="error-text" data-testid="config-error">{error}</p>{/if}
      {#if text !== null && text !== source}
        <div class="row">
          <button class="primary" onclick={apply}>Übernehmen</button>
          <button class="ghost" onclick={() => ((text = null), (error = null))}>Verwerfen</button>
        </div>
      {/if}
    </section>

    <div class="two">
      <section>
        <h3><label for="raw-extra">Freitext-Argumente</label></h3>
        <p class="muted small">Werden unverändert angehängt, eines je Zeile.</p>
        <textarea
          id="raw-extra"
          class="mono"
          rows="4"
          value={editor.draft.settings.raw_extra.join('\n')}
          onchange={(e) => editor.draft && (editor.draft.settings.raw_extra = e.currentTarget.value.split('\n').filter((x) => x.trim()))}
        ></textarea>
        {#each duplicates as d}<p class="warn-text small">{d} wiederholt einen gesetzten Parameter.</p>{/each}
      </section>
      <section>
        <h3><label for="env">Umgebungsvariablen</label></h3>
        <p class="muted small">NAME=Wert je Zeile. <span class="mono">@geheim:name</span> verweist auf die Zugangsdaten.</p>
        <textarea id="env" class="mono" rows="4" value={editor.envText()} onchange={(e) => editor.setEnv(e.currentTarget.value)} placeholder="HIP_VISIBLE_DEVICES=0"></textarea>
      </section>
    </div>
  </div>
{/if}
{#if reveal}
  <Confirm title="Geheime Werte kopieren?" text="Der Befehl liegt danach mit allen geheimen Werten im Klartext in der Zwischenablage." confirm="Kopieren" danger onconfirm={copyRevealed} oncancel={() => (reveal = false)} />
{/if}

<style>
  .command {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
  }
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 8px;
  }
  .two {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr));
    gap: 24px;
  }
  textarea {
    width: 100%;
    resize: vertical;
  }
  /* Farben wie im Terminal, deshalb auf dessen Grund */
  .line {
    background: var(--well);
    color: var(--well-text);
    line-height: 1.8;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 13px;
  }
  .part.flag {
    color: var(--term-blue);
    font-weight: 700;
  }
  .part.value,
  .part.model {
    color: var(--term-ok);
  }
  .part.program {
    color: var(--term-dim);
  }
  .part.env {
    font-style: italic;
  }
  .part.raw {
    color: var(--term-warn);
    text-decoration: underline dotted;
  }
</style>
