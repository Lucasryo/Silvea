<script lang="ts">
  import Chips from './Chips.svelte';

  /** O motivo de mexer em dinheiro: os de sempre num toque, e o campo para o que foge deles. Quem escreve no campo não precisa escolher. */
  interface Props { motivos: string[]; valor: string; maximo?: number }
  let { motivos, valor = $bindable(), maximo = 200 }: Props = $props();
  let tocou = $state(false);
  const pronto = $derived(tocou && motivos.includes(valor) ? valor : null);
</script>

<div data-mao><Chips nome="Por quê?" opcoes={motivos.map((m) => ({ v: m, t: m }))} valor={pronto} onmuda={(m) => { tocou = true; valor = m; }} /></div>
<label class="campo"><span>Outro motivo</span><input class="entrada" maxlength={maximo} bind:value={() => (pronto ? '' : valor), (t) => { tocou = false; valor = t; }} /></label>
