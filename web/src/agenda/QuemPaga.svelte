<script lang="ts">
  import type { Id } from '../nucleo/tipos';
  import type { DaFicha } from './servico';

  /**
   * Quem paga este horário. Começa pelo da ficha, e trocar aqui vale só desta vez: a ficha não muda.
   * `quer` sem nada é o da ficha, nulo é particular desta vez.
   */
  interface Props { ficha: DaFicha | null | undefined; quer: Id | null | undefined; onmuda: (v: Id | null | undefined) => void }
  const { ficha, quer, onmuda }: Props = $props();
  /** Convênio escrito na ficha e ainda sem cadastro: aparece pelo nome, sem se passar por particular. */
  const SOLTO = 'da-ficha';
  const solto = $derived(ficha && !ficha.id ? ficha.nome : null);
  const valor = $derived(quer !== undefined ? quer : solto ? SOLTO : (ficha?.id ?? null));
  const fora = $derived(ficha !== undefined && valor !== (solto ? SOLTO : (ficha?.id ?? null)));
</script>

<div class="paga">
  {#await import('../convenios/Escolhe.svelte') then { default: Escolhe }}<Escolhe rotulo="Quem paga" {valor} nome={valor === SOLTO ? solto : valor === ficha?.id ? ficha?.nome : null} onmuda={(id) => onmuda(id === SOLTO || (id === (ficha?.id ?? null) && !solto) ? undefined : id)} />{/await}
  {#if fora}<p class="miudo surge">Só desta vez. Na ficha está {ficha ? ficha.nome : 'particular'}.</p>
  {:else if valor === SOLTO}<p class="miudo surge">{solto} está na ficha, mas ainda não tem cadastro aqui. Sem cadastro, não dá para cobrar dele.</p>{/if}
</div>

<style>
  .paga {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
</style>
