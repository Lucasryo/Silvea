<script lang="ts">
  import { untrack } from 'svelte';
  import { leReais, noCampo } from '../nucleo/dinheiro';
  import type { Centavos } from '../nucleo/tipos';

  /** Dinheiro digitado. O que não dá para ler vira recado aqui mesmo: a tela não adivinha. */
  interface Props { rotulo: string; valor: Centavos | null; onmuda: (v: Centavos | null) => void; foco?: boolean; apoio?: string; escondido?: boolean; /** O que vale quando fica vazio. */ vazio?: string }
  const { rotulo, valor, onmuda, foco = false, apoio = '', escondido = false, vazio = '0' }: Props = $props();
  const id = $props.id();
  // svelte-ignore state_referenced_locally
  let texto = $state(noCampo(valor));
  let saiu = $state(false);
  const lido = $derived(leReais(texto));
  const ruim = $derived(saiu && texto.trim() !== '' && lido === null);
  // Quando o valor muda por fora (um atalho, por exemplo), o campo acompanha.
  // Só `valor` acorda isto: se o texto acordasse, cada tecla voltaria atrás antes de avisar quem está fora.
  $effect(() => {
    const v = valor;
    untrack(() => {
      if (v !== leReais(texto) && !(v === null && texto.trim() !== '')) texto = noCampo(v);
    });
  });
</script>

<div class="campo">
  <label for={id} class={{ 'so-leitor': escondido }}>{rotulo}</label>
  <span class="caixa"><i aria-hidden="true">R$</i><input {id} class="entrada" inputmode="decimal" autocomplete="off" placeholder={vazio} value={texto} aria-invalid={ruim ? 'true' : undefined} aria-describedby={ruim || apoio ? `${id}d` : undefined} data-foco={foco || undefined} oninput={(e) => { saiu = false; texto = e.currentTarget.value; onmuda(leReais(texto)); }} onblur={() => { saiu = true; if (lido !== null) texto = noCampo(lido); }} /></span>
  {#if ruim}<p class="erro" id="{id}d" role="alert">Escreva só o valor, como 1.250 ou 80,50.</p>{:else if apoio}<p class="miudo" id="{id}d">{apoio}</p>{/if}
</div>

<style>
  .caixa {
    position: relative;
    display: block;
  }
  i {
    position: absolute;
    left: 13px;
    top: 50%;
    translate: 0 -50%;
    font-style: normal;
    font-weight: 400;
    font-size: 14px;
    color: var(--tinta-2);
  }
  input {
    padding-left: 40px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
