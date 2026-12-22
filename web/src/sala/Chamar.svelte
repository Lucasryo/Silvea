<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { chamadas } from './chamadas.svelte';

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

{#if sessao.pode('MovimentarFila') && (c.situacao === 'chegou' || (c.situacao === 'atendimento' && ja))}
  <div class={['chamar', { todo }]}>
    <button class={['bt', { todo }]} disabled={indo} onclick={chama}><Icone nome="tela" t={17} />{ja ? 'Chamar de novo' : 'Chamar na tela'}</button>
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
