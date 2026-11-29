<!-- Requisição em cima, resposta embaixo. Na Overview, o resumo (`hero`) vem antes. -->
<script lang="ts">
  import Note from '../shared/Note.svelte'
  import BodyView from './BodyView.svelte'
  import CopyMenu from './CopyMenu.svelte'
  import { formatDuration, queryParams, statusTitle, statusTone } from './display'
  import { network, type RequestTab, type ResponseTab } from './store.svelte'
  import type { NetworkDetail } from './types'

  let { detail, hero = false }: { detail: NetworkDetail; hero?: boolean } = $props()

  const requestTabs: [RequestTab, string][] = [['params', 'Params'], ['headers', 'Headers'], ['body', 'Corpo']]
  const responseTabs: [ResponseTab, string][] = [['body', 'Corpo'], ['headers', 'Headers']]

  const params = $derived(queryParams(detail.url))
  const title = $derived(statusTitle(detail))
  const tone = $derived(statusTone(detail))
  const verb = $derived(detail.method.toUpperCase())
  const noRequestBody = $derived(
    verb === 'GET' || verb === 'HEAD' ? `Requisições ${verb} como esta não enviam conteúdo.` : 'A requisição não enviou conteúdo.',
  )
</script>

<article class="detail" aria-label="Detalhe da requisição">
  {#if hero}
    <header class="hero">
      <div class="status {tone}">
        <strong>{title}</strong>
        <span class="facts">
          {#if detail.duration !== null}<span>{formatDuration(detail.duration)}</span>{/if}
          <span>{new Date(detail.startedAt).toLocaleTimeString()}</span>
        </span>
      </div>
      <div class="request-url">
        <b class="method">{detail.method}</b><code>{detail.url}</code>
        <!-- TODO(design): botão primário Reenviar aqui. O app ainda não reenvia requisições. -->
      </div>
      <div class="actions">
        <CopyMenu id="copy-overview" {detail} label="Copiar como" />
        <!-- TODO(design): à direita, o arquivo que disparou a chamada (ex.: AuthProvider.tsx:41), quando o SDK capturar a pilha. -->
      </div>
      <!-- TODO(design): barra de tempos (Conexão, Envio, Espera, Download), quando o SDK medir as etapas. -->
    </header>
  {/if}

  <section class="pane request" aria-label="Requisição">
    <div class="pane-head">
      <h3>Requisição</h3>
      <div class="tabs" role="tablist" aria-label="Partes da requisição">
        {#each requestTabs as [id, label] (id)}
          <button role="tab" aria-selected={network.requestTab === id} onclick={() => (network.requestTab = id)}>{label}</button>
        {/each}
      </div>
    </div>
    <div class="scroll" role="tabpanel">
      {#if network.requestTab === 'params'}
        {#if params.length}
          <dl class="kv">
            {#each params as [name, value]}<dt>{name}</dt><dd>{value}</dd>{/each}
          </dl>
        {:else}
          <Note title="Sem query params" text="A URL não leva parâmetros." />
        {/if}
      {:else if network.requestTab === 'headers'}
        {#if detail.requestHeaders.length}
          <dl class="kv">
            {#each detail.requestHeaders as [name, value]}<dt>{name}</dt><dd>{value}</dd>{/each}
          </dl>
        {:else}
          <Note title="Nenhum header capturado" />
        {/if}
      {:else}
        {#key detail.seq}<BodyView body={detail.requestBody} empty={noRequestBody} />{/key}
      {/if}
    </div>
  </section>

  <section class="pane response" aria-label="Resposta">
    <div class="pane-head">
      <h3>Resposta</h3>
      {#if !hero}
        <span class="result">
          <b class="scode {tone}" {title}>{title}</b>
          {#if detail.duration !== null}<span class="when">{formatDuration(detail.duration)}</span>{/if}
        </span>
      {/if}
      <div class="tabs" role="tablist" aria-label="Partes da resposta">
        {#each responseTabs as [id, label] (id)}
          <button role="tab" aria-selected={network.responseTab === id} onclick={() => (network.responseTab = id)}>{label}</button>
        {/each}
      </div>
    </div>
    <div class="scroll" role="tabpanel">
      {#if detail.state === 'pending' && !detail.responseBody && !detail.responseHeaders.length}
        <Note icon="clock" title="Aguardando o servidor" text="A resposta aparece aqui assim que chegar." />
      {:else if detail.state === 'failed' && !detail.responseBody && !detail.responseHeaders.length}
        <Note icon="alert" title="Sem resposta: {title.toLowerCase()}" text="Nada chegou do servidor." />
      {:else if network.responseTab === 'body'}
        {#key detail.seq}<BodyView body={detail.responseBody} empty="A resposta não trouxe conteúdo." />{/key}
      {:else if detail.responseHeaders.length}
        <dl class="kv">
          {#each detail.responseHeaders as [name, value]}<dt>{name}</dt><dd>{value}</dd>{/each}
        </dl>
      {:else}
        <Note title="Nenhum header capturado" />
      {/if}
    </div>
  </section>
</article>

<style>
  .detail { display: flex; flex-direction: column; height: 100%; min-width: 0; min-height: 0; }
  .method { font: 600 11px var(--mono); color: var(--muted); }

  .hero { display: flex; flex-direction: column; gap: 10px; padding: 12px; border-bottom: 1px solid var(--line); }
  .status { display: flex; flex-wrap: wrap; align-items: baseline; gap: 10px; }
  .status strong { font-size: 17px; font-weight: 600; }
  .status.warn strong { color: var(--warn); }
  .status.bad strong { color: var(--bad); }
  .facts { display: flex; gap: 12px; font-size: 12px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .request-url { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 4px 12px; background: var(--bg); border: 1px solid var(--line); border-radius: var(--radius); }
  .request-url code { flex: 1; min-width: 0; font-size: 12px; overflow-wrap: anywhere; user-select: all; }
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }

  .pane { display: flex; flex-direction: column; min-height: 0; }
  .request { flex: none; height: 30%; min-height: 96px; max-height: 60%; resize: vertical; overflow: hidden; border-bottom: 1px solid var(--line); }
  .response { flex: 1; }
  .pane-head { display: flex; align-items: center; gap: 8px; padding: 7px 12px; }
  .pane-head h3 { flex: none; font-size: 12.5px; font-weight: 600; }
  .pane-head .tabs { margin-left: auto; }
  .result { display: flex; align-items: center; gap: 8px; min-width: 0; overflow: hidden; }
  .scode { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12.5px; font-weight: 600; }
  .scode.warn { color: var(--warn); }
  .scode.bad { color: var(--bad); }
  .scode.wait { color: var(--muted); }
  .when { flex: none; font: 11px var(--mono); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .scroll { flex: 1; min-height: 0; overflow: auto; padding: 0 12px 12px; }
</style>
