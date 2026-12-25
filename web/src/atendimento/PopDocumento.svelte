<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import Fonte from '../documentos/Fonte.svelte';
  import { grupos, pedeQuanto, situacao } from '../documentos/texto';
  import { recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { DocumentoCurto, ModeloDocumento } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { modelosDeQuemAtende } from './documento';

  /** Atestado, pedido de exame, encaminhamento e termo, sem sair da consulta para escolher a pessoa de novo. */
  interface Props { nome: string; feitos: DocumentoCurto[]; de: Origem; onfecha: () => void; oncria: (m: ModeloDocumento) => Promise<void>; onabre: (d: DocumentoCurto) => void }
  const { nome, feitos, de, onfecha, oncria, onabre }: Props = $props();
  let modelos = $state.raw<ModeloDocumento[] | null>(null);
  const l = $derived(modelos && grupos(modelos, sessao.areas, sessao.sistemas!.SISTEMAS));
  let erro = $state('');
  let indo = $state('');
  onMount(() => void modelosDeQuemAtende().then((l) => (modelos = l), (e) => (erro = recado(e))));
  async function cria(m: ModeloDocumento): Promise<void> {
    indo = m.id;
    erro = '';
    await oncria(m).catch((e: unknown) => (erro = recado(e)));
    indo = '';
  }
</script>

<Pop capa="papel" titulo="Documento para {nome}" sub="Nasce ligado a esta {pal.ato}." {de} largura={380} {onfecha}>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if feitos.length}
    <h3>Feitos hoje</h3>
    <ul>{#each feitos as d (d.id)}{const s = $derived(situacao(d, (q) => horaDe(q, sessao.fuso)))}<li><button onclick={() => onabre(d)}><span class="cresce"><b>{d.titulo}</b></span><span class={['etiqueta', s.tom]}>{s.t}</span></button></li>{/each}</ul>
    {#if !l?.[0]?.nome}<h3>Fazer outro</h3>{/if}
  {/if}
  {#if l && modelos}
    {#each l as g, k (g.nome)}
      {#if g.nome}<h3>{g.nome}</h3>{/if}
      <ul>
        {#each g.itens as m, i (m.id)}
          <li class="sobe" style:--i={i}><button disabled={Boolean(indo)} data-foco={(!k && !i) || undefined} onclick={() => cria(m)}><span class="cresce"><b>{m.nome}</b><small>{indo === m.id ? 'Abrindo a folha' : pedeQuanto(m)}</small></span></button></li>
        {/each}
      </ul>
    {:else}<p class="apoio">Nenhum modelo ligado para quem atende.</p>{/each}
    <footer><Fonte de={modelos} /></footer>
  {:else if !erro}<p class="apoio" role="status">Buscando os modelos</p>{/if}
</Pop>

<style>
  h3 {
    margin: 4px 0 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  ul + h3 {
    margin-top: 14px;
  }
  ul {
    margin: 0 -8px;
  }
  footer:not(:empty) {
    margin-top: 12px;
  }
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 52px;
    padding: 6px 8px;
    border-radius: var(--r);
    text-align: left;
  }
  button:hover {
    background: var(--nevoa);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
