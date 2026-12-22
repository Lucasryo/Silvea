<script lang="ts" generics="T extends string">
  import type { Snippet } from 'svelte';
  /** Cabeçalho que ordena: um toque desce, outro sobe. */
  interface Props { v: T; ordem: { por: T; desce: boolean }; onmuda: (o: { por: T; desce: boolean }) => void; class?: string; children: Snippet }
  const { v, ordem, onmuda, class: classe = '', children }: Props = $props();
  const aqui = $derived(ordem.por === v);
</script>

<th class={classe} aria-sort={aqui ? (ordem.desce ? 'descending' : 'ascending') : 'none'}><button class={{ aqui, sobe: !ordem.desce }} onclick={() => onmuda({ por: v, desce: aqui ? !ordem.desce : false })}>{@render children()}<svg width="9" height="9" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 3.5 5 7l3-3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg></button></th>

<style>
  button {
    min-height: var(--alvo);
    white-space: nowrap;
  }
  button:hover {
    color: var(--tinta);
  }
  button > svg {
    margin: 0 0 0 5px;
    opacity: 0;
    transition: transform 200ms var(--curva), opacity 140ms;
  }
  button:hover > svg {
    opacity: 0.6;
  }
  .aqui {
    color: var(--tinta);
  }
  .aqui > svg {
    opacity: 1;
  }
  .num button {
    display: inline-flex;
    flex-direction: row-reverse;
    align-items: center;
  }
  .num button > svg {
    margin: 0 5px 0 0;
  }
  .aqui.sobe > svg {
    transform: rotate(180deg);
  }
</style>
