<script lang="ts">
  import type { Trazido } from '../atendimento/linha';
  import { le } from '../nucleo/api';
  import type { Alergia, Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { trouxeDe } from './trouxe';

  /** Na primeira consulta aqui, o que o outro sistema já sabia: remédio em uso, alergia a conferir e a última evolução. */
  const { id, alergias, onalergia }: { id: Id; alergias: Alergia[]; onalergia: (de: Origem) => void } = $props();
  let itens = $state.raw<Trazido[]>([]);
  let falhou = $state(false);
  let pop = $state.raw<Origem | null>(null);
  const busca = (): void => {
    const qual = id;
    falhou = false;
    void le<{ itens: Trazido[] }>(`/pacientes/${qual}/trazidos`).then((r) => void (qual === id && (itens = r.itens)), () => void (qual === id && (falhou = true)));
  };
  $effect(busca);
  const v = $derived(trouxeDe(itens, alergias));
</script>

{#snippet bloco(t: string, l: Trazido[])}{#if l.length}<section><h3>{t}</h3>{#each l as x (x.id)}<p>{x.texto}{#if x.quando_texto || x.autor}<small>{[x.quando_texto, x.autor].filter(Boolean).join(', ')}</small>{/if}</p>{/each}</section>{/if}{/snippet}

{#if falhou}<button class="veio" onclick={busca}><span><b>Não deu para ler o que veio do outro sistema</b><small>Toque para tentar de novo</small></span></button>
{:else if v}<button class={['veio', { confere: v.alergias.length }]} onclick={(e) => (pop = origemDe(e))}><span><b class="corta">{v.t}</b><small class="corta">{v.sub}</small></span></button>{/if}
{#if pop && v}<Pop titulo="Veio do outro sistema" sub="Como estava escrito lá" de={pop} largura={460} onfecha={() => (pop = null)}>{#snippet children(fecha)}
  <div class="pilha">
    {#if v.alergias.length}<section class="conferir"><h3>Alergias a conferir</h3>{#each v.alergias as a (a.id)}<p>{a.substancia}{#if a.reacao}<small>{a.reacao}</small>{/if}</p>{/each}<button class="bt tinta" onclick={(e) => { const de = origemDe(e); fecha(); onalergia(de); }}>Conferir com a pessoa</button></section>{/if}
    {@render bloco('Remédios que usava', v.remedios)}
    {@render bloco('Anotações', v.avisos)}
    {@render bloco('Última evolução', v.ultima ? [v.ultima] : [])}
  </div>{/snippet}</Pop>{/if}

<style>
  .veio {
    display: flex;
    flex: 1 1 172px;
    align-items: center;
    min-width: 172px;
    min-height: 52px;
    padding: 7px 16px;
    border-left: 1px solid var(--linha);
    line-height: 1.35;
    text-align: left;
    transition: background-color 140ms;
  }
  .veio:hover {
    background: var(--nevoa);
  }
  .confere {
    background: var(--suave);
  }
  span {
    min-width: 0;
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
    font-size: 12.5px;
  }
  h3 {
    margin-bottom: 4px;
    font-size: 13px;
    font-weight: 600;
  }
  p {
    padding: 6px 0;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  .conferir .bt {
    margin-top: 6px;
  }
</style>
