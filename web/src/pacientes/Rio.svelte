<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pasta } from '../agenda/pasta';
  import { recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, horaDe, MESES } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Dia } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { faz } from './diz';
  import { desdeAUltima, porDia, type Evento, type TipoEvento } from './historia';
  import type { Historia } from './historia.svelte';

  /** A linha do tempo: cada dia é uma visita, com tudo que saiu dela junto. O que ainda vem fica acima do hoje. */
  interface Props { h: Historia; nome: string; so?: TipoEvento[] | null; vazio: string; fixo?: (e: Evento) => boolean; onabre: (e: Evento, de: Origem) => void }
  const { h, nome, so = null, vazio, fixo = () => false, onabre }: Props = $props();
  const ICONE: Record<TipoEvento, NomeIcone> = { consulta: 'pessoa', horario: 'agenda', receita: 'receita', documento: 'documento', exame: 'gotas', arquivo: 'papel', orcamento: 'carteira', dinheiro: 'caixa', mensagem: 'conversa' };
  const meu = $derived(agenda.prof(sessao.eu?.usuario.profissional_id ?? null));
  const n = $derived(desdeAUltima(h.eventos, meu ? { id: meu.id, nomes: [meu.nome, meu.curto] } : null, sessao.hoje));
  let soNovos = $state(false);
  const vista = $derived(h.eventos.filter((e) => (!so || so.includes(e.tipo)) && (!soNovos || n.novos.has(e.chave))));
  const dias = $derived(porDia(vista));
  const adiante = $derived(dias.filter((d) => d.dia > sessao.hoje));
  const antes = $derived(dias.filter((d) => d.dia <= sessao.hoje));
  const quemE = (e: Evento): string => (e.prof ? (agenda.prof(e.prof)?.curto ?? e.quem ?? '') : (e.quem ?? ''));
  const temHora = (e: Evento): boolean => e.tipo === 'consulta' || e.tipo === 'horario';
  let indo = $state(false);
  let erro = $state('');
  async function mais(): Promise<void> {
    indo = true;
    erro = '';
    await h.maisAntigos().catch((e: unknown) => (erro = recado(e)));
    indo = false;
  }
  let caixa = $state<HTMLElement>();
  let aceso = $state<Dia | null>(null);
  export function vai(d: Dia): void {
    soNovos = false;
    aceso = d;
    requestAnimationFrame(() => caixa?.querySelector(`[data-dia="${d}"]`)?.scrollIntoView({ block: 'center', behavior: 'smooth' }));
    setTimeout(() => (aceso = null), 1500);
  }
</script>

