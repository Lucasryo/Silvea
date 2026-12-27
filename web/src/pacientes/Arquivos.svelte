<script lang="ts">
  import { fazDocumento } from '../documentos/faz.svelte';
  import { busca as q, le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { Anexo, TipoAnexo } from './exames';

  /** Os papéis da pessoa, como folhas numa mesa. `vez` muda quando chega arquivo novo. */
  const { id, nome, vez, onmudou }: { id: Id; nome: string; vez: number; onmudou: () => void } = $props();
  let l = $state.raw<Anexo[] | null>(null);
  let mais = $state<string | null>(null);
  let fora = $state(false);
  let erro = $state('');
  let pop = $state.raw<{ i: number; de: Origem } | null>(null);
  const TIPO: Record<TipoAnexo, string> = { exame: 'Exame', laudo: 'Laudo', foto: 'Foto', documento: 'Documento' };
  async function busca(cursor: string | null, excluidos: boolean): Promise<void> {
    try {
      const r = await le<Lista<Anexo>>(`/pacientes/${id}/anexos${q({ cursor, excluidos: excluidos ? 'true' : null })}`);
      // Com `excluidos` vêm os dois juntos.
      const itens = excluidos ? r.itens.filter((a) => a.excluido_em) : r.itens;
      l = cursor ? [...(l ?? []), ...itens] : itens;
      mais = r.cursor ?? null;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  fazDocumento.olha();
  $effect(() => {
    void vez;
    void busca(null, fora);
  });
</script>

{#if fazDocumento.tem}<p><button class="bt" onclick={() => rota.vai(`/documentos/novo?paciente=${id}`)}>Fazer um documento</button></p>{/if}
{#if l?.length || fora}
  <section class="sobe" aria-label="Arquivos">
    <header class="linha larga"><h3>Arquivos</h3><button class="bt solto" aria-pressed={fora} onclick={() => (fora = !fora)}>{fora ? 'Voltar aos arquivos' : 'Retirados'}</button></header>
    <ul>{#each l ?? [] as a, i (a.id)}
      <li class="sobe" style:--i={Math.min(i, 8)}><button class={['folha', { fora: a.excluido_em }]} onclick={(e) => (pop = { i, de: origemDe(e) })}>
        <span class="papel"><i></i><i></i><i></i></span>
        <b>{a.titulo}</b><small>{TIPO[a.tipo]}, {diaCheio(a.feito_em ?? partes(a.enviado_em, sessao.fuso).dia)}</small></button></li>
    {:else}<li class="apoio">Nada retirado.</li>{/each}</ul>
    {#if mais}<button class="bt solto" onclick={() => busca(mais, fora)}>Ver mais antigos</button>{/if}
  </section>
{:else if l}<p class="apoio">Nenhum arquivo de {primeiro(nome)} ainda. {matchMedia('(hover: hover)').matches ? 'Arraste um exame para cá.' : 'Mande a foto ou o PDF em Arquivo, ali em cima.'}</p>{/if}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if pop && l}{#await import('./PopArquivo.svelte') then { default: PopArquivo }}<PopArquivo paciente={id} itens={l} i={pop.i} de={pop.de} onfecha={() => (pop = null)} {onmudou} />{/await}{/if}

<style>
  header {
    min-height: var(--alvo);
  }
  header .bt {
    margin-right: -18px;
    color: var(--tinta-2);
  }
  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: 18px 14px;
  }
  .folha {
    display: grid;
    gap: 3px;
    width: 100%;
    text-align: left;
    align-content: start;
  }
  .papel {
    display: grid;
    align-content: end;
    gap: 7px;
    height: 112px;
    margin-bottom: 8px;
    padding: 16px;
    border: 1px solid var(--linha);
    border-radius: 6px var(--r-g) 6px 6px;
    background: var(--folha, Canvas);
    color: var(--link);
    transition: transform 220ms var(--curva), box-shadow 220ms;
  }
  .folha:hover .papel {
    transform: translateY(-5px) rotate(-1.2deg);
    box-shadow: var(--sombra);
  }
  .papel :global(svg) {
    margin-bottom: auto;
  }
  .papel i {
    height: 5px;
    border-radius: 3px;
    background: var(--linha);
  }
  .papel i:last-child {
    width: 60%;
  }
  .fora .papel {
    background: var(--nevoa);
    color: var(--tinta-3);
    border-style: dashed;
  }
  b {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
