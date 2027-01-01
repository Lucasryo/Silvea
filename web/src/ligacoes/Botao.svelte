<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { ehErro, le, recado } from '../nucleo/api';
  import { liga } from '../nucleo/rota.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import type { Ligacao } from './tipos';
  import UmaVez from './UmaVez.svelte';

  /** O botão para o site da clínica: como fica, o trecho para colar e o endereço, para quem não tem site. */
  const { l }: { l: Ligacao } = $props();
  let v = $state.raw<{ codigo: string; endereco: string } | null>(null);
  let erro = $state('');
  let sem = $state(false);
  let texto = $state(`Marcar ${pal.ato}`);
  onMount(() => void le<{ codigo: string; endereco: string }>('/ligacoes/botao').then((r) => (v = r), (e) => { sem = ehErro(e, 'modulo_desligado'); erro = recado(e); }));
  const codigo = $derived(v?.codigo.replace(/data-texto="[^"]*"/, `data-texto="${texto.trim().replace(/[<>"&]/g, '') || `Marcar ${pal.ato}`}"`) ?? '');
</script>

{#if v}
  <div class="janela" aria-label="Como fica no site"><header aria-hidden="true"><i></i><i></i><i></i></header><div><p>Agende sua visita quando quiser.</p><a href={v.endereco} target="_blank" rel="noopener">{texto.trim() || `Marcar ${pal.ato}`}</a></div></div>
  <p class="apoio">Este botão já é o de verdade: toque nele para ver a página que o {pal.dono} vê.</p>
  <label class="campo"><span>O que está escrito nele</span><input class="entrada" maxlength="40" bind:value={texto} /></label>
  <UmaVez nome="Para colar no site" valor={codigo} fica foco nota="Quem cuida do site cola onde o botão deve aparecer. Não guarda nada de quem visita e não conta visita." />
  <UmaVez nome="Sem site? Use o endereço" valor={v.endereco} fica nota="Serve no perfil do Instagram, no Google e na assinatura do e-mail." />
{:else if erro}{#if sem}<p>O botão abre o agendamento pelo celular, que está desligado. {l.estado === 'desligada' ? 'Ligue o recurso e volte aqui.' : ''}</p><a class="bt tinta" href="/modulos" {@attach liga}>Abrir os recursos</a>{:else}<p class="erro" role="alert">{erro}</p>{/if}
{:else}<Osso n={3} />{/if}

<style>
  .janela {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  header {
    display: flex;
    gap: 5px;
    padding: 9px 12px;
    border-bottom: 1px solid var(--linha);
    background: var(--bandeja);
  }
  i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--linha-forte);
  }
  .janela div {
    display: grid;
    justify-items: start;
    gap: 14px;
    padding: 26px 24px 30px;
  }
  .janela p {
    font-size: 17px;
    font-weight: 600;
  }
  .janela a {
    display: inline-block;
    max-width: 100%;
    padding: 13px 20px;
    border-radius: 9px;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 16px;
    font-weight: 600;
    line-height: 1.2;
    text-decoration: none;
    overflow-wrap: anywhere;
  }
</style>
