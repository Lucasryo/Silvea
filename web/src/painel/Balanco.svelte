<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';

  /** Duas portas para a gerência: o dia numa folha e quem saiu triste. */
  let o = $state.raw<{ respostas: number; nps: number | null; itens: unknown[] } | null>(null);
  const busca = (): Promise<void> => le<NonNullable<typeof o>>(`/opinioes?de=${somaDias(sessao.hoje, -29)}&ate=${sessao.hoje}&abertas=true`).then((r) => void (o = r), () => {});
  onMount(() => {
    void busca();
    return vigia(['opiniao'], () => void busca());
  });
  const diz = $derived(!o ? 'O que os pacientes acharam' : o.itens.length ? `${plural(o.itens.length, 'pessoa saiu triste e espera', 'pessoas saíram tristes e esperam')} resposta` : o.respostas ? `${plural(o.respostas, 'resposta', 'respostas')} em 30 dias, ninguém esperando` : 'Ninguém respondeu nos últimos 30 dias');
</script>

<nav class="cartao" aria-label="Relatórios do dia">
  <a href="/relatorios/dia" {@attach liga}><Icone nome="papel" t={18} /><span class="cresce"><b>O dia numa folha</b><small>Para fechar, conferir e imprimir</small></span><Icone nome="dir" t={18} /></a>
  <a href="/relatorios/opiniao" {@attach liga}><Icone nome="coracao" t={18} /><span class="cresce"><b>Opinião</b><small>{diz}</small></span><Icone nome="dir" t={18} /></a>
</nav>

<style>
  nav {
    padding: 2px 16px;
  }
  a {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 54px;
    color: inherit;
    text-decoration: none;
  }
  a + a {
    border-top: 1px solid var(--linha);
  }
  a:hover b {
    color: var(--link);
  }
  a > :global(svg) {
    color: var(--tinta-3);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
</style>
