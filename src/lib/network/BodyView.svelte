<!-- Conteúdo vindo do app inspecionado: sempre renderizado como texto. -->
<script lang="ts">
  import Note from '../shared/Note.svelte'
  import { fieldText } from './body'
  import { formatBody, formatBytes, type Token } from './format'
  import type { Body } from './types'

  let { body, empty = '' }: { body: Body | null; empty?: string } = $props()
  const formatted = $derived(body?.kind === 'text' ? formatBody(body.text) : null)

  /** JSON destacado, quebrado em linhas para a numeração. */
  const lines = $derived.by(() => {
    if (formatted?.kind !== 'json' || !formatted.tokens) return null
    const out: Token[][] = [[]]
    for (const token of formatted.tokens) {
      if (token.kind !== 'plain' || !token.text.includes('\n')) {
        out.at(-1)!.push(token)
        continue
      }
      token.text.split('\n').forEach((part, i) => {
        if (i > 0) out.push([])
        if (part) out.at(-1)!.push({ kind: 'plain', text: part })
      })
    }
    return out
  })
</script>

{#if !body}
  <Note title="Sem corpo" text={empty} />
{:else if body.kind === 'form'}
  {#if body.truncated}
    <p class="warn">Valores truncados pelo limite de tamanho.</p>
  {/if}
  {#if body.fields.length}
    <dl class="kv">
      {#each body.fields as field}
        <dt>{field.name}</dt>
        <dd class:muted={field.fileName !== undefined}>{fieldText(field)}</dd>
      {/each}
    </dl>
  {:else}
    <Note title="Formulário vazio" />
  {/if}
{:else if body.kind === 'binary'}
  <Note
    title="Conteúdo binário"
    text="{[body.contentType, body.size === undefined ? '' : formatBytes(body.size)].filter(Boolean).join(', ')}. O SDK envia só o tipo e o tamanho."
  />
{:else if body.kind === 'unreadable'}
  <Note icon="alert" title="O SDK não conseguiu ler o corpo" text={body.reason} />
{:else if formatted}
  {#if body.truncated}
    <p class="warn">Truncado: o original tem {formatBytes(body.size)}. Copiar e cURL usam só a parte guardada.</p>
  {/if}
  {#if formatted.kind === 'binary'}
    <Note title="Conteúdo binário recebido como texto" text={formatBytes(body.size)} />
  {:else if lines}
    <pre class="code">{#each lines as line}<span class="ln">{#each line as token}{#if token.kind === 'plain'}{token.text}{:else}<span class={token.kind}>{token.text}</span>{/if}{/each}</span>{/each}</pre>
  {:else}
    <pre>{formatted.text}</pre>
  {/if}
{/if}

<style>
  pre { font: 12px/1.65 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  .code { counter-reset: line; }
  .ln { display: block; position: relative; min-height: 1.65em; padding-left: 34px; counter-increment: line; }
  .ln::before { content: counter(line); position: absolute; left: 0; width: 20px; text-align: right; color: var(--muted); opacity: 0.55; user-select: none; }
  .warn { margin-bottom: 8px; font-size: 12px; color: var(--warn); }
  .key { color: var(--muted); }
  .string { color: var(--ok); }
  .number, .literal { color: var(--live); }
</style>
