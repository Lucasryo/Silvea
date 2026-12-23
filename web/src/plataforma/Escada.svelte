<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { alcance, escada, MOVIMENTOS, type MesDeReceita, type TipoMovimento } from './empresa';

  /**
   * O mês como uma escada: a linha é a receita, cada bloco é o quanto ela subiu ou desceu. O que se ganha é cheio,
   * o que se perde é riscado, então não depende de cor. Em pé na tela larga; no celular a mesma conta deitada.
   */
  interface Props { m: MesDeReceita; olhado: TipoMovimento | null; fim: string; onabre: (t: TipoMovimento, e: Event) => void }
  const { m, olhado, fim, onabre }: Props = $props();
  let largo = $state(900);
  const id = $props.id();
  const ALTO = 250;
  const TOPO = 34;
  const CHAO = 40;
  const d = $derived(escada(m));
  const faixa = $derived(alcance(m));
  const n = $derived(d.length + 2);
  const deitada = $derived(largo < 620);
  const passo = $derived(largo / n);
  const y = (v: number): number => TOPO + (1 - (v - faixa[0]) / (faixa[1] - faixa[0])) * (ALTO - TOPO - CHAO);
  const x = (v: number): number => ((v - faixa[0]) / (faixa[1] - faixa[0])) * 100;
  const sinal = (t: TipoMovimento): string => (MOVIMENTOS[t].soma > 0 ? '+' : '\u2212');
</script>

<div class="escada" bind:clientWidth={largo}>
  {#if deitada}
    <ul class="deitada">
      <li class="ponta"><span>Começo</span><b>{reais(m.comeco)}</b></li>
      {#each d as g (g.tipo)}<li><button onclick={(e) => onabre(g.tipo, e)}><span>{MOVIMENTOS[g.tipo].t}</span><b>{sinal(g.tipo)} {reais(g.valor)}</b><i class={{ perde: g.ate < g.de }} style:left="{x(Math.min(g.de, g.ate))}%" style:width="{Math.max(1.5, Math.abs(x(g.ate) - x(g.de)))}%"></i></button></li>{/each}
      <li class="ponta"><span>{fim}</span><b>{reais(m.fim)}</b></li>
    </ul>
  {:else}
    <svg width={largo} height={ALTO} viewBox="0 0 {largo} {ALTO}" aria-hidden="true">
      <defs><pattern id="{id}-r" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="7" height="7" fill="#fff" /><rect width="2" height="7" fill="var(--tinta-2)" /></pattern></defs>
      <line class="chao" x1="0" x2={largo} y1={ALTO - CHAO + 0.5} y2={ALTO - CHAO + 0.5} />
      <line class="nivel" x1="10" x2={passo * 1.16} y1={y(m.comeco)} y2={y(m.comeco)} />
      {#each d as g, k (g.tipo)}
        {const x0 = $derived(passo * (k + 1))}
        <line class="nivel" x1={x0 + passo * 0.84} x2={x0 + passo * 1.16} y1={y(g.ate)} y2={y(g.ate)} />
        <rect class={['bloco', { vez: olhado === g.tipo, apaga: olhado && olhado !== g.tipo }]} style:--i={k} x={x0 + passo * 0.16} width={passo * 0.68} rx="4" y={Math.min(y(g.de), y(g.ate))} height={Math.max(3, Math.abs(y(g.ate) - y(g.de)))} fill={g.ate > g.de ? 'var(--cor)' : `url(#${id}-r)`} stroke={g.ate > g.de ? 'none' : 'var(--tinta-2)'} />
        <text x={x0 + passo / 2} y={Math.min(y(g.de), y(g.ate)) - 10}>{sinal(g.tipo)} {reais(g.valor)}</text>
      {/each}
      <line class="nivel" x1={passo * (n - 1)} x2={largo - 10} y1={y(m.fim)} y2={y(m.fim)} />
      <text class="forte" x={passo / 2} y={y(m.comeco) - 12}>{reais(m.comeco)}</text>
      <text class="forte" x={largo - passo / 2} y={y(m.fim) - 12}>{reais(m.fim)}</text>
      <circle class="agora" cx={largo - passo / 2} cy={y(m.fim)} r="5" />
      <text class="nome" x={passo / 2} y={ALTO - 14}>Começo</text>
      <text class="nome" x={largo - passo / 2} y={ALTO - 14}>{fim}</text>
    </svg>
    <div class="tocas" style:left="{passo}px" style:right="{passo}px">{#each d as g (g.tipo)}<button aria-label="{MOVIMENTOS[g.tipo].t}: {sinal(g.tipo)} {reais(g.valor)}. Ver quem" onclick={(e) => onabre(g.tipo, e)}><span>{MOVIMENTOS[g.tipo].t}</span></button>{/each}</div>
  {/if}
</div>

<style>
  .escada {
    position: relative;
  }
  svg {
    overflow: visible;
  }
  .chao {
    stroke: var(--linha);
  }
  .nivel {
    stroke: var(--tinta);
    stroke-width: 2;
    stroke-linecap: round;
  }
  .bloco {
    transform-box: fill-box;
    transform-origin: 50% 100%;
    transition: opacity 180ms;
    animation: cresce 420ms var(--curva) calc(var(--i) * 70ms) backwards;
  }
  @keyframes cresce {
    from {
      opacity: 0;
      transform: scaleY(0.2);
    }
  }
  .apaga {
    opacity: 0.35;
  }
  .agora {
    fill: var(--cor);
    stroke: #fff;
    stroke-width: 2;
  }
  text {
    fill: var(--tinta);
    font-size: 13px;
    font-weight: 550;
    text-anchor: middle;
  }
  .forte {
    font-size: 15px;
    font-weight: 600;
  }
  .nome {
    fill: var(--tinta-2);
    font-weight: 400;
  }
  .tocas {
    position: absolute;
    inset-block: 0;
    display: flex;
  }
  .tocas button {
    flex: 1;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    padding-bottom: 8px;
    border-radius: var(--r);
    transition: background-color 140ms;
  }
  .tocas button:hover {
    background: rgb(20 20 22 / 0.028);
  }
  .tocas span {
    font-size: 13px;
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 5px;
  }
  .deitada {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .deitada li + li {
    border-top: 1px solid var(--linha);
  }
  .deitada .ponta,
  .deitada button {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    width: 100%;
    min-height: 48px;
    padding: 8px 14px;
  }
  .deitada .ponta {
    background: var(--nevoa);
  }
  .deitada button span {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 5px;
  }
  .deitada b {
    font-weight: 600;
  }
  .deitada i {
    position: relative;
    flex: none;
    height: 8px;
    margin-top: 8px;
    margin-right: 100%;
    border-radius: 3px;
    background: var(--cor);
  }
  .deitada .perde {
    border: 1px solid var(--tinta-2);
    background: repeating-linear-gradient(135deg, var(--tinta-2) 0 1.5px, #fff 1.5px 5px);
  }
</style>
