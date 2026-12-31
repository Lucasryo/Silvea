<script lang="ts">
  import { cubicOut } from 'svelte/easing';
  import { flip } from 'svelte/animate';
  import { prefersReducedMotion } from 'svelte/motion';
  import { MediaQuery } from 'svelte/reactivity';
  import { crossfade } from 'svelte/transition';
  import type { Coluna, OrcamentoCurto, Quadro, Resposta } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Valor from '../pecas/novas/Valor.svelte';
  import Cartao from './Cartao.svelte';
  import { COLUNAS, type Abre, type Vivo } from './regra';

  /** Quatro colunas. Arrastar um cartão para outra abre a resposta já escolhida; quem muda de coluna anda até lá. */
  interface Props {
    q: Quadro;
    passa: (o: OrcamentoCurto) => boolean;
    vivo: Vivo | null;
    onabre: (q: Abre, o: OrcamentoCurto, de: Origem) => void;
    oncoluna: (c: Coluna, de: Origem) => void;
    onfila: (de: Origem) => void;
    onsolta: (o: OrcamentoCurto, r: Resposta, de: Origem) => void;
    onresolve: (de: Origem) => void;
    onlarga: () => void;
  }
  const { q, passa, vivo, onabre, oncoluna, onfila, onsolta, onresolve, onlarga }: Props = $props();
  const estreito = new MediaQuery('max-width: 1000px');
  // No celular abre na primeira coluna que tem alguém.
  // svelte-ignore state_referenced_locally
  let mostra = $state<Coluna>(COLUNAS.find((c) => q.somas[c.v].n)?.v ?? 'hoje');
  const dura = $derived(prefersReducedMotion.current ? 0 : 380);
  const [manda, recebe] = crossfade({ duration: () => dura, easing: cubicOut });
  const RESP: Record<Coluna, Resposta> = { hoje: 'pensando', adiante: 'pensando', fecharam: 'fechou', recusaram: 'recusou' };

  let puxa = $state.raw<{ o: OrcamentoCurto; de: Coluna } | null>(null);
  let sobre = $state<Coluna | null>(null);
  const aceita = (c: Coluna): boolean => Boolean(puxa && c !== puxa.de && c !== 'hoje' && puxa.o.situacao !== 'fechado' && !(c === 'adiante' && puxa.o.situacao === 'recusado'));
  const DICA: Partial<Record<Coluna, string>> = { adiante: 'Solte para chamar outro dia', fecharam: 'Solte se fechou', recusaram: 'Solte se não quer' };
  const lista = (c: Coluna): OrcamentoCurto[] => {
    const v = q[c].filter(passa);
    return vivo ? [...v.filter((o) => o.id === vivo.o.id), ...v.filter((o) => o.id !== vivo.o.id)] : v;
  };
</script>

