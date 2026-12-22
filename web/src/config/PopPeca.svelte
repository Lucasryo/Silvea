<script lang="ts">
  import { semAcento } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /** Trocar um pedaço da frase: só aparece o que combina com o resto. */
  type Opcao = { id: string | null; texto: string; grupo?: string; miudo?: string | undefined };
  const { titulo, opcoes, valor, de, onfecha, onescolhe }: { titulo: string; opcoes: Opcao[]; valor: string | null; de: Origem; onfecha: () => void; onescolhe: (id: string | null) => void } = $props();
  let texto = $state('');
  const vista = $derived(opcoes.filter((o) => semAcento(`${o.grupo ?? ''} ${o.texto}`).includes(semAcento(texto))));
</script>

<Pop {titulo} {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if opcoes.length > 8}<input class="entrada" type="search" placeholder="Procurar" aria-label="Procurar" data-foco bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && vista[0]) { e.preventDefault(); onescolhe(vista[0].id); fecha(); } }} />{/if}
    <ul role="radiogroup" aria-label={titulo}>
      {#each vista as o, i (o.id)}
        {#if o.grupo && o.grupo !== vista[i - 1]?.grupo}<li class="grupo">{o.grupo}</li>{/if}
        <li class="sobe" style:--i={Math.min(i, 8)}><button role="radio" aria-checked={o.id === valor} data-foco={opcoes.length <= 8 && o.id === valor ? true : undefined} onclick={() => { onescolhe(o.id); fecha(); }}>{o.texto}{#if o.miudo}<small>{o.miudo}</small>{/if}</button></li>
      {/each}
    </ul>
  {/snippet}
</Pop>

<style>
  ul {
    max-height: 420px;
    margin: 6px -10px -6px;
    overflow: auto;
  }
  .grupo {
    padding: 12px 12px 2px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--tinta-3);
  }
  button {
    width: 100%;
    min-height: var(--alvo);
    padding: 8px 12px;
    border-radius: var(--r);
    font-weight: 500;
    text-align: left;
  }
  button:hover {
    background: var(--nevoa);
  }
  [aria-checked='true'] {
    background: var(--suave);
    color: var(--link);
  }
  small {
    display: block;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
</style>
