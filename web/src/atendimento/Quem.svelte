<script lang="ts">
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo } from '../nucleo/tempo';
  import MeuDia from '../painel/MeuDia.svelte';
  import type { Compromisso } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';

  /** Sem ninguém aberto, Atendimento é o dia de quem atende: a mesma lista da tela Hoje. */
  let pop = $state.raw<{ id: string; de: Origem } | null>(null);
  let celular = $state.raw<{ c: Compromisso; de: Origem } | null>(null);
</script>

<div class="pagina">
  <header><h1>Quem você atende hoje</h1><p class="apoio">{alta(diaLongo(sessao.hoje))}</p></header>
  <MeuDia onabre={(c, de) => (pop = { id: c.id, de })} />
</div>
{#if pop}
  {const x = $derived(pop)}
  {#await import('../agenda/PopCompromisso.svelte') then { default: PopCompromisso }}<PopCompromisso id={x.id} de={x.de} onfecha={() => (pop = null)} onmuda={(id) => { pedidos.muda = id; rota.vai('/agenda'); }} oncelular={(c) => (celular = { c, de: x.de })} />{/await}
{:else if celular}
  {const y = $derived(celular)}
  {#await import('../pecas/PopLink.svelte') then { default: PopLink }}<PopLink assunto="preconsulta" id={y.c.id} nome={y.c.paciente.nome} de={y.de} onfecha={() => (celular = null)} />{/await}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 16px;
    align-content: start;
    max-width: 960px;
  }
</style>
