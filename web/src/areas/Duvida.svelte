<script lang="ts">
  /** A Silvea estranhou um número ou uma repetição. Diz o quê, e a pessoa responde: nada fica travado. */
  interface Props { texto: string; sim: string; indo?: boolean; onsim: () => void }
  const { texto, sim, indo = false, onsim }: Props = $props();
</script>

<div class="duvida surge" role="alert"><p>{texto}</p><button type="button" class="bt" disabled={indo} onclick={onsim}>{sim}</button></div>

<style>
  .duvida {
    display: grid;
    gap: 8px;
    justify-items: start;
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
</style>
