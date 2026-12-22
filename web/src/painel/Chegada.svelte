<script lang="ts">
  import { onMount } from 'svelte';
  import { le } from '../nucleo/api';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Lista, Paciente } from '../nucleo/tipos';
  import type { Casa } from '../primeiro/passos';

  /** Enquanto a clínica não marca o primeiro horário, a tela Hoje chama para os seis passos. Na primeira vez, leva direto. */
  const CHAVE = 'silvea.comecou';
  let casa = $state.raw<Casa | null>(null);
  let p = $state.raw<typeof import('../primeiro/passos') | null>(null);
  onMount(async () => {
    if (localStorage.getItem(CHAVE) === sessao.clinica!.id) return;
    try {
      const { primeiroMarcado, buscaCasa } = await import('../primeiro/busca');
      if (await primeiroMarcado()) return void localStorage.setItem(CHAVE, sessao.clinica!.id);
      const vista = `${CHAVE}.${sessao.clinica!.id}`;
      if (!localStorage.getItem(vista) && !(await le<Lista<Paciente>>('/pacientes')).itens.length) {
        localStorage.setItem(vista, '1');
        return rota.vai('/comecar', true);
      }
      [casa, p] = await Promise.all([buscaCasa(), import('../primeiro/passos')]);
    } catch {
      /* sem resposta a faixa não aparece: nada depende dela */
    }
  });
  const proxima = $derived(casa && p ? p.proxima(casa) : null);
  const n = $derived(casa && p ? p.feitas(casa).length : 0);
</script>

{#if p && casa && proxima}
  <a class="surge" href="/comecar" {@attach liga}>
    <span class="barra" aria-hidden="true">{#each p.ETAPAS as _, i (i)}<i class={{ sim: i < n }}></i>{/each}</span>
    <span class="cresce"><b>Primeiro dia: {n} de {p.ETAPAS.length}</b><small>A seguir, {p.ETAPAS.find((e) => e.v === proxima)!.t.toLowerCase()}</small></span>
    <span class="bt tinta">Continuar</span>
  </a>
{/if}

<style>
  a {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 18px;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: inherit;
    text-decoration: none;
  }
  a:hover {
    border-color: var(--linha-forte);
  }
  .barra {
    display: flex;
    gap: 4px;
  }
  .barra i {
    width: 26px;
    height: 5px;
    border-radius: 3px;
    background: var(--linha);
  }
  .barra .sim {
    background: var(--cor);
  }
  @media (max-width: 560px) {
    .barra {
      flex: 1 0 100%;
    }
    .barra i {
      flex: 1;
    }
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
