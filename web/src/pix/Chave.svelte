<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { TIPOS, venceEm, type BancoLigado, type ChavePix } from './chave';
  import PopChave from './PopChave.svelte';

  /** Nos dados da clínica: por onde ela recebe. */
  const { nome, cidade }: { nome: string; cidade: string } = $props();
  let c = $state.raw<ChavePix | null | undefined>();
  let pop = $state<Origem | null>(null);
  const muda = $derived(sessao.pode('ConfigurarFaturamento'));
  let b = $state.raw<BancoLigado | null>(null);
  let popBanco = $state<Origem | null>(null);
  const olha = (): void => void le<BancoLigado>('/pix/banco').then((x) => (b = x), () => {});
  const vence = $derived(venceEm(b?.certificado_ate ?? null, sessao.agora));
  const comoVai = $derived(!b || b.estado === 'desligada' ? 'Ligue o banco da clínica e ninguém precisa conferir se caiu.' : b.estado === 'com_problema' ? `${b.erro ?? 'O banco não respondeu.'} Confira à mão até voltar.` : vence !== null ? `O certificado do banco ${vence ? `vence em ${plural(vence, 'dia', 'dias')}` : 'venceu'}. Troque aqui.` : 'Ligado. O Pix que cai fecha a conta na hora.');
  onMount(() => {
    if (muda || sessao.pode('EditarFinanceiro')) le<ChavePix | null>('/pix').then((x) => (c = x), () => {});
    if (muda && sessao.tem('pix_automatico')) olha();
  });
</script>

{#if c !== undefined}
  <Grupo titulo="Pix" id="pix">
    <Item id="chave-pix" nome={c ? c.chave : 'Receber por Pix no balcão'} diz={c ? `${TIPOS.find((t) => t.v === c!.tipo)?.t}, em nome de ${c.nome}` : 'Cadastre a chave e o QR sai com o valor certo.'} onabre={muda ? (e) => (pop = origemDe(e)) : undefined} />
    {#if c && b}<Item id="banco" nome="Confirmar sozinho" diz={comoVai} tom={b.estado === 'com_problema' || (b.estado === 'certa' && vence !== null) ? 'atencao' : ''} onabre={(e) => (popBanco = origemDe(e))} />{/if}
  </Grupo>
  {#if pop}<PopChave atual={c} {nome} {cidade} de={pop} onfecha={() => (pop = null)} onpronto={(n) => (c = n)} />{/if}
  {#each popBanco ? [popBanco] : [] as de (de)}{#await import('./PopBanco.svelte') then { default: PopBanco }}<PopBanco {de} onfecha={() => (popBanco = null)} onmudou={olha} />{/await}{/each}
{/if}
