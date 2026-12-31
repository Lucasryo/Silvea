<script lang="ts">
  import { untrack } from 'svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, diaDaSemana, diaFalado, horaDe, partes, SEMANA } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { acha3 } from './perto';
  import type { VagaPerto } from './serie';

  /** Quem está sem lugar, no pé da agenda: toque num horário da grade, ou num dos três livres mais parecidos com o de antes. */
  interface Props { nome: string; /** Só quando é um horário que muda de lugar. */ c?: Compromisso | undefined; onpoe: (v: VagaPerto, de: Origem) => void; ondesiste: () => void }
  const { nome, c, onpoe, ondesiste }: Props = $props();
  let perto = $state.raw<VagaPerto[]>([]);
  /** "amanhã" ou "seg, 04/01": três cabem lado a lado no celular. */
  const dia = (v: VagaPerto): string => {
    const d = partes(v.inicio, sessao.fuso).dia;
    const fala = diaFalado(d, sessao.hoje);
    return /^\p{L}+$/u.test(fala) ? fala : `${SEMANA[diaDaSemana(d)]!.slice(0, 3)}, ${diaCurto(d)}`;
  };
  const id = $derived(c?.id);
  $effect(() => {
    void id;
    const x = untrack(() => c);
    perto = [];
    if (!x) return;
    let vale = true;
    const dia = partes(x.inicio, sessao.fuso).dia;
    void acha3(x, dia < sessao.hoje ? sessao.hoje : dia, sessao.fuso, true).then((v) => vale && (perto = v));
    return () => (vale = false);
  });
</script>

<div class="folga" aria-hidden="true"></div>
<div class="pondo" role="group" aria-label="Horário novo de {nome}">
  <div class="linha"><span class="cresce" role="status">Toque no horário novo de <b>{nome}</b>{#if perto.length}, ou escolha um destes{/if}</span><button class="bt" onclick={ondesiste}>Desistir</button></div>
  {#if perto.length}
    <div class="tres surge">{#each perto as v (v.inicio)}<button class="bt" onclick={(e) => onpoe(v, origemDe(e))}><small>{dia(v)}</small><b>{horaDe(v.inicio, sessao.fuso)}</b></button>{/each}</div>
  {/if}
</div>

<style>
  /* A barra fica por cima do fim do dia: a página ganha o tamanho dela, e os últimos horários sobem. */
  .folga {
    height: 124px;
  }
  .pondo {
    position: fixed;
    left: 50%;
    bottom: 24px;
    z-index: 9;
    display: grid;
    gap: 8px;
    width: max-content;
    max-width: calc(100vw - 24px);
    padding: 8px 8px 8px 20px;
    border-radius: var(--r-g);
    background: var(--tinta);
    color: var(--papel);
    box-shadow: var(--sombra-alta);
    translate: -50% 0;
    animation: sobe 320ms var(--curva);
  }
  .linha {
    gap: 14px;
  }
  .bt {
    color: var(--tinta);
  }
  .tres {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(0, 1fr));
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 6px;
    margin-left: -12px;
  }
  .tres .bt {
    display: grid;
    justify-items: center;
    gap: 0;
    height: auto;
    min-height: 48px;
    padding: 5px 8px;
    line-height: 1.3;
  }
  .tres b {
    font-variant-numeric: tabular-nums;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 500;
  }
  @media (max-width: 760px) {
    .pondo {
      bottom: calc(80px + env(safe-area-inset-bottom));
      width: calc(100vw - 24px);
    }
  }
</style>
