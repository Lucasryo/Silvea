<script lang="ts">
  import type { Origem } from '../../pecas/lugar';
  import { aprende, despensa, medidas, type Mesa } from './mesa.svelte';
  import Refeicao from './Refeicao.svelte';
  import { comQuanto } from './regra';
  import type { Alimento, Item, Refeicao as R } from './tipos';

  /** As refeições em colunas, com o que se ensina no caminho: uma medida, uma receita, um alimento novo. Serve ao plano e ao que a pessoa comeu. */
  interface Props { m: Mesa; vez: string; onvez: (id: string) => void; ontrocas?: ((r: R, i: Item, de: Origem) => void) | undefined }
  const { m, vez, onvez, ontrocas }: Props = $props();
  type Q = { q: 'medida'; r: R; i: Item; de: Origem } | { q: 'receita'; id: string | null; nome: string; r: string; de: Origem } | { q: 'alimento'; nome: string; r: string; de: Origem };
  let pop = $state.raw<Q | null>(null);
  const fecha = (): void => void (pop = null);
  function entra(r: string, a: Alimento | null): void {
    if (!a) return;
    const i = m.poe(r, a);
    setTimeout(() => { const x = document.querySelector<HTMLInputElement>(`[data-q="${i.id}"]`); x?.focus(); x?.select(); }, 180);
  }
</script>

<div class="caixa"><table>
  <caption class="so-leitor">Refeições do dia</caption>
  <colgroup><col /><col class="cq" /><col class="cg" /><col class="cn" /><col class="cn" /><col class="cn" /><col class="cn" /><col class="ca" /></colgroup>
  <thead><tr><th scope="col">Comida</th><th scope="col">Quanto</th><th scope="col" class="num">Peso</th><th scope="col" class="num">kcal</th><th scope="col" class="num">Prot.</th><th scope="col" class="num">Carb.</th><th scope="col" class="num">Gord.</th><th><span class="so-leitor">Ações</span></th></tr></thead>
  {#each m.refeicoes as r (r.id)}<Refeicao {m} {r} {vez} {onvez} {ontrocas} onmedida={(q, i, de) => (pop = { q: 'medida', r: q, i, de })} onreceita={(x, n, q, de) => (pop = { q: 'receita', id: x, nome: n, r: q, de })} onalimento={(n, q, de) => (pop = { q: 'alimento', nome: n, r: q, de })} />{/each}
</table></div>

{#if pop}
  {const de = $derived(pop.de)}
  {#if pop.q === 'medida'}{const x = $derived(pop)}{#await import('./PopMedida.svelte') then { default: P }}<P alimento={x.i.nome} tem={medidas(x.i)} {de} onfecha={fecha} onpronto={(y, n) => { aprende(x.i.alimento_id, y); m.mudaItem(x.r.id, x.i.id, (z) => comQuanto({ ...z, medida: y.nome }, despensa.get(z.alimento_id), n)); }} />{/await}
  {:else if pop.q === 'receita'}{const x = $derived(pop)}{#await import('./PopReceita.svelte') then { default: P }}<P id={x.id} nome={x.nome} {de} onfecha={fecha} onpronto={(a) => (x.id ? void 0 : entra(x.r, a))} />{/await}
  {:else}{const x = $derived(pop)}{#await import('./PopAlimento.svelte') then { default: P }}<P nome={x.nome} {de} onfecha={fecha} onpronto={(a) => entra(x.r, a)} />{/await}{/if}
{/if}

<style>
  /* A tabela olha para o próprio espaço, não para a tela: dentro da consulta ela tem bem menos. */
  .caixa {
    container: refeicoes / inline-size;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }
  .cq {
    width: 236px;
  }
  .cg {
    width: 76px;
  }
  .cn {
    width: 62px;
  }
  .ca {
    width: 118px;
  }
  thead th {
    height: 30px;
    padding: 0 6px;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 500;
    text-align: left;
  }
  thead th:first-child {
    padding-left: 60px;
  }
  thead .num {
    text-align: right;
  }
  @container refeicoes (max-width: 860px) {
    table,
    thead {
      display: block;
    }
    thead {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }
</style>
