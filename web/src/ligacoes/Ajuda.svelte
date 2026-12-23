<script lang="ts">
  import { untrack } from 'svelte';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { le, recado } from '../nucleo/api';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import type { Lista } from '../nucleo/tipos';
  import { origemDe } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import ConversaDaAjuda from './ConversaDaAjuda.svelte';
  import { quandoFoi, VEZ, type Ajuda } from './tipos';

  /** Os pedidos de ajuda e a resposta da Silvea, no mesmo lugar. Quem espera a pessoa vem primeiro. */
  let l = $state.raw<Ajuda[] | null>(null);
  let cursor = $state<number | null>(null);
  let um = $state.raw<Ajuda | null>(null);
  let erro = $state('');
  const qual = $derived(rota.pedacos[1] ?? null);
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  const ORDEM = { espera_clinica: 0, novo: 1, andando: 1, resolvido: 2 } as const;
  const fila = $derived([...(l ?? [])].sort((a, b) => ORDEM[a.situacao] - ORDEM[b.situacao] || (a.mexeu_em < b.mexeu_em ? 1 : -1)));
  async function busca(mais = false): Promise<void> {
    try {
      const r = await le<Omit<Lista<Ajuda>, 'cursor'> & { cursor?: number | null }>(`/ajuda${mais && cursor ? `?cursor=${cursor}` : ''}`);
      l = mais ? [...(l ?? []), ...r.itens] : r.itens;
      cursor = r.cursor ?? null;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  async function abre(id: string): Promise<void> {
    try {
      const r = await le<Ajuda>(`/ajuda/${id}`);
      if (qual === id) um = r;
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    untrack(() => void busca());
    const olha = (): void => { void busca(); if (qual) void abre(qual); };
    const para = [aoVivo.ouve('ajuda', olha), aoVivo.ouve('recarregue', olha)];
    // Nem todo cargo tem o fio ao vivo: de tempos em tempos confere.
    const t = setInterval(() => document.hidden || olha(), 60_000);
    return () => { clearInterval(t); para.forEach((f) => f()); };
  });
  $effect(() => {
    if (!qual) um = null;
    else if (untrack(() => um?.id) !== qual) { um = null; void abre(qual); }
  });
  // Outra tela pediu para escrever já com o assunto.
  $effect(() => {
    const a = rota.parametros.get('assunto');
    if (a === null) return;
    rota.vai('/ajuda', true);
    untrack(() => ajuda.abre({ assunto: a }));
  });
</script>

<div class={['pagina', 'casa', { aberta: qual }]}>
  <section class="fila" aria-label="Seus pedidos">
    <header><p class="cresce">A Silvea responde aqui dentro.</p><button class="bt tinta" onclick={(e) => ajuda.abre({ de: origemDe(e) })}>Pedir ajuda</button></header>
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
    {#if !l}{#if !erro}<Osso n={4} />{/if}
    {:else if !l.length}<p class="nada">Nenhum pedido ainda. Pode ser dúvida, defeito ou ideia.</p>
    {:else}<ul>{#each fila as a, i (a.id)}<li class="sobe" style:--i={i}><a href="/ajuda/{a.id}" {@attach liga} aria-current={a.id === qual ? 'true' : undefined} class={{ vez: a.situacao === 'espera_clinica', foi: a.situacao === 'resolvido' }}><b>{a.assunto}</b><small>{VEZ[a.situacao]}, {quando(a.mexeu_em)}{a.meu ? '' : `. De ${a.quem}`}</small></a></li>{/each}</ul>{#if cursor}<button class="bt todo" onclick={() => busca(true)}>Ver os de antes</button>{/if}{/if}
  </section>
  {#if um}{#key um.id}<ConversaDaAjuda a={um} {quando} onmudou={(x) => { um = x; void busca(); }} />{/key}
  {:else if qual}<div class="espera"><Osso n={4} /></div>
  {:else if l?.length}<div class="espera"><Vazio titulo="Escolha um pedido" texto="A conversa inteira aparece aqui, com o que a Silvea respondeu." /></div>
  {:else if l}<div class="espera"><Vazio titulo="Travou em alguma coisa?" texto={alta('conte com as suas palavras. A tela em que você estava vai junto, e a resposta volta para cá.')} /></div>{/if}
</div>

<style>
  .casa {
    display: grid;
    grid-template-columns: 340px minmax(0, 1fr);
    gap: 28px;
    align-items: start;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
    color: var(--tinta-2);
  }
  .nada {
    padding: 16px 0;
    color: var(--tinta-2);
  }
  a {
    display: block;
    min-height: 58px;
    padding: 10px 12px;
    border-top: 1px solid var(--linha);
    color: inherit;
    text-decoration: none;
  }
  a:hover {
    background: var(--nevoa);
  }
  a[aria-current] {
    border-radius: var(--r-p);
    background: var(--suave);
  }
  b {
    display: block;
    font-weight: 500;
  }
  .vez b {
    font-weight: 700;
  }
  small {
    display: block;
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .foi {
    color: var(--tinta-2);
  }
  .espera {
    min-height: 260px;
  }
  @media (max-width: 900px) {
    .casa {
      grid-template-columns: 1fr;
    }
    .aberta .fila,
    .casa:not(.aberta) .espera {
      display: none;
    }
  }
</style>
