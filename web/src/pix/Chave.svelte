<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { TIPOS, type ChavePix } from './chave';
  import PopChave from './PopChave.svelte';

  /** Nos dados da clínica: por onde ela recebe. */
  const { nome, cidade }: { nome: string; cidade: string } = $props();
  let c = $state.raw<ChavePix | null | undefined>();
  let pop = $state<Origem | null>(null);
  const muda = $derived(sessao.pode('ConfigurarFaturamento'));
  onMount(() => {
    if (muda || sessao.pode('EditarFinanceiro')) le<ChavePix | null>('/pix').then((x) => (c = x), () => {});
  });
</script>

{#if c !== undefined}
  <Grupo titulo="Pix" id="pix">
    <Item id="chave-pix" nome={c ? c.chave : 'Receber por Pix no balcão'} diz={c ? `${TIPOS.find((t) => t.v === c!.tipo)?.t}, em nome de ${c.nome}` : 'Cadastre a chave e o QR sai com o valor certo.'} onabre={muda ? (e) => (pop = origemDe(e)) : undefined} />
  </Grupo>
  {#if pop}<PopChave atual={c} {nome} {cidade} de={pop} onfecha={() => (pop = null)} onpronto={(n) => (c = n)} />{/if}
{/if}
