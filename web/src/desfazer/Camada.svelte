<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Historia from './Historia.svelte';
  import { passos } from './passos.svelte';
  import PopVolta from './PopVolta.svelte';

  /** A gaveta com a história do dia e o cartão que mostra o que volta. Só carrega quando alguém pede. */
  const podeTudo = $derived(sessao.pode('DesfazerDosOutros'));
  let deQuem = $state<'meus' | 'todos'>('meus');
</script>

{#if passos.historia}
  <Pop titulo="Voltar no tempo" sub="Tudo que foi feito, com o botão de voltar em cada passo." tipo="gaveta" largura={460} de={passos.historia.de} onfecha={() => (passos.historia = null)}>
    {#snippet children()}
      <div class="pilha">
        {#if podeTudo}<Segmento nome="De quem" cheio opcoes={[{ v: 'meus', t: 'O que eu fiz' }, { v: 'todos', t: 'A clínica toda' }]} valor={deQuem} onmuda={(v) => (deQuem = v)} />{/if}
        <Historia filtro={podeTudo && deQuem === 'todos' ? 'todos=true' : 'meus=true'} corte={passos.historia?.corte ?? null} vazio="Você ainda não fez nada hoje." />
      </div>
    {/snippet}
  </Pop>
{/if}
{#if passos.aberto?.previa}
  {#key passos.aberto}<PopVolta a={{ ...passos.aberto, previa: passos.aberto.previa }} onfecha={() => (passos.aberto = null)} />{/key}
{/if}
