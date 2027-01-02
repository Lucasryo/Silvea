<script lang="ts">
  import { qualParcela } from '../dinheiro/tipos';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, diaFalado } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { contas, type Balcao, type Conta } from './chave';

  /** O que a pessoa ainda deve, com ou sem horário na agenda: cada parcela com o dia dela, e receber ali mesmo. */
  const { id }: { id: Id } = $props();
  let b = $state.raw<Balcao | null>(null);
  let pop = $state.raw<{ conta?: Id | undefined; outra_vez?: Id; de: Origem } | null>(null);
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
  /** O dinheiro voltou inteiro: não é dívida, e só se cobra se alguém escolher. */
  const voltaram = $derived(b?.devolvidos ?? []);
  const vistas = $derived(todas ? l : l.slice(0, 6));
  const diz = (c: Conta): string => {
    if (!c.aberta) return c.diz;
    const d = diaFalado(c.aberta.vence_em, sessao.hoje).toLowerCase();
    return [qualParcela(c.aberta), `${c.aberta.atrasado ? 'venceu' : 'vence'} ${/^\d/.test(d) ? 'em ' : ''}${d}`].filter(Boolean).join(', ');
  };
</script>

{#if b && (l.length || voltaram.length)}
  <section class="bandeja" aria-labelledby="t-aberto">
    <header><h2 id="t-aberto" class="cresce">{l.length ? `Em aberto, ${reais(l.reduce((s, c) => s + c.valor, 0))}` : 'Nada em aberto'}</h2>{#if b.credito}<span class="miudo">{reais(b.credito)} de crédito</span>{/if}</header>
    <div class="miolo">
      <ul>{#each vistas as c (c.k)}<li><span class="cresce"><b>{c.nome}</b><small class={{ venceu: c.aberta?.atrasado }}>{diz(c)}</small></span><b class="num">{reais(c.valor)}</b><button class="bt" aria-label="Receber {c.nome}, {diz(c)}, {reais(c.valor)}" onclick={(e) => (pop = { conta: c.k, de: origemDe(e) })}>Receber</button></li>{/each}{#each voltaram as x (x.id)}<li><span class="cresce"><b>{x.nome}</b><small>devolvido em {diaCurto(x.dia)}, não se cobra sozinho</small></span><span class="num">{reais(x.valor)}</span><button class="bt solto" aria-label="Cobrar {x.nome} de novo, {reais(x.valor)}" onclick={(e) => (pop = { outra_vez: x.id, de: origemDe(e) })}>Cobrar de novo</button></li>{/each}</ul>
      {#if l.length > 6 && !todas}<button class="bt link" onclick={() => (todas = true)}>Ver as {l.length}</button>{/if}
    </div>
  </section>
{/if}
{#if pop && b}{const x = $derived(pop)}{const y = $derived(b)}{#await import('./PopReceber.svelte') then { default: PopReceber }}<PopReceber b={y} de={x.de} inicial={{ conta: x.conta, outra_vez: x.outra_vez }} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}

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
