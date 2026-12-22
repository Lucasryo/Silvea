<script lang="ts">
  import { leReais, noCampo } from '../nucleo/dinheiro';
  import type { Centavos } from '../nucleo/tipos';

  /** Dinheiro digitado. O que não dá para ler vira recado aqui mesmo: a tela não adivinha. */
  interface Props { rotulo: string; valor: Centavos | null; onmuda: (v: Centavos | null) => void; foco?: boolean; apoio?: string; escondido?: boolean }
  const { rotulo, valor, onmuda, foco = false, apoio = '', escondido = false }: Props = $props();
  const id = $props.id();
  // svelte-ignore state_referenced_locally
  let texto = $state(noCampo(valor));
  let saiu = $state(false);
  const lido = $derived(leReais(texto));
  const ruim = $derived(saiu && texto.trim() !== '' && lido === null);
  // Quando o valor muda por fora (um atalho, por exemplo), o campo acompanha.
  $effect(() => {
    if (valor !== leReais(texto) && !(valor === null && texto.trim() !== '')) texto = noCampo(valor);
  });
</script>

<div class="campo">
  <label for={id} class={{ 'so-leitor': escondido }}>{rotulo}</label>
  <span class="caixa"><i aria-hidden="true">R$</i><input {id} class="entrada" inputmode="decimal" autocomplete="off" placeholder="0" bind:value={texto} aria-invalid={ruim ? 'true' : undefined} aria-describedby={ruim || apoio ? `${id}d` : undefined} data-foco={foco || undefined} oninput={() => { saiu = false; onmuda(leReais(texto)); }} onblur={() => { saiu = true; if (lido !== null) texto = noCampo(lido); }} /></span>
  {#if ruim}<p class="erro" id="{id}d" role="alert">Escreva só o valor, como 1.250 ou 80,50.</p>{:else if apoio}<p class="miudo" id="{id}d">{apoio}</p>{/if}
</div>

<style>
  .caixa {
    position: relative;
    display: block;
  }
  i {
    position: absolute;
    left: 14px;
    top: 13px;
    font-style: normal;
    font-weight: 400;
    font-size: 16px;
    color: var(--tinta-2);
  }
  input {
    padding-left: 44px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
