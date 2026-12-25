<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import type { Centavos } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /** O saldo dito por quem olhou agora. Vale até o próximo, ou até um extrato mais novo. */
  const { de, onfecha, onmudou }: { de: Origem; onfecha: () => void; onmudou: () => Promise<void> } = $props();
  const id = uuid7();
  let valor = $state<Centavos | null>(null);
  let deve = $state(false);
  let indo = $state(false);
  let erro = $state('');
  async function manda(fecha: () => void): Promise<void> {
    if (valor === null || indo) return;
    indo = true;
    erro = '';
    try {
      await pede('POST', '/caixa/saldo', { id, valor: deve ? -valor : valor });
      await onmudou();
      fecha();
      avisos.mostra(`Saldo das contas: ${deve ? '\u2212 ' : ''}${reais(valor)}`);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="soma" titulo="Quanto há nas contas agora?" sub="Some todas as contas da clínica, como estão neste momento." {de} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void manda(fecha); }}>
      <CampoReais rotulo="Saldo de hoje" {valor} onmuda={(v) => (valor = v)} foco />
      <label class="deve"><input type="checkbox" bind:checked={deve} /> A soma está no vermelho</label>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={valor === null || indo}>{indo ? 'Guardando' : 'Usar este saldo'}</button>
      <p class="miudo">O que for confirmado no caixa daqui em diante entra por cima.</p>
    </form>
  {/snippet}
</Pop>

<style>
  .deve {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    font-size: 13.5px;
  }
</style>
