<script lang="ts">
  import { diaCheio } from '../../nucleo/tempo';
  import type { Ponto, Regua } from './tipos';

  /** A mesma conta em cada exame que a ficha tem, com a idade daquele dia. As linhas finas são os cortes publicados. */
  const { pontos, regua, unidade, nome }: { pontos: Ponto[]; regua: Regua; unidade: string; nome: string } = $props();
  let em = $state(-1);
  let tabela = $state(false);
  const teto = $derived(Math.max(regua.itens.at(-1)!.ate, ...pontos.map((p) => p.v)) * 1.02);
  const t0 = $derived(Date.parse(pontos[0]!.em)), t1 = $derived(Date.parse(pontos.at(-1)!.em));
  const x = (p: Ponto): number => (t0 === t1 ? 50 : ((Date.parse(p.em) - t0) / (t1 - t0)) * 100);
  const y = (v: number): number => 100 - (v / teto) * 100;
  const faixa = (v: number): string => (regua.itens.find((q) => v < q.ate) ?? regua.itens.at(-1)!).curto;
  const visto = $derived(pontos[em < 0 ? pontos.length - 1 : em]!);
  function perto(e: PointerEvent & { currentTarget: HTMLElement }): void {
    const r = e.currentTarget.getBoundingClientRect(), q = ((e.clientX - r.x) / r.width) * 100;
    em = pontos.reduce((m, p, i) => (Math.abs(x(p) - q) < Math.abs(x(pontos[m]!) - q) ? i : m), 0);
  }
  function tecla(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    em = Math.max(0, Math.min(pontos.length - 1, (em < 0 ? pontos.length - 1 : em) + d));
  }
</script>

<section aria-label="{nome} no tempo">
  <header><h3>Em cada exame</h3><button type="button" class="bt solto" aria-pressed={tabela} onclick={() => (tabela = !tabela)}>{tabela ? 'Ver a linha' : 'Ver em tabela'}</button></header>
  {#if tabela}
    <table>
      <thead><tr><th scope="col">Dia</th><th scope="col" class="d">{unidade}</th><th scope="col" class="d">Faixa</th></tr></thead>
      <tbody>{#each [...pontos].reverse() as p, i (i)}<tr><td>{diaCheio(p.em)}</td><td class="d"><b>{p.v}</b></td><td class="d">{faixa(p.v)}</td></tr>{/each}</tbody>
    </table>
  {:else}
    <p class="lido" aria-live="polite"><b>{visto.v}</b> <span>{unidade}, em {diaCheio(visto.em)}. {faixa(visto.v)}</span></p>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="quadro">
      <div class="area" role="slider" tabindex="0" aria-label="{nome} em cada exame. Setas andam" aria-valuemin={0} aria-valuemax={pontos.length - 1} aria-valuenow={em < 0 ? pontos.length - 1 : em} aria-valuetext="{visto.v} {unidade}, em {diaCheio(visto.em)}" onpointermove={perto} onpointerdown={perto} onpointerleave={() => (em = -1)} onkeydown={tecla}>
        {#each regua.itens.slice(1) as q (q.nome)}<span class="corte" style:top="{y(q.de)}%"></span>{/each}
        {#if em >= 0}<span class="mira" style:left="{x(visto)}%"></span>{/if}
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><polyline points={pontos.map((p) => `${x(p)},${y(p.v)}`).join(' ')} /></svg>
        {#each pontos as p, i (i)}<i class={{ ultimo: i === pontos.length - 1, visto: p === visto }} style:left="{x(p)}%" style:top="{y(p.v)}%"></i>{/each}
      </div>
      <div class="nomes" aria-hidden="true">{#each regua.itens as q, i (q.nome)}<span style:top="{y((q.de + (i === regua.itens.length - 1 ? teto : q.ate)) / 2)}%">{q.curto}</span>{/each}</div>
    </div>
    <p class="pes" aria-hidden="true"><span>{diaCheio(pontos[0]!.em)}</span><span>{diaCheio(pontos.at(-1)!.em)}</span></p>
  {/if}
</section>

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .lido b {
    font-size: 16px;
    font-weight: 600;
  }
  .lido span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .quadro {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 30px;
    gap: 14px;
    height: 168px;
    margin-top: 10px;
    padding-left: 6px;
  }
  .area,
  .nomes {
    position: relative;
  }
  .area {
    cursor: crosshair;
    touch-action: pan-y;
    border-bottom: 1px solid var(--linha-forte);
  }
  .corte {
    position: absolute;
    inset-inline: -6px 0;
    border-top: 1px solid var(--linha);
  }
  .mira {
    position: absolute;
    inset-block: 0;
    border-left: 1px solid var(--tinta-3);
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  polyline {
    fill: none;
    stroke: var(--tinta-3);
    stroke-width: 2;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  i {
    position: absolute;
    width: 12px;
    height: 12px;
    margin: -6px;
    border: 2px solid var(--papel);
    border-radius: 50%;
    background: var(--tinta-3);
    transition: scale 160ms var(--curva);
  }
  i.ultimo {
    background: var(--cor);
    box-shadow: 0 0 0 1px var(--tinta-3);
  }
  i.visto {
    scale: 1.25;
  }
  .nomes span {
    position: absolute;
    translate: 0 -50%;
    color: var(--tinta-3);
    font-size: 12px;
    line-height: 1;
  }
  .pes {
    display: flex;
    justify-content: space-between;
    margin: 6px 44px 0 0;
    color: var(--tinta-3);
    font-size: 12px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  th {
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 500;
    text-align: left;
  }
  th,
  td {
    padding: 7px 0;
    border-bottom: 1px solid var(--linha);
  }
  .d {
    text-align: right;
  }
</style>
