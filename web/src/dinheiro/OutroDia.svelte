<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, somaDias } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import Quando from './Quando.svelte';

  /** O dinheiro conta hoje. Quem registra depois diz o dia certo num toque, e quem recebe agora não faz nada. */
  const { dia, entra = true, onmuda }: { dia: Dia; entra?: boolean; onmuda: (d: Dia) => void } = $props();
  let aberto = $state(false);
  const fez = $derived(entra ? 'Entrou' : 'Saiu');
  const hoje = $derived(sessao.hoje);
</script>

{#if aberto || dia !== hoje}
  <div class="sobe"><Quando nome="{fez} em" opcoes={[{ v: hoje, t: 'Hoje' }, { v: somaDias(hoje, -1), t: 'Ontem' }]} valor={dia} max={hoje} onmuda={(d) => d && onmuda(d)} /></div>
{/if}
<p class="miudo"><span role="status">Conta no caixa de {diaFalado(dia, hoje)}.</span>{#if !aberto && dia === hoje} <button type="button" class="bt link" onclick={() => (aberto = true)}>{fez} outro dia</button>{/if}</p>

<style>
  .bt {
    padding-inline: 4px;
    font-size: inherit;
  }
</style>
