<script lang="ts">
  import { onMount } from 'svelte';
  import { situacao } from '../documentos/texto';
  import { recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { DocumentoCurto, ModeloDocumento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { modelosDeQuemAtende } from './documento';

  /** Atestado, pedido de exame, encaminhamento e termo, sem sair da consulta para escolher a pessoa de novo. */
  interface Props { nome: string; feitos: DocumentoCurto[]; de: Origem; onfecha: () => void; oncria: (m: ModeloDocumento) => Promise<void>; onabre: (d: DocumentoCurto) => void }
  const { nome, feitos, de, onfecha, oncria, onabre }: Props = $props();
  let modelos = $state.raw<ModeloDocumento[] | null>(null);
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

<Pop titulo="Documento para {nome}" sub="Nasce ligado a esta consulta." {de} largura={380} {onfecha}>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if feitos.length}
    <h3>Feitos hoje</h3>
    <ul>{#each feitos as d (d.id)}{const s = $derived(situacao(d, (q) => horaDe(q, sessao.fuso)))}<li><button onclick={() => onabre(d)}><span class="cresce"><b>{d.titulo}</b></span><span class={['etiqueta', s.tom]}><Icone nome={s.icone} t={14} />{s.t}</span></button></li>{/each}</ul>
    <h3>Fazer outro</h3>
  {/if}
  {#if modelos}
    <ul>
      {#each modelos as m, i (m.id)}
        <li class="sobe" style:--i={i}><button disabled={Boolean(indo)} data-foco={i === 0 || undefined} onclick={() => cria(m)}><Icone nome="documento" t={18} /><span class="cresce"><b>{m.nome}</b><small>{indo === m.id ? 'Abrindo a folha' : m.perguntas.length ? `Pergunta ${plural(m.perguntas.length, 'coisa', 'coisas')}` : 'Preenche sozinho'}</small></span><Icone nome="dir" t={16} /></button></li>
      {:else}<li class="apoio">Nenhum modelo ligado para quem atende.</li>{/each}
    </ul>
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