<div class="cols">
  {#each COLUNAS as c (c.v)}
    {const v = $derived(lista(c.v))}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <section
      aria-label="{c.t}, {plural(q.somas[c.v].n, 'orçamento', 'orçamentos')}"
      class={['bandeja', { aqui: mostra === c.v, alvo: aceita(c.v), sobre: sobre === c.v && aceita(c.v) }]}
      ondragover={(e) => { if (aceita(c.v)) { e.preventDefault(); sobre = c.v; } }}
      ondragleave={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) sobre = null; }}
      ondrop={(e) => { e.preventDefault(); if (puxa && aceita(c.v)) onsolta(puxa.o, RESP[c.v], { x: e.clientX, y: e.clientY, w: 0, h: 0 }); puxa = null; sobre = null; }}
    >
      <button class="cabeca" aria-pressed={estreito.current ? mostra === c.v : undefined} aria-label="{c.t}: {reais(q.somas[c.v].valor)}. {estreito.current ? 'Ver a lista' : 'Por dentro da soma'}" onclick={(e) => (estreito.current ? (mostra = c.v) : oncoluna(c.v, origemDe(e)))}>
        <i style:background={c.cor}></i><h2>{c.t}</h2><b>{q.somas[c.v].n}</b>{#if vivo && q[c.v].some((o) => o.id === vivo.o.id)}<u><span class="so-leitor">tem novidade</span></u>{/if}<span class="soma"><Valor v={q.somas[c.v].valor} /></span>
      </button>
      <div class="lista">
        {#if puxa && aceita(c.v)}<p class="dica">{DICA[c.v]}</p>{/if}
        {#if estreito.current && q.somas[c.v].n > 1}<button class="bt link dentro dedo" onclick={(e) => oncoluna(c.v, origemDe(e))}>Por dentro de {reais(q.somas[c.v].valor)}</button>{/if}
        {#if c.v === 'hoje' && q.hoje.length}<button class="bt todo fila" onclick={(e) => onfila(origemDe(e))}>{q.hoje.length === 1 ? 'Ler a mensagem de hoje' : `Ler as ${q.hoje.length} mensagens de hoje`}</button>{/if}
        {#each v as o (o.id)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class={['ficha', { indo: puxa?.o.id === o.id }]} draggable={o.situacao !== 'fechado' && !estreito.current} ondragstart={(e) => { puxa = { o, de: c.v }; if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move'; }} ondragend={() => { puxa = null; sobre = null; }} in:recebe={{ key: o.id }} out:manda={{ key: o.id }} animate:flip={{ duration: dura }}>
            <Cartao {o} vivo={vivo?.o.id === o.id ? vivo : null} {onabre} {onresolve} {onlarga} />
          </div>
        {:else}<p class="vazia">{q[c.v].length ? 'Ninguém com esse nome aqui.' : c.vazio}</p>{/each}
        {#if q.somas[c.v].n > q[c.v].length}<p class="vazia">Mais {q.somas[c.v].n - q[c.v].length} fora desta lista. A soma conta todos.</p>{/if}
      </div>
    </section>
  {/each}
</div>

<style>
  .cols {
    display: grid;
    grid-template-columns: repeat(4, minmax(248px, 1fr));
    gap: 12px;
    align-items: stretch;
    position: relative;
    overflow-x: auto;
  }
  section {
    min-height: 260px;
    padding: 0 7px 7px;
    transition: background-color 180ms, border-color 180ms;
  }
  /* A soma de um mês grande desce para a linha de baixo, em vez de sair da coluna. */
  .cabeca {
    flex-wrap: wrap;
    row-gap: 0;
    width: 100%;
    min-height: 44px;
    padding: 4px 6px;
  }
  i {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 3px;
  }
  h2 {
    color: var(--tinta);
    font-size: 13.5px;
    white-space: nowrap;
  }
  .cabeca b {
    color: var(--tinta-2);
    font-weight: 550;
  }
  .soma {
    margin-left: auto;
  }
  .soma :global(.valor) {
    font-size: 14px;
    letter-spacing: -0.012em;
  }
  .cabeca:hover .soma :global(.valor) {
    color: var(--tinta);
  }
  u {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ambar);
  }
  .lista {
    display: grid;
    align-content: start;
    gap: 7px;
  }
  .fila {
    border-style: dashed;
    background: none;
    box-shadow: none;
    color: var(--tinta);
    font-size: 13px;
  }
  .ficha {
    min-width: 0;
    border-radius: var(--r);
  }
  .indo {
    opacity: 0.4;
  }
  .alvo {
    border-style: dashed;
    border-color: var(--linha-forte);
  }
  .sobre {
    border-color: var(--cor);
    background: var(--suave);
  }
  .dica {
    padding: 12px;
    border-radius: var(--r);
    background: var(--papel);
    color: var(--tinta);
    font-size: 13px;
    font-weight: 550;
    text-align: center;
  }
  .vazia {
    padding: 10px 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .dentro {
    justify-self: start;
    margin-left: -11px;
    min-height: 32px;
  }
  /* No celular as quatro somas ficam no alto e escolhem qual lista aparece. */
  @media (max-width: 1000px) {
    .cols {
      overflow: visible;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 8px;
    }
    section {
      display: contents;
    }
    .cabeca {
      display: grid;
      grid-template-columns: auto minmax(0, auto) auto 1fr;
      gap: 0 6px;
      align-items: center;
      min-height: 58px;
      padding: 8px 10px;
      border: 1px solid var(--linha);
      border-radius: var(--r-g);
      background: var(--papel);
    }
    .cabeca h2 {
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .cabeca u {
      justify-self: start;
    }
    .soma {
      grid-column: 1 / -1;
      margin: 0;
    }
    .soma :global(.valor) {
      font-size: 17px;
    }
    .aqui .cabeca {
      border-color: var(--cor);
      background: var(--suave);
    }
    .lista {
      display: none;
      order: 1;
      grid-column: 1 / -1;
    }
    .aqui .lista {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr));
      margin-top: 6px;
    }
    .aqui .lista > :not(.ficha) {
      grid-column: 1 / -1;
    }
  }
  @media (max-width: 350px) {
    .cabeca {
      gap: 0 5px;
      padding-inline: 9px;
    }
    .cabeca h2 {
      font-size: 13px;
      letter-spacing: -0.01em;
    }
  }
</style>