{#snippet umDia(d: { dia: Dia; itens: Evento[] }, i: number)}
  <li class={['dia', { aceso: aceso === d.dia }]} data-dia={d.dia}>
    <div class="quando"><b>{+d.dia.slice(8)} {MESES[+d.dia.slice(5, 7) - 1]!.slice(0, 3)}</b><small>{d.dia > sessao.hoje ? 'marcado' : faz(d.dia, sessao.hoje)}</small></div>
    <ul>
      {#each d.itens as e (e.chave)}
        <li class="sobe" style:--i={Math.min(i, 8)}>
          <button class={{ simples: !e.texto }} disabled={fixo(e)} onclick={(x) => onabre(e, origemDe(x))} style:--p={e.prof ? pasta(e.prof) : 'var(--linha-forte)'}>
            <Icone nome={ICONE[e.tipo]} t={17} />
            <span class="cresce"><span class="alto"><b>{e.titulo}</b>{#if temHora(e)}<span class="hora">{horaDe(e.quando, sessao.fuso)}</span>{/if}{#if quemE(e)}<span class="quem corta">{quemE(e)}</span>{/if}</span>
              {#if e.texto}<span class={['texto', { curto: e.tipo !== 'consulta' }]}>{e.texto}</span>{/if}</span>
            {#if n.novos.has(e.chave)}<span class="etiqueta cor">novo para você</span>{/if}
            {#if e.etiqueta}<span class={['etiqueta', e.etiqueta.tom]}>{e.etiqueta.t}</span>{/if}
            {#if e.valor !== undefined}<span class="valores">{reais(e.valor)}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  </li>
{/snippet}

<div class="rio" bind:this={caixa}>
  {#if n.ultima && n.novos.size && (!so || so.includes('consulta'))}
    <p class="novo"><span class="cresce"><b>{plural(n.novos.size, 'coisa nova', 'coisas novas')}</b> desde a sua última consulta com {primeiro(nome)}, {faz(n.ultima.dia, sessao.hoje)}.</span><button class="bt solto" aria-pressed={soNovos} onclick={() => (soNovos = !soNovos)}>{soNovos ? 'Ver tudo' : 'Ver só elas'}</button></p>
  {/if}
  {#if adiante.length}
    <ol>{#each adiante as d, i (d.dia)}{@render umDia(d, i)}{/each}</ol>
  {/if}
  {#if vista.length && (!so || adiante.length)}<p class="hoje"><b>Hoje</b><span>{alta(diaLongo(sessao.hoje))}</span></p>{/if}
  {#if antes.length}
    <ol>
      {#each antes as d, i (d.dia)}
        {#if i > 0 && d.dia.slice(0, 4) !== antes[i - 1]!.dia.slice(0, 4)}<li class="ano">{d.dia.slice(0, 4)}</li>{/if}
        {@render umDia(d, i)}
      {/each}
    </ol>
  {:else if h.prontas}<p class="apoio nada">{vazio}</p>{/if}
  {#if h.mais}<button class="bt todo" disabled={indo} onclick={mais}>{indo ? 'Buscando' : 'Ver mais antigos'}</button>{/if}
  {#if erro || h.erro}<p class="erro" role="alert">{erro || h.erro} <button class="bt link" onclick={() => h.fora()}>Tentar de novo</button></p>{/if}
</div>

<style>
  .rio {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }
  ol {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }
  .dia {
    display: grid;
    grid-template-columns: 84px minmax(0, 1fr);
    scroll-margin: 220px;
  }
  .quando {
    padding-top: 12px;
    line-height: 1.35;
  }
  .quando b,
  .quando small {
    position: sticky;
    top: 190px;
    display: block;
  }
  .quando small {
    top: 209px;
  }
  .dia ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: #fff;
    overflow: hidden;
    transition: border-color 300ms, box-shadow 300ms;
  }
  .aceso ul {
    border-color: var(--cor);
    box-shadow: 0 0 0 3px rgb(15 92 70 / 0.14);
  }
  .dia li + li {
    border-top: 1px solid var(--linha);
  }
  button {
    text-align: left;
  }
  .dia button {
    position: relative;
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    min-height: 46px;
    padding: 9px 14px 9px 17px;
    transition: background-color 120ms;
  }
  .dia button::before {
    content: '';
    position: absolute;
    inset: 8px auto 8px 6px;
    width: 3px;
    border-radius: 2px;
    background: var(--p);
  }
  .dia button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .dia button:focus-visible {
    outline-offset: -2px;
  }
  .dia button > :global(svg) {
    align-self: flex-start;
    margin-top: 2px;
    color: var(--tinta-3);
  }
  .dia button.simples > :global(svg) {
    align-self: center;
    margin-top: 0;
  }
  .alto {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }
  b {
    font-weight: 600;
  }
  .hora,
  .quem {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .texto {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    color: var(--tinta-2);
  }
  .curto {
    -webkit-line-clamp: 1;
    line-clamp: 1;
    font-size: 13px;
  }
  .valores {
    font-weight: 600;
    white-space: nowrap;
  }
  small {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  /* O agora corta a linha do tempo no meio: acima é o que vem, abaixo é o que foi. */
  .hoje {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .hoje b {
    padding: 0 7px;
    border-radius: 5px;
    background: var(--ambar);
    color: var(--tinta);
    font-size: 12px;
    line-height: 20px;
  }
  .hoje::after {
    content: '';
    flex: 1;
    height: 2px;
    border-radius: 2px;
    background: var(--ambar);
  }
  .ano {
    padding: 8px 0 0;
    color: var(--tinta-3);
    font-weight: 600;
  }
  .novo {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 3px 4px 3px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .novo .bt {
    color: var(--link);
  }
  .nada {
    padding: 14px 0;
  }
  @media (max-width: 760px) {
    .dia {
      grid-template-columns: minmax(0, 1fr);
      gap: 4px;
    }
    .quando {
      display: flex;
      align-items: baseline;
      gap: 8px;
      padding-top: 4px;
    }
    .quando b,
    .quando small {
      position: static;
    }
    .dia button {
      flex-wrap: wrap;
      gap: 4px 10px;
    }
    .dia button .cresce {
      flex: 1 1 calc(100% - 40px);
    }
    .dia button .etiqueta {
      margin-left: 27px;
    }
    .valores {
      margin-left: auto;
    }
  }
</style>
