<script lang="ts">
  import type { Snippet } from 'svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { PALAVRAS } from '../nucleo/procura';
  import type { Tela } from '../nucleo/telas';
  import { casa } from '../menu/frase';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { parado } from '../nucleo/parado.svelte';
  import { achaAjuste } from './ajustes';

  /** A casa das configurações: o índice fica, a parte ao lado troca. Quem só tem uma parte não vê índice. */
  const { telas, atual, children }: { telas: Tela[]; atual: string; children: Snippet } = $props();
  const GRUPOS: { t: string; v: string[] }[] = [
    { t: 'Clínica', v: ['configuracoes', 'clinica', 'salas', 'regras', 'modulos', 'meu-plano'] },
    { t: 'Pessoas', v: ['equipe', 'acessos', 'historico'] },
    { t: 'Dados', v: ['ligacoes', 'importar', 'ia'] },
    { t: 'Você', v: ['conta'] },
  ];
  const nome = (t: Tela): string => (t.raiz === 'configuracoes' ? 'Funcionamento' : t.nome);
  let texto = $state('');
  let folha = $state.raw<Origem | null>(null);
  const minhas = $derived(telas.filter((t) => t.raiz === 'configuracoes' || t.raiz === 'conta' || t.dentro === 'configuracoes'));
  const grupos = $derived(GRUPOS.map((g) => ({ t: g.t, v: g.v.flatMap((r) => minhas.filter((t) => t.raiz === r && casa(`${nome(t)} ${PALAVRAS[t.raiz] ?? ''} ${t.diz ?? ''}`, texto))) })).filter((g) => g.v.length));
  const pontos = $derived(sessao.pode('ConfigurarModulos') || sessao.pode('GerenciarEquipe') ? achaAjuste(texto, parado.valem) : []);
  const primeira = $derived(pontos[0]?.para ?? (grupos[0] && `/${grupos[0].v[0]!.raiz}`));
  const vez = $derived(minhas.find((t) => t.raiz === atual));
</script>

{#snippet indice(foi: () => void)}
  {#each grupos as g (g.t)}
    <h2>{g.t}</h2>
    <ul>{#each g.v as t (t.raiz)}<li><a href="/{t.raiz}" {@attach liga} onclick={foi} aria-current={t.raiz === atual ? 'page' : undefined}>{nome(t)}</a></li>{/each}</ul>
  {/each}
  {#if pontos.length}<h2>Ajustes</h2><ul>{#each pontos.slice(0, 8) as p (p.para)}<li><a href={p.para} {@attach liga} onclick={foi}>{p.t}</a></li>{/each}</ul>{/if}
  {#if texto.trim() && !grupos.length && !pontos.length}<p class="apoio">Nada com "{texto.trim()}".</p>{/if}
{/snippet}

<!-- As partes começam no segundo título: o primeiro é o nome delas, igual para todas. -->
<h1 class="so-leitor">{vez ? nome(vez) : 'Configurações'}</h1>
{#if minhas.length < 2}{@render children()}
{:else}
  <div class="casa">
    <nav class="indice sem-papel" aria-label="Configurações">
      <form onsubmit={(e) => { e.preventDefault(); if (texto.trim() && primeira) { rota.vai(primeira); texto = ''; } }}><Acha bind:valor={texto} nome="Achar um ajuste" dica="Achar um ajuste" /></form>
      {@render indice(() => (texto = ''))}
    </nav>
    <div class="parte">
      <button class="qual sem-papel" aria-haspopup="dialog" onclick={(e) => (folha = origemDe(e))}><span class="cresce">{vez ? nome(vez) : 'Configurações'}</span><Icone nome="baixo" /></button>
      {@render children()}
    </div>
  </div>
{/if}
{#if folha}<Pop titulo="Configurações" de={folha} onfecha={() => { folha = null; texto = ''; }}>{#snippet children(fecha)}<div class="indice solta"><Acha bind:valor={texto} nome="Achar um ajuste" dica="Achar um ajuste" />{@render indice(fecha)}</div>{/snippet}</Pop>{/if}

<style>
  .casa {
    display: grid;
    grid-template-columns: 204px minmax(0, 1fr);
    min-height: calc(100dvh - 60px);
  }
  nav {
    position: sticky;
    top: 60px;
    align-self: start;
    height: calc(100dvh - 60px);
    padding: 10px 12px 24px;
    border-right: 1px solid var(--linha);
    overflow: auto;
  }
  .indice :global(.acha) {
    width: 100%;
  }
  h2 {
    margin: 18px 0 4px;
    padding: 0 10px;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 500;
  }
  a {
    display: flex;
    align-items: center;
    min-height: var(--alvo);
    padding: 0 10px;
    border-radius: var(--r-p);
    color: var(--tinta-2);
    font-weight: 500;
    transition: background-color 140ms;
  }
  a:hover {
    background: var(--nevoa);
    color: var(--tinta);
  }
  a[aria-current] {
    background: var(--suave);
    color: var(--link);
    font-weight: 600;
  }
  .indice .apoio {
    padding: 18px 10px 0;
  }
  .qual {
    display: none;
  }
  .parte {
    min-width: 0;
  }
  @media (max-width: 900px) {
    .casa {
      display: block;
      min-height: 0;
    }
    nav {
      display: none;
    }
    .qual {
      display: flex;
      align-items: center;
      width: 100%;
      min-height: 46px;
      padding: 0 16px;
      border-bottom: 1px solid var(--linha);
      font-size: 15px;
      font-weight: 600;
    }
    .solta a {
      margin: 0 -10px;
    }
    .solta h2 {
      padding: 0;
    }
  }
</style>
