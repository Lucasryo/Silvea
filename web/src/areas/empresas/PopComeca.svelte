<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { le, recado } from '../../nucleo/api';
  import { uuid7 } from '../../nucleo/id';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import type { Origem } from '../../pecas/lugar';
  import Data from '../../pecas/novas/Data.svelte';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import Cita from '../../vigilancia/Cita.svelte';
  import { lembraRoteiros, roteirosDaqui } from './cofre';
  import { itensDe, roteiroDe } from './regra';
  import type { Empresa, Roteiro } from './tipos';
  import { comeca } from './visita.svelte';

  /** Que roteiro e que dia. Os dois já vêm escolhidos: na porta da cozinha é um toque só. */
  const { e, de, onfecha }: { e: Empresa; de: Origem; onfecha: () => void } = $props();
  let l = $state.raw<Roteiro[] | null>(roteirosDaqui());
  // svelte-ignore state_referenced_locally
  let qual = $state((l && roteiroDe(l, e.tipo)?.id) ?? '');
  let dia = $state(sessao.hoje);
  let erro = $state('');
  let indo = $state(false);
  let botao = $state<HTMLButtonElement>();
  const id = uuid7();
  onMount(() => {
    le<{ itens: Roteiro[] }>('/empresas/roteiros').then(
      (r) => {
        l = r.itens;
        lembraRoteiros(l);
        const vazio = !qual;
        qual ||= roteiroDe(l, e.tipo)?.id ?? (l.length === 1 ? l[0]!.id : '');
        // O botão nasceu apagado na primeira vez: agora que dá, o Enter já começa.
        if (vazio) void tick().then(() => botao?.focus());
      },
      (x: unknown) => (erro = l ? '' : recado(x)),
    );
  });
  const r = $derived(l?.find((x) => x.id === qual));
  async function vai(fecha: () => void): Promise<void> {
    if (!r) return;
    indo = true;
    erro = '';
    try {
      await comeca(e, dia, r, id);
      fecha();
      rota.vai(`/empresas/visitas/${id}`);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="tarefa" titulo="Começar a visita" sub={e.nome} {de} largura={420} {onfecha}>
  <div class="pilha">
    {#if l}
      <div class="campo"><span>Roteiro</span><div class="ops" role="radiogroup" aria-label="Roteiro">{#each l as x (x.id)}<button role="radio" aria-checked={x.id === qual} onclick={() => (qual = x.id)}><b>{x.nome}</b><small>{itensDe(x).length} itens em {x.grupos.length} partes</small></button>{/each}</div></div>
      {#if r}<div class="surge norma">{#if r.vale}<p class="apoio">{r.vale}</p>{/if}<Cita norma={r.norma} /></div>{/if}
      <div class="campo"><span>Dia</span><div><Data nome="Dia da visita" valor={dia} max={sessao.hoje} onmuda={(d) => (dia = d)} /></div></div>
    {:else if !erro}<Osso n={3} alto={52} />{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </div>
  {#snippet pe(fecha)}<button bind:this={botao} class="bt tinta" data-foco disabled={!r || indo} onclick={() => vai(fecha)}>Começar</button>{/snippet}
</Pop>

<style>
  .ops {
    display: grid;
    gap: 6px;
  }
  .ops button {
    min-height: 52px;
    padding: 8px 13px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    transition: background-color 180ms, border-color 180ms;
  }
  .ops [aria-checked='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .norma {
    display: grid;
    gap: 2px;
  }
</style>
