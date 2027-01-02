<script lang="ts">
  import Icone from './Icone.svelte';
  import { umTab } from './umtab';
  /** Menos, valor, mais. */
  interface Props {
    nome: string;
    texto: string;
    onmenos: () => void;
    onmais: () => void;
    menos?: boolean;
    mais?: boolean;
  }
  const { nome, texto, onmenos, onmais, menos = true, mais = true }: Props = $props();
</script>

<div class="passo" role="group" aria-label={nome} {@attach umTab}>
  <button type="button" aria-label="{nome}: menos" disabled={!menos} onclick={onmenos}><Icone nome="menos" /></button>
  <output aria-live="polite">{texto}</output>
  <button type="button" aria-label="{nome}: mais" disabled={!mais} onclick={onmais}><Icone nome="mais" /></button>
</div>

<style>
  .passo {
    display: flex;
    align-items: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  button {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    flex: none;
  }
  button:disabled {
    color: var(--linha-forte);
  }
  output {
    flex: 1;
    text-align: center;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
