<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { cento, reais } from '../nucleo/dinheiro';
  import type { Centavos } from '../nucleo/tipos';
  import { quantoReteve, somaRetida, type Imposto } from './retidos';

  /** Cada imposto que o convênio reteve, e o que cai na conta. Sem nenhum na ficha, um toque abre o primeiro. */
  interface Props { impostos: Imposto[]; reconheceu: Centavos; extra?: string }
  let { impostos = $bindable(), reconheceu, extra = '' }: Props = $props();
</script>

{#if impostos.length}
  <ul aria-label="Imposto que o convênio reteve">
    {#each impostos as r, i (i)}<li><span class="cresce">{#if r.por === null}<input class="entrada" maxlength="40" autocomplete="off" placeholder="Nome do imposto" aria-label="Nome do imposto" bind:value={r.nome} />{:else}<b>{r.nome}</b><small>{cento(r.por)} do que ele reconheceu</small>{/if}</span><span class="quanto"><CampoReais escondido rotulo="Quanto reteve de {r.nome || 'imposto'}" valor={quantoReteve(r, reconheceu) || null} onmuda={(x) => (r.valor = x ?? 0)} /></span></li>{/each}
    <li class="cai"><b class="cresce">Cai na conta</b><b>{reais(reconheceu - somaRetida(impostos, reconheceu))}</b></li>
  </ul>
  <p class="miudo">O imposto entra à parte. Não é recusa, e não baixa o repasse de quem atendeu.{extra && ` ${extra}`}</p>
{:else}<button type="button" class="bt link" onclick={() => (impostos = [{ nome: '', por: null, valor: null }])}>Descontaram imposto</button>{/if}

<style>
  ul {
    margin-inline: -18px;
    padding-inline: 18px;
    border-block: 1px solid var(--linha);
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li .cresce {
    min-width: 0;
  }
  li b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .miudo {
    margin-top: -6px;
  }
  .cai b:last-child {
    font-variant-numeric: tabular-nums;
  }
  .quanto {
    flex: 0 0 128px;
  }
</style>
