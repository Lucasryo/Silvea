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

<nav class="cartao sobe" style:--i={3} aria-label="Relatórios do dia">
  <a href="/relatorios/dia" {@attach liga}><i><Icone nome="papel" t={18} /></i><span class="cresce"><b>O dia numa folha</b><small>Para fechar, conferir e imprimir</small></span><Icone nome="dir" t={18} /></a>
  <a href="/relatorios/opiniao" {@attach liga}><i class={{ triste: o?.itens.length }}><Icone nome="coracao" t={18} /></i><span class="cresce"><b>Opinião</b><small>{diz}</small></span><Icone nome="dir" t={18} /></a>
</nav>

<style>
  nav {
    padding: 6px 20px;
  }
  a {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 66px;
    color: inherit;
    text-decoration: none;
  }
  a + a {
    border-top: 1px solid var(--linha);
  }
  a:hover b {
    color: var(--link);
  }
  i {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    flex: none;
    border-radius: 12px;
    background: var(--suave);
    color: var(--link);
  }
  .triste {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13.5px;
    color: var(--tinta-2);
  }
</style>
