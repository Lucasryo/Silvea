<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import { chamadas } from './chamadas.svelte';
  import { daParaChamar, temQuemVeja } from './passo';

  /** Põe o nome na televisão da sala. Dá para chamar de novo e para tirar. */
  const { c, todo = false }: { c: Compromisso; todo?: boolean } = $props();
  $effect(chamadas.usa);
  const ja = $derived(chamadas.de.get(c.id));
  let indo = $state(false);
  async function chama(): Promise<void> {
    if (indo) return;
    indo = true;
    await chamadas.chama(c.id, c.paciente.nome);
    indo = false;
  }
</script>

{#if sessao.pode('MovimentarFila') && daParaChamar(c, Boolean(ja), sessao.agora, todo) && temQuemVeja({ sozinho: pal.sozinho, televisao: chamadas.televisao, ja: Boolean(ja) }, todo)}
  <div class={['chamar', { todo }]}>
    <button class={['bt', { todo }]} disabled={indo} onclick={chama}>{ja ? 'Chamar de novo' : chamadas.televisao ? 'Chamar na tela' : 'Chamar'}</button>
    {#if ja}
      <p class="miudo">{ja.por.split(' ')[0]} chamou às {horaDe(ja.quando, sessao.fuso)}{ja.sala ? `, ${ja.sala}` : ''}{ja.vezes > 1 ? `. Já são ${ja.vezes} vezes` : ''}.<button class="bt link" onclick={() => chamadas.tira(ja)}>Tirar da tela</button></p>
    {/if}
  </div>
{/if}

<style>
  .chamar {
    display: grid;
    justify-items: start;
    gap: 2px;
  }
  .todo {
    justify-items: stretch;
  }
  p {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    column-gap: 8px;
  }
</style>
