<script lang="ts">
  import type { Repasse } from '../dinheiro/tipos';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { rio, type Qual } from './conta';
  /** Do atendimento ao que a pessoa recebe. Cada braço que sai tem a largura do valor, e o valor em texto ao lado. */
  const { r, teto, i = 0, so = false, onver, onpapel }: { r: Repasse; teto: number; i?: number; so?: boolean; onver: (q: Qual | 'ajuste', de: Origem) => void; onpapel?: ((de: Origem) => void) | undefined } = $props();
  const X = 126;
  const g = $derived(rio(r, teto, X));
  let aceso = $state<Qual | 'ajuste' | null>(null);
  const menos = (v: number): string => (v ? comSinal(-v) : reais(0));
  const v = $derived<{ q: Qual | 'ajuste'; y: number; t: string; s: string; v: string; c?: string }[]>([
    { q: 'produzido', y: 0, t: 'Produzido', s: plural(r.linhas, 'atendimento', 'atendimentos'), v: reais(r.produzido) },
    { q: 'nao_entrou', y: 62, t: 'Ainda não entrou', s: r.nao_entrou ? (r.retido ? `segura ${reais(r.retido)} do repasse` : r.sem_regra.length ? 'sem regra de repasse ainda' : 'não muda o valor fixo') : 'todo o dinheiro entrou', v: menos(r.nao_entrou), ...(r.nao_entrou && { c: 'atencao' }) },
    { q: 'descontos', y: 124, t: 'Descontos', s: r.descontos ? 'taxa e material' : 'nada descontado', v: menos(r.descontos) },
    { q: 'base', y: 178, t: 'Base', s: 'entrou, já sem descontos', v: reais(r.base) },
    { q: 'fica', y: 236, t: r.fica < 0 ? 'A clínica completa' : 'Fica na clínica', s: r.fica < 0 ? 'o valor fixo passou da base' : 'base menos o repasse', v: r.fica < 0 ? comSinal(-r.fica) : menos(r.fica) },
    { q: 'ajuste', y: 304, t: 'Ajuste', s: r.ajustes.length ? `${plural(r.ajustes.length, 'feito', 'feitos')} à mão, com motivo` : 'ninguém mexeu', v: r.ajuste ? comSinal(r.ajuste) : 'nenhum' },
  ]);
</script>

<section class="pessoa sobe" style:--i={i} aria-label={r.profissional.nome}>
  <div class="quadro">
    <svg class={{ aceso }} width={X} height="440" viewBox="0 0 {X} 440" aria-hidden="true">
      <g class="desce">
        <path class={['claro', { vez: aceso === 'produzido' || aceso === 'base' }]} d={g.claro} />
        <path class={['preso', { vez: aceso === 'nao_entrou' }]} d={g.preso} />
        <path class={['tira', { vez: aceso === 'descontos' }]} d={g.tira} />
        <path class={['claro', { vez: aceso === 'fica' }]} d={g.fica} />
        {#if g.tampa}<rect class="tampa" x={X - 2} y={g.tampa.y} width="2" height={g.tampa.h} />{/if}
        <path class="cheio" d={g.cheio} />
        <path class="mao" d={g.ajuste} />
      </g>
    </svg>
    {#each v as l (l.q)}
      <button class={['valor', l.c]} style:top="{l.y}px" onclick={(e) => onver(l.q, origemDe(e))} onpointerenter={() => (aceso = l.q)} onpointerleave={() => (aceso = null)}><span class="cima"><span>{l.t}</span><b>{l.v}</b></span><small>{l.s}</small></button>
    {/each}
    <button class="recebe" onclick={(e) => onver('a_receber', origemDe(e))} onpointerenter={() => (aceso = 'a_receber')} onpointerleave={() => (aceso = null)}><span>{r.a_receber < 0 ? 'Fica devendo' : 'A receber'}</span><strong>{reais(Math.abs(r.a_receber))}</strong></button>
  </div>
  {#if so && r.sem_regra.length}<p class="apoio" role="status">{r.sem_regra.length === 1 ? '1 atendimento ainda não tem' : `${r.sem_regra.length} atendimentos ainda não têm`} regra de repasse, e por isso não {r.sem_regra.length === 1 ? 'soma' : 'somam'} aqui. Fale com quem cuida dos repasses.</p>{/if}
  <div class="linha">{#if !so}<button class="bt cresce" onclick={(e) => onver('a_receber', origemDe(e))}>Ver linha a linha</button>{/if}{#if onpapel}<button class="bt cresce" onclick={(e) => onpapel(origemDe(e))}>Ver no papel</button>{/if}</div>
</section>

<style>
  .pessoa {
    min-width: 0;
  }
  .quadro {
    position: relative;
    height: 440px;
    margin: 2px 0 12px;
  }
  svg {
    /* Camada própria: sem ela, há placa de vídeo que repete atrás do desenho um pedaço de outra parte da tela. */
    will-change: transform;
    position: absolute;
    inset: 0 auto auto 0;
  }
  .desce {
    animation: desce 900ms var(--curva) calc(var(--i, 0) * 60ms) backwards;
    transform-origin: 0 0;
  }
  /* Com o movimento desligado, a água já aparece pronta. */
  @media (prefers-reduced-motion: reduce) {
    .desce {
      animation: none;
    }
  }
  @keyframes desce {
    from {
      /* Zero exato, num desenho, some de vez no navegador do Android. */
      transform: scaleY(0.01);
    }
  }
  path {
    transition: opacity 180ms;
  }
  .aceso path:not(.vez, .cheio) {
    opacity: 0.45;
  }
  .claro {
    fill: color-mix(in srgb, var(--cor) 17%, var(--papel));
  }
  .cheio {
    fill: var(--cor);
  }
  .preso {
    fill: color-mix(in srgb, var(--ambar) 38%, var(--papel));
  }
  .tampa {
    fill: var(--atencao);
  }
  .tira {
    fill: var(--linha-forte);
  }
  .mao {
    fill: none;
    stroke: var(--tinta);
    stroke-width: 2.5;
  }
  .valor,
  .recebe {
    position: absolute;
    left: 134px;
    right: 0;
    min-height: var(--alvo-g);
    padding: 2px 6px;
    border-radius: var(--r-p);
  }
  .valor:hover,
  .recebe:hover {
    background: var(--nevoa);
  }
  .cima {
    display: flex;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 0 8px;
    font-size: 13.5px;
    white-space: nowrap;
  }
  .cima b {
    font-size: 14px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    text-decoration: underline dotted var(--tinta-3) 1px;
    text-underline-offset: 5px;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .atencao b {
    color: var(--atencao);
  }
  .recebe {
    bottom: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0 8px;
    color: var(--link);
    font-size: 13.5px;
    font-weight: 600;
  }
  strong {
    font-size: 23px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.3;
    white-space: nowrap;
  }
  /* No celular estreito o nome e o valor não cabem na mesma linha: o detalhe fica para o toque. */
  @media (max-width: 380px) {
    .cima {
      flex-wrap: wrap;
      gap: 0 8px;
    }
    .valor small {
      display: none;
    }
  }
  @media (max-width: 340px) {
    strong {
      font-size: 18px;
    }
  }
</style>
