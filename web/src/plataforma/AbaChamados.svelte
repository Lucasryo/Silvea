<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { busca } from '../nucleo/api';
  import type { Lista } from '../nucleo/tipos';
  import { ha } from './console';
  import { filaDe, prazo, SITUACOES_CHAMADO, type Chamado } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';

  /** O que esta clínica já pediu, com o que ainda espera por nós no alto. */
  const { c }: { c: ClinicaDaPlataforma } = $props();
  const f = new Fonte<Lista<Chamado>>(() => `/plataforma/chamados${busca({ clinica: c.id })}`);
  onMount(() => void f.olha());
  const itens = $derived(filaDe((f.v?.itens ?? []).filter((x) => x.clinica.id === c.id)));
</script>

<Espera {f} n={4} />
{#if itens.length}<ul>{#each itens as x (x.id)}{const p = $derived(prazo(x))}<li><a href="#chamados/{x.id}"><b>{x.assunto}</b><small>{SITUACOES_CHAMADO[x.situacao]}, {ha(x.criado_em)}, por {x.quem}{#if p}. <span class={{ mal: p.mal }}>{p.t}</span>{/if}</small></a></li>{/each}</ul>
{:else if f.v}<p class="apoio">Esta clínica ainda não pediu ajuda. O que alguém dela escrever em Pedir ajuda aparece aqui.</p>{/if}

<style>
  ul {
    border-top: 1px solid var(--linha);
  }
  a {
    display: block;
    margin-inline: -10px;
    padding: 11px 10px;
    border-bottom: 1px solid var(--linha);
  }
  a:hover {
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .mal {
    color: var(--critico);
    font-weight: 600;
  }
</style>
