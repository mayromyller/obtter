<!-- Uma entrada de log: nível, hora com µs, origem e a mensagem inteira. -->
<script lang="ts">
  import type { CopyFeedback } from '../shared/copy-feedback.svelte'
  import { deviceFull } from '../shared/device'
  import Icon from '../shared/Icon.svelte'
  import type { Device } from '../shared/types'
  import { formatWhen, idsLabel, LEVEL_LABEL, LEVEL_LETTER, levelTone, logcatText, threadLabel } from './format'
  import type { LogEntry } from './types'

  let { entry, device, copy }: { entry: LogEntry; device: Device | null; copy: CopyFeedback } = $props()

  const lines = $derived(entry.message.split('\n'))
  const rest = $derived(lines.length > 1 ? '\n' + lines.slice(1).join('\n') : '')
  const size = $derived(entry.truncated ? 'cortada em 32 KB' : lines.length > 1 ? `${lines.length} linhas` : '')
  const ids = $derived(idsLabel(entry))
</script>

<article class="detail" aria-label="Detalhe do log">
  <div class="title">
    <span class="level {levelTone(entry.level)}">{LEVEL_LABEL[entry.level]}</span>
    <span class="fact">{formatWhen(entry.time)}</span>
    {#if ids}<span class="fact">{ids}</span>{/if}
  </div>

  {#if entry.previousRun}
    <div class="previous">
      <Icon name="history" size={13} />
      <span><strong>Execução anterior.</strong> Este crash derrubou o app antes da conexão atual. Foi lido do buffer de crash do Android e aparece uma vez só.</span>
    </div>
  {/if}

  <div class="actions">
    <button class="btn" onclick={() => copy.run(entry.message, 'message')} title="Atalho: c">
      <Icon name="copy" />{copy.label('message', 'Copiar mensagem')}
    </button>
    <button class="btn" onclick={() => copy.run(logcatText(entry), 'logcat')} title="No formato do logcat (threadtime)">
      <Icon name="copy" />{copy.label('logcat', 'Copiar linha do logcat')}
    </button>
  </div>

  <dl class="kv">
    <dt>tag</dt><dd>{entry.tag || '—'}</dd>
    <dt>nível</dt><dd>{LEVEL_LABEL[entry.level]} ({LEVEL_LETTER[entry.level]})</dd>
    <dt>thread</dt><dd>{threadLabel(entry)}</dd>
    <dt>dispositivo</dt><dd>{device ? deviceFull(device) : entry.deviceId}</dd>
  </dl>

  <div class="message-head">
    <h3>Mensagem</h3>
    {#if size}<small class:warn={entry.truncated}>{size}</small>{/if}
  </div>
  <pre class="message"><strong>{lines[0]}</strong>{rest}</pre>
</article>

<style>
  .detail { flex: 1; min-height: 0; overflow: auto; padding: 12px; }
  .title { display: flex; flex-wrap: wrap; align-items: baseline; gap: 12px; }
  .level { font-size: 17px; font-weight: 600; color: var(--text); }
  .level.bad { color: var(--bad); }
  .level.warn { color: var(--warn); }
  .fact { font-size: 12px; color: var(--muted); font-variant-numeric: tabular-nums; }

  .previous { display: flex; align-items: flex-start; gap: 8px; margin-top: 10px; padding: 8px 10px; font-size: 12px; border: 1px solid var(--warn); border-radius: var(--radius); }
  .previous :global(.icon) { margin-top: 2px; color: var(--warn); }
  .previous strong { font-weight: 600; }

  .actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 10px; }
  .kv { margin-top: 12px; grid-template-columns: 96px minmax(0, 1fr); }

  .message-head { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; margin: 14px 0 6px; }
  h3 { font-size: 12.5px; }
  small.warn { color: var(--warn); }
  .message { font-size: 12px; line-height: 1.65; white-space: pre-wrap; overflow-wrap: anywhere; tab-size: 4; user-select: text; }
  .message strong { font-weight: 600; }
</style>
