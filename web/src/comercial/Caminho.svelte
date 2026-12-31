<script lang="ts">
  import { cento, reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem as Ponto } from '../pecas/lugar';
  import { rio, type Faixa } from './regra';
  import type { DaOrigem } from './tipos';

  /** De onde as pessoas vêm e até onde chegam. Cada origem é uma faixa que afina; a largura é a conta. */
  const { itens, onorigem }: { itens: DaOrigem[]; onorigem: (o: DaOrigem, de: Ponto) => void } = $props();
  const r = $derived(rio(itens));
  let vez = $state<string | null>(null);
  const X = [0, 46, 74, 100];
  /** A faixa inteira num desenho só: parada, curva, parada. */
  function forma(f: Faixa): string {
    const p = (k: number, baixo: boolean): number => f.y[k]! + (baixo ? f.a[k]! : 0);
    const meio = (a: number, b: number): number => (a + b) / 2;
    const [y0, y1, y2] = [0, 1, 2].map((k) => p(k, false)) as [number, number, number];
    const [b0, b1, b2] = [0, 1, 2].map((k) => p(k, true)) as [number, number, number];
    const m1 = meio(X[1]! - 24, X[1]!);
    const m2 = meio(X[2]!, X[2]! - 22);
    return `M0 ${y0}H22C${m1} ${y0} ${m1} ${y1} ${X[1]} ${y1}H52C${m2} ${y1} ${m2} ${y2} ${X[2]} ${y2}H100V${b2}H${X[2]}C${m2} ${b2} ${m2} ${b1} 52 ${b1}H${X[1]}C${m1} ${b1} ${m1} ${b0} 22 ${b0}H0Z`;
  }
  const parte = (n: number, de: number): string => (de ? `${cento(Math.round((n * 100) / de) * 100)} de quem falou` : '');
  const alto = $derived(vez === null ? null : (r.faixas.find((f) => f.chave === vez) ?? null));
  const n = $derived(alto ? ([alto.o.contatos, alto.o.marcaram, alto.o.vieram] as const) : r.totais);
</script>

<section class="cartao" aria-label="De onde as pessoas vêm">
  <div class="topo" aria-live="off">
    <div class="origens"><span class="miudo">{alto ? alto.nome : 'Todas as origens'}</span></div>
    <div class="p0"><b>{n[0]}</b><span>falaram com a clínica</span></div>
    <div class="p1"><b>{n[1]}</b><span>marcaram<small>{parte(n[1], n[0])}</small></span></div>
    <div class="p2"><b>{n[2]}</b><span>vieram<small>{parte(n[2], n[0])}</small></span></div>
  </div>
  <div class="corpo">
    <ul>
      {#each r.faixas as f, i (f.chave)}
        <li class="sobe" style:--i={i} style:flex="{Math.max(f.a[0]!, 14)} 1 0">
          <button aria-label="{f.nome}: {plural(f.o.contatos, 'pessoa falou', 'pessoas falaram')}, {f.o.marcaram} marcaram, {f.o.vieram} vieram" class={{ apaga: vez !== null && vez !== f.chave }} onpointerenter={() => (vez = f.chave)} onpointerleave={() => (vez = null)} onfocus={() => (vez = f.chave)} onblur={() => (vez = null)} onclick={(e) => onorigem(f.o, origemDe(e))}>
            <b>{f.nome}</b><small>{f.o.custo_por_pessoa !== null ? `${reais(f.o.custo_por_pessoa)} por pessoa` : f.o.gasto ? `${reais(f.o.gasto)} gastos` : `${f.o.vieram} de ${f.o.contatos}`}</small>
          </button>
        </li>
      {/each}
    </ul>
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      {#each r.faixas as f, i (f.chave)}<path d={forma(f)} class={{ apaga: vez !== null && vez !== f.chave }} style:--t="{Math.max(24, 92 - i * 17)}%" style:--i={i} role="presentation" onpointerenter={() => (vez = f.chave)} onpointerleave={() => (vez = null)} />{/each}
    </svg>
  </div>
</section>

<style>
  section {
    padding: 20px 20px 22px;
  }
  .topo {
    display: grid;
    grid-template-columns: 190px 46fr 28fr 26fr;
    align-items: end;
    margin-bottom: 14px;
  }
  .topo > div:not(.origens) {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .topo b {
    font-size: 23px;
    font-weight: 600;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  .topo span {
    font-size: 13px;
    line-height: 1.25;
    color: var(--tinta-2);
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-3);
  }
  .corpo {
    display: grid;
    grid-template-columns: 190px 1fr;
    height: 268px;
  }
  ul {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-height: var(--alvo);
  }
  li button {
    align-self: center;
    min-height: var(--alvo);
    margin-left: -10px;
    padding: 2px 10px;
    border-radius: var(--r);
    transition: opacity 180ms, background-color 180ms;
  }
  li button:hover {
    background: var(--nevoa);
  }
  li b {
    /* A faixa do lado tem altura certa: o nome comprido fica numa linha, e o toque abre inteiro. */
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13.5px;
    font-weight: 600;
  }
  svg {
    width: 100%;
    height: 100%;
    animation: corre 900ms var(--curva) backwards;
  }
  path {
    fill: color-mix(in srgb, var(--cor) var(--t), var(--papel));
    transition: opacity 180ms;
  }
  .apaga {
    opacity: 0.22;
  }
  li .apaga {
    opacity: 0.5;
  }
  @keyframes corre {
    from {
      clip-path: inset(0 100% 0 0);
    }
    to {
      clip-path: inset(0);
    }
  }
  @media (max-width: 820px) {
    section {
      padding: 16px;
    }
    .topo {
      grid-template-columns: 1fr 1fr 1fr;
      gap: 8px;
    }
    .origens {
      display: none;
    }
    .topo > div:not(.origens) {
      display: block;
    }
    .topo span {
      display: block;
    }
    .corpo {
      grid-template-columns: 124px 1fr;
      height: 300px;
    }
  }
</style>
