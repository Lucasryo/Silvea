<script lang="ts">
  import { onMount } from 'svelte';
  import type { Direcao } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import Icone from '../pecas/Icone.svelte';

  /** O dinheiro de hoje em duas linhas, para quem cuida dele. O resto mora no Caixa e na Direção. */
  interface Somas { entrou: number; saiu: number; a_entrar: number; a_sair: number }
  let s = $state.raw<Somas | null>(null);
  let meta = $state.raw<Direcao['meta'] | null>(null);
  let entrouMes = $state(0);
  const esconde = localStorage.getItem('silvea-esconde-valores') === '1';
  const R = (v: number): string => (esconde ? 'R$ \u2022\u2022\u2022' : reais(v));
  async function busca(): Promise<void> {
    try {
      if (sessao.pode('VerFinanceiro')) s = (await le<{ somas: Somas }>(`/caixa?de=${sessao.hoje}&ate=${sessao.hoje}`)).somas;
      if (sessao.pode('VerIndicadores')) {
        const d = await le<Direcao>(`/direcao?mes=${sessao.hoje.slice(0, 7)}`);
        meta = d.meta;
        entrouMes = d.previsao;
      }
    } catch {
      /* o cartão some, a tela do Caixa explica */
    }
  }
  onMount(() => {
    void busca();
    return vigia(['caixa', 'meta'], () => void busca());
  });
  const falta = $derived(s ? s.a_entrar - s.a_sair : 0);
</script>

{#snippet dinheiro(v: number)}{#if esconde}R$ •••{:else}<small>R$</small> {reais(v).replace(/^R\$\s*/, '')}{/if}{/snippet}

{#if s}
  <section class="bandeja" aria-labelledby="t-din">
    <header><h2 id="t-din" class="cresce">Dinheiro de hoje</h2><a class="dedo" href={sessao.pode('VerIndicadores') ? '/direcao' : '/caixa'} {@attach liga}>{sessao.pode('VerIndicadores') ? 'Direção' : 'Caixa'}<Icone nome="dir" t={14} /></a></header>
    <div class="miolo">
      <div class="dois">
        <p><span>Entrou</span><strong class="valor">{@render dinheiro(s.entrou)}</strong></p>
        <p><span>Saiu</span><strong class="valor">{@render dinheiro(s.saiu)}</strong></p>
      </div>
      {#if s.a_entrar || s.a_sair}<p class="nota">Falta confirmar {[s.a_entrar && `${R(s.a_entrar)} de entrada`, s.a_sair && `${R(s.a_sair)} de saída`].filter(Boolean).join(' e ')}{falta < 0 ? '. Hoje sai mais do que entra.' : '.'}</p>{/if}
      {#if meta}
        <div class="meta"><Tubo p={entrouMes / meta.valor} cor={meta.falta > 0 ? 'var(--cor)' : 'var(--feito)'} />
          <p class="nota"><b>{Math.round((entrouMes / meta.valor) * 100)}% da meta</b> no fim do mês{meta.falta > 0 ? `, faltam ${R(meta.falta)}` : ''}</p></div>
      {/if}
    </div>
  </section>
{/if}

<style>
  h2 {
    font-size: 13px;
    font-weight: 500;
    letter-spacing: 0;
  }
  header a {
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 4px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  header a:hover {
    color: var(--cor);
  }
  .miolo {
    display: grid;
    align-content: space-between;
    gap: 12px;
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .dois span,
  .nota {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .meta {
    display: grid;
    gap: 8px;
    padding-top: 13px;
    border-top: 1px solid var(--linha);
  }
  b {
    color: var(--tinta);
    font-weight: 600;
  }
</style>
