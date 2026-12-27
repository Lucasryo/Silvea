<script lang="ts">
  import { onMount } from 'svelte';
  import type { Orcamento } from '../dinheiro/tipos';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Origem } from '../pecas/lugar';
  import { Catalogo } from '../salas/catalogo.svelte';
  import PopVender from './PopVender.svelte';

  /** O orçamento fechado que vira pacote. Os tipos da agenda dizem o que gasta uma sessão. */
  const { o, de, onfecha, onmudou }: { o: Orcamento; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const c = new Catalogo();
  const agenda = sessao.pode('VerAgenda');
  onMount(() => (agenda ? c.liga() : undefined));
</script>

{#if c.v || c.erro || !agenda}<PopVender tipos={c.em('tipos').map((t) => ({ id: t.id, nome: t.nome, preco: t.preco }))} orcamento={o} {de} {onfecha} onvendeu={onmudou} />{/if}
