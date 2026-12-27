<script lang="ts">
  import { qualParcela } from '../dinheiro/tipos';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { contas, type Balcao, type Conta } from './chave';

  /** O que a pessoa ainda deve, com ou sem horário na agenda: cada parcela com o dia dela, e receber ali mesmo. Serviço feito fora de hora marcada entra por aqui. */
  const { id }: { id: Id } = $props();
  let b = $state.raw<Balcao | null>(null);
  let pop = $state.raw<{ conta?: Id; outra?: boolean; de: Origem } | null>(null);
  let todas = $state(false);
  const recebe = $derived(sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro'));
  const busca = (): void => void le<Balcao>(`/balcao/paciente/${id}`).then((x) => (b = x), () => {});
  $effect(() => {
    void id;
    void passos.vez;
    if (!recebe) return;
    busca();
    return vigia(['caixa', 'orcamento', 'producao'], busca);
  });
  const l = $derived<Conta[]>(b ? contas(b) : []);
  const vistas = $derived(todas ? l : l.slice(0, 6));
  const diz = (c: Conta): string => {
    if (!c.aberta) return c.diz;
    const d = diaFalado(c.aberta.vence_em, sessao.hoje).toLowerCase();
    return [qualParcela(c.aberta), `${c.aberta.atrasado ? 'venceu' : 'vence'} ${/^\d/.test(d) ? 'em ' : ''}${d}`].filter(Boolean).join(', ');
  };
</script>

{#if b}
  <section class="bandeja" aria-labelledby="t-aberto">
    <header><h2 id="t-aberto" class="cresce">{l.length ? `Em aberto, ${reais(l.reduce((s, c) => s + c.valor, 0))}` : 'Nada em aberto'}</h2>{#if b.credito}<span class="miudo">{reais(b.credito)} de crédito</span>{/if}<button class="bt solto" onclick={(e) => (pop = { outra: true, de: origemDe(e) })}>Cobrar um serviço</button></header>
    {#if l.length}<div class="miolo">
      <ul>{#each vistas as c (c.k)}<li><span class="cresce"><b>{c.nome}</b><small class={{ venceu: c.aberta?.atrasado }}>{diz(c)}</small></span><b class="num">{reais(c.valor)}</b><button class="bt" aria-label="Receber {c.nome}, {diz(c)}, {reais(c.valor)}" onclick={(e) => (pop = { conta: c.k, de: origemDe(e) })}>Receber</button></li>{/each}</ul>
      {#if l.length > 6 && !todas}<button class="bt link" onclick={() => (todas = true)}>Ver as {l.length}</button>{/if}
    </div>{/if}
  </section>
{/if}
{#if pop && b}{const x = $derived(pop)}{const y = $derived(b)}{#await import('./PopReceber.svelte') then { default: PopReceber }}<PopReceber b={y} de={x.de} inicial={{ conta: x.conta, outra: x.outra ?? false }} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}

<style>
  ul {
    display: grid;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    padding: 6px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li b {
    font-weight: 550;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .venceu {
    color: var(--critico);
  }
</style>
