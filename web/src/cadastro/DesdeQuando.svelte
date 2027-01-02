<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Dia } from '../nucleo/tipos';
  import Data from '../pecas/novas/Data.svelte';

  /**
   * Quem recebeu é fato do dia do pagamento. Trocou o CNPJ, a pessoa diz desde quando ele vale, e o que entrou antes
   * continua no documento de antes. `v` é o dia, `sempre` ou vazio enquanto ela não disse.
   */
  interface Props { v: string; /** O CNPJ de antes e o de agora. Iguais, só o dia está em dúvida. */ era: string; fica: string }
  let { v = $bindable(), era, fica }: Props = $props();
  const errado = $derived(era && fica !== era ? 'O de antes estava errado' : 'Sempre recebeu no CNPJ');
  const dia = $derived(/^\d/.test(v) ? v : '');
  let escolheu = $state(false);
</script>

<fieldset>
  <legend>{fica ? 'Desde quando a clínica recebe neste CNPJ?' : 'Desde quando a clínica não recebe mais no CNPJ?'}</legend>
  <div class="linha quebra" role="radiogroup" aria-label="Desde quando">
    <button type="button" class="pilula" role="radio" aria-checked={Boolean(dia) || escolheu} onclick={() => ((escolheu = true), (v = dia || sessao.hoje))}>A partir de um dia</button>
    <button type="button" class="pilula" role="radio" aria-checked={v === 'sempre'} onclick={() => ((escolheu = false), (v = 'sempre'))}>{errado}</button>
    {#if dia}<Data nome="Dia em que passou a valer" valor={dia as Dia} max={sessao.hoje} onmuda={(d) => (v = d)} />{/if}
  </div>
  <p class="apoio">O que entrou antes desse dia continua no documento de antes, no recibo do ano, no Receita Saúde e na pasta do contador.</p>
</fieldset>

<style>
  fieldset {
    display: grid;
    gap: 8px;
    grid-column: 1 / -1;
  }
  legend {
    margin-bottom: 8px;
    padding: 0;
    font-weight: 550;
  }
  .apoio {
    font-size: 13px;
  }
</style>
