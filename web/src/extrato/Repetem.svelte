<script lang="ts">
  import { recado, pede } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { nomeDe, type Repete } from './regra';

  /** As contas que voltam todo mês. Com o sim, elas aparecem no caixa antes de vencer. */
  const { v, onmudou }: { v: Repete[]; onmudou: () => Promise<void> } = $props();
  const edita = sessao.pode('EditarFinanceiro');
  let indo = $state('');
  // As que esperam resposta primeiro; a que a pessoa disse que não some da frente.
  const fila = $derived([...v.filter((r) => r.repete === null), ...v.filter((r) => r.repete)]);
  const nao = $derived(v.filter((r) => r.repete === false).length);
  async function responde(r: Repete, repete: boolean): Promise<void> {
    indo = r.grupo;
    try {
      const x = await pede<{ vencimentos: number }>('POST', '/extrato/repete', { grupo: r.grupo, nome: r.nome, categoria: r.categoria ?? 'outros', valor: r.valor, dia: r.dia, repete });
      if (repete && x.vencimentos) avisos.mostra(`${plural(x.vencimentos, 'vencimento', 'vencimentos')} de ${r.nome} no caixa`);
      await onmudou();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = '';
  }
</script>

<ul>
  {#each fila as r, i (r.grupo)}
    <li class="sobe" style:--i={i}>
      <span class="cresce"><b>{r.nome}</b><small>{r.igual ? reais(r.valor) : `Perto de ${reais(r.valor)}`}, todo dia {r.dia}. {r.categoria ? nomeDe(r.categoria) : `${r.meses} meses seguidos`}</small></span>
      {#if r.repete}<span class="etiqueta feito">No caixa</span><small class="prox">próxima {diaFalado(r.proxima, sessao.hoje)}</small>{#if edita}<button class="bt solto" disabled={indo === r.grupo} onclick={() => responde(r, false)}>Parou</button>{/if}
      {:else if edita}<span class="gesto"><button class="bt" disabled={indo === r.grupo} aria-label="{r.nome} se repete: pôr no caixa" onclick={() => responde(r, true)}>{indo === r.grupo ? 'Pondo no caixa' : 'Pôr no caixa'}</button><button class="bt solto" disabled={indo === r.grupo} aria-label="{r.nome} não se repete" onclick={() => responde(r, false)}>Não repete</button></span>{/if}
    </li>
  {:else}<li class="apoio">Com três meses de extrato, as contas que voltam todo mês aparecem aqui.</li>{/each}
</ul>
{#if nao}<p class="miudo">{plural(nao, 'conta você disse que não se repete', 'contas você disse que não se repetem')}.</p>{/if}

<style>
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
    min-height: 56px;
    padding: 6px 10px 6px 14px;
    border-bottom: 1px solid var(--linha);
  }
  li:last-child {
    border-bottom: 0;
  }
  .cresce {
    min-width: 160px;
  }
  b {
    display: block;
    font-weight: 550;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .gesto {
    display: flex;
    gap: 2px;
  }
  .miudo {
    padding: 8px 14px;
  }
</style>
