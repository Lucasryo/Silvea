<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import type { Clinica } from '../nucleo/tipos';
  import { insiste, usa, type Porta } from './porta';
  import { leData, mascaraData } from './respostas';
  import { tela } from './tela.svelte';

  /** Quem apontou a câmera para a televisão da sala: primeiro nome e quando nasceu, e a recepção já sabe. */
  const { clinica, porta, onachou }: { clinica: Clinica; porta: Porta; onachou: (nascimento: string) => Promise<void> } = $props();
  let nome = $state('');
  let data = $state('');
  let erro = $state('');
  let velha = $state(false);
  let indo = $state(false);
  const dia = $derived(leData(data));
  async function chega(): Promise<void> {
    if (!dia || indo) return;
    indo = true;
    erro = '';
    try {
      const { link } = await insiste(() => pede<{ link: string }>('POST', '/p/aqui', { ...porta, nome, nascimento: dia }, { publica: true }), (e) => (tela.semRede = e));
      usa(link);
      await onachou(dia);
    } catch (e) {
      velha = ehErro(e, 'porta_velha');
      erro = recado(e);
    }
    indo = false;
  }
</script>

<form class="corpo sobe" onsubmit={(e) => { e.preventDefault(); void chega(); }}>
  <h1>Chegou? Avise por aqui.</h1>
  <p class="diz">A recepção da {clinica.nome} fica sabendo na hora, e você acompanha a sua vez no celular.</p>
  {#if velha}
    <p class="erro" role="alert">{erro}</p>
  {:else}
    <!-- svelte-ignore a11y_autofocus -->
    <label class="campo"><span>Seu primeiro nome</span><input class="entrada grande" autocomplete="given-name" maxlength="60" autofocus bind:value={nome} /></label>
    <label class="campo"><span>Quando você nasceu</span><input class="entrada grande" inputmode="numeric" autocomplete="off" placeholder="00/00/0000" value={data} oninput={(e) => { data = mascaraData(e.currentTarget.value); e.currentTarget.value = data; }} /></label>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="chao"><button class="bt tinta todo" disabled={!dia || nome.trim().length < 2 || indo}>{indo ? 'Avisando' : 'Cheguei'}</button></div>
  {/if}
</form>

<style>
  .grande {
    font-size: 1.35em;
    font-variant-numeric: tabular-nums;
  }
</style>
