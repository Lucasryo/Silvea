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

{#if s}
  <a class="cartao carta sobe" style:--i={2} href={sessao.pode('VerIndicadores') ? '/direcao' : '/caixa'} {@attach liga}>
    <span class="linha larga"><h2>Dinheiro de hoje</h2><Icone nome="dir" t={18} /></span>
    <span class="dois"><span><small>Entrou</small><strong>{R(s.entrou)}</strong></span><span><small>Saiu</small><strong>{R(s.saiu)}</strong></span></span>
    {#if s.a_entrar || s.a_sair}<small>Falta confirmar {[s.a_entrar && `${R(s.a_entrar)} de entrada`, s.a_sair && `${R(s.a_sair)} de saída`].filter(Boolean).join(' e ')}{falta < 0 ? '. Hoje sai mais do que entra.' : '.'}</small>{/if}
    {#if meta}<Tubo p={entrouMes / meta.valor} cor={meta.falta > 0 ? 'var(--cor)' : 'var(--feito)'} /><small>{meta.falta > 0 ? `Este mês deve fechar a ${R(meta.falta)} da meta.` : 'Este mês deve passar da meta.'}</small>{/if}
  </a>
{/if}

<style>
  a {
    display: grid;
    gap: 10px;
    padding: 18px 20px;
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  small {
    display: block;
    font-size: 13.5px;
    color: var(--tinta-2);
  }
  strong {
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
    white-space: nowrap;
  }
</style>
