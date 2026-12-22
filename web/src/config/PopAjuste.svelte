<script lang="ts">
  import type { Ajuste } from '../gestao/tipos';
  import { recado } from '../nucleo/api';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';

  const { a, titulo, diz, de, onfecha, onguarda }: { a: Ajuste; titulo: string; diz: (v: string | number) => string; de: Origem; onfecha: () => void; onguarda: (v: string | number) => Promise<void> } = $props();
  // svelte-ignore state_referenced_locally
  let v = $state(a.valor);
  let erro = $state('');
  let indo = $state(false);
  async function vai(fecha: () => void, x: string | number = v): Promise<void> {
    indo = true;
    try {
      await onguarda(typeof x === 'string' ? x.trim() : x);
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop {titulo} {de} largura={340} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void vai(fecha); }}>
      {#if a.aceita.tipo === 'opcao'}
        <div class="pilha" role="radiogroup" aria-label={a.nome}>{#each a.aceita.opcoes as o (o)}<button type="button" class={['bt todo', { tinta: o === a.valor }]} role="radio" aria-checked={o === a.valor} disabled={indo} onclick={() => vai(fecha, o)}>{diz(o)}</button>{/each}</div>
      {:else if a.aceita.tipo === 'numero'}
        {const q = $derived(a.aceita)}
        <Passo nome={a.nome} texto={diz(v)} menos={Number(v) > q.min} mais={Number(v) < q.max} onmenos={() => (v = Math.max(q.min, Number(v) - q.passo))} onmais={() => (v = Math.min(q.max, Number(v) + q.passo))} />
        <input type="range" aria-label={a.nome} min={q.min} max={q.max} step={q.passo} value={Number(v)} oninput={(e) => (v = Number(e.currentTarget.value))} data-foco />
        <button class="bt tinta todo" disabled={indo}>Guardar</button>
      {:else}
        <input class="entrada" aria-label={a.nome} maxlength={a.aceita.maximo} data-foco bind:value={v} />
        <button class="bt tinta todo" disabled={indo}>Guardar</button>
      {/if}
      {#if !a.cumpre}<p class="miudo">A escolha fica guardada. Esta parte do sistema ainda não obedece a ela.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </form>
  {/snippet}
</Pop>

<style>
  input[type='range'] {
    width: 100%;
    height: var(--alvo);
    accent-color: var(--cor);
  }
</style>
