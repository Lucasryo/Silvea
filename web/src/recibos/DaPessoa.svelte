<script lang="ts">
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import AbertoDaPessoa from '../pix/AbertoDaPessoa.svelte';
  import { faltaNoPapel, mesmaPessoa, mesmoRecebedor } from './regra';
  import type { DoAno, Pago, PagoNoAno, Recibo } from './tipos';

  /** O que a pessoa pagou neste ano, com o recibo de cada um. */
  const { id, nome }: { id: Id; nome: string } = $props();
  const ano = Number(sessao.hoje.slice(0, 4));
  const da = $derived(sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro'));
  const f = new Fonte(() => le<DoAno>(`/pacientes/${id}/pagamentos?ano=${ano}`));
  $effect(() => {
    void id;
    void f.busca();
    return vigia(['recibo', 'caixa'], f.busca);
  });
  let todos = $state(false);
  const itens = $derived([...(f.dado?.itens ?? [])].reverse());
  const vistos = $derived(todos ? itens : itens.slice(0, 5));
  /** Os que ainda não têm papel e saem no mesmo nome cabem num recibo só. */
  const juntos = $derived.by(() => {
    const l = itens.filter((i) => !i.recibo && !faltaNoPapel(i.recebeu));
    const a = l[0];
    return a ? l.filter((i) => mesmaPessoa({ nome: i.pagador, cpf: i.cpf }, { nome: a.pagador, cpf: a.cpf }) && mesmoRecebedor(i.recebeu, a.recebeu)).slice(0, 50) : [];
  });
  let pop = $state.raw<{ q: 'pago'; p: Pago; t: string; de: Origem } | { q: 'recibo'; r: Recibo; novo: boolean; de: Origem } | { q: 'ano'; de: Origem } | null>(null);
  let indo = $state(false);
  const some = (): void => void (pop = null);
  async function toca(i: PagoNoAno, de: Origem): Promise<void> {
    if (!i.recibo) return void (pop = { q: 'pago', p: { id: i.lancamento_id, valor: i.valor, dia: i.dia, paciente: { id, nome } }, t: i.descricao, de });
    try {
      const l = await le<Lista<Recibo>>(`/recibos?lancamento_id=${i.lancamento_id}`);
      const r = l.itens.find((x) => !x.cancelado_em);
      if (r) pop = { q: 'recibo', r, novo: false, de };
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  async function umSo(de: Origem): Promise<void> {
    indo = true;
    try {
      const r = await pede<Recibo>('POST', '/recibos', { id: uuid7(), lancamentos: juntos.map((i) => i.lancamento_id) }, { repete: true });
      pop = { q: 'recibo', r, novo: true, de };
      void f.busca();
    } catch (e) {
      avisos.ruim(recado(e));
    } finally {
      indo = false;
    }
  }
</script>

<AbertoDaPessoa {id} />
<section class="bandeja" aria-labelledby="t-recibos">
  <header><h2 id="t-recibos" class="cresce">Pago em {ano}{#if f.dado?.itens.length}, {reais(f.dado.itens.reduce((s, i) => s + i.valor, 0))}{/if}</h2><button class="bt solto" onclick={(e) => (pop = { q: 'ano', de: origemDe(e) })}>Imposto de renda</button></header>
  <div class="miolo">
    {#if f.erro}<p class="erro" role="alert">{f.erro} <button class="bt link" onclick={f.busca}>Tentar de novo</button></p>
    {:else if f.dado && !itens.length}<p class="apoio">Nada pago neste ano. Quando entrar, o recibo de cada pagamento fica aqui.</p>
    {:else}
      <ul>{#each vistos as i (i.lancamento_id)}<li><span class="dia">{diaCurto(i.dia)}</span><span class="cresce corta">{i.descricao}</span><b>{reais(i.valor)}</b>{#if i.recibo || da}<button class={['bt', { solto: i.recibo }]} aria-label="{i.recibo ? `Abrir o recibo ${i.recibo}` : 'Dar recibo'}, {i.descricao}, {reais(i.valor)}" onclick={(e) => toca(i, origemDe(e))}>{i.recibo ?? 'Dar recibo'}</button>{/if}</li>{/each}</ul>
      {#if itens.length > 5 && !todos}<button class="bt link" onclick={() => (todos = true)}>Ver os {itens.length}</button>{/if}
      {#if da && juntos.length > 1}<button class="bt" disabled={indo} onclick={(e) => umSo(origemDe(e))}>Um recibo só para os {juntos.length} sem papel, {reais(juntos.reduce((s, i) => s + i.valor, 0))}</button>{/if}
    {/if}
  </div>
</section>

{#if pop}{const x = $derived(pop)}
  {#if x.q === 'pago'}{#await import('./PopPago.svelte') then { default: PopPago }}<PopPago p={x.p} titulo={x.t} caixa de={x.de} onfecha={some} />{/await}
  {:else if x.q === 'recibo'}{#await import('./PopRecibo.svelte') then { default: PopRecibo }}<PopRecibo r={x.r} novo={x.novo} de={x.de} onfecha={some} onmudou={f.busca} />{/await}
  {:else}{#await import('./PopAnual.svelte') then { default: PopAnual }}<PopAnual paciente={id} {nome} de={x.de} onfecha={some} />{/await}{/if}
{/if}

<style>
  h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .miolo {
    padding: 4px 12px;
  }
  .miolo > .apoio,
  .miolo > .bt {
    margin-block: 8px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 46px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .dia {
    width: 40px;
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  li .bt {
    min-width: 104px;
  }
  .corta {
    min-width: 0;
  }
</style>
