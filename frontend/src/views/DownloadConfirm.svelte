<script lang="ts">
  // Rückfrage vor dem Laden: Quelle, Größe, Ziel und freier Platz; der Befehl ist einsehbar
  // (UI-007/AK2, UI-010/AK4).
  import { formatBytes } from '../lib/format';
  import type { DownloadConfirm } from '../lib/types';

  interface Props {
    ask: DownloadConfirm;
    onconfirm: () => void;
    onclose: () => void;
  }
  let { ask, onconfirm, onclose }: Props = $props();
</script>

<div class="scrim">
  <div class="dialog float" role="dialog" aria-modal="true" aria-labelledby="dl-confirm-title" data-testid="download-confirm">
    <h2 id="dl-confirm-title">Laden: {ask.title}</h2>
    <dl>
      <dt>Quelle</dt><dd class="mono">{ask.source}</dd>
      <dt>Größe</dt><dd>{ask.size}</dd>
      <dt>Ziel</dt><dd class="mono">{ask.target}</dd>
      <dt>Freier Platz</dt><dd>{ask.free_bytes != null ? formatBytes(ask.free_bytes) : 'nicht ermittelbar'}</dd>
    </dl>
    <details>
      <summary>Befehl anzeigen</summary>
      <code class="mono output">{ask.command}</code>
    </details>
    <div class="actions">
      <button onclick={onclose}>Abbrechen</button>
      <button class="primary" onclick={onconfirm}>Laden</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    z-index: 90;
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 12px;
    margin: 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  code {
    display: block;
    margin-top: 8px;
    overflow-wrap: anywhere;
  }
</style>
