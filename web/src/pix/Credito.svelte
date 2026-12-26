<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import type { Centavos } from '../nucleo/tipos';

  /** A pessoa pagou a mais em outro dia: usa aqui, com um toque. Não entra de novo no caixa. */
  const { credito, valor, indo, onusa }: { credito: Centavos; valor: Centavos; indo: boolean; onusa: () => void } = $props();
</script>

<p class="sobe"><span class="cresce"><b>{reais(credito)} de crédito</b><small>{credito >= valor ? 'Paga tudo.' : `Ficam ${reais(valor - credito)} para pagar.`}</small></span><button type="button" class="bt" disabled={indo} onclick={onusa}>Usar {reais(Math.min(credito, valor))}</button></p>

<style>
  p {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 9px 12px 9px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--suave);
  }
  b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
