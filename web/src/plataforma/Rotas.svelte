<script lang="ts">
  import { le, recado } from '../nucleo/api';
  import { diaCurto, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { lugar, milhar, PERIODOS, porCento, type Periodo, type Rota } from './console';
  import { FUSO } from './dados';
  import { tempoDe } from './sistema';

  /** Cada caminho do servidor, com o tempo que a maioria espera e o quanto mudou contra o período de antes. */
  type Ordem = 'pesa' | 'lenta' | 'falha' | 'piorou';
  interface Uma { passo_s: number; pedacos: number; linha: { ha: number; pedidos: number; falhas: number; p95_ms: number }[]; faixas: number[]; fins: number[] }
  let periodo = $state<Periodo>('24h');
  let ordem = $state<Ordem>('pesa');
  let acha = $state('');
  let v = $state.raw<Rota[] | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ r: Rota; de: Origem } | null>(null);
  let uma = $state.raw<Uma | null>(null);
  let falha = $state('');
  const olha = async (): Promise<void> => {
    const p = periodo;
    try {
      const r = await le<{ itens: Rota[] }>(`/plataforma/rotas?periodo=${p}`);
      if (p === periodo) [v, erro] = [r.itens, ''];
    } catch (e) {
      erro = recado(e);
    }
  };
  deTempos(olha, 60_000);
  const POUCO = 20;
  /** Só compara quem tem gente dos dois lados: dez pedidos não provam nada. */
  const mudou = (r: Rota): number | null => (r.antes && r.antes.pedidos >= POUCO && r.pedidos >= POUCO && r.antes.p95_ms ? Math.round(((r.p95_ms - r.antes.p95_ms) / r.antes.p95_ms) * 100) : null);
  const taxa = (r: Rota): number => r.falhas / Math.max(1, r.pedidos);
  const PESO: Record<Ordem, (r: Rota) => number> = { pesa: (r) => r.pedidos * r.media_ms, lenta: (r) => r.p95_ms, falha: (r) => r.falhas + taxa(r), piorou: (r) => mudou(r) ?? -999 };
  const itens = $derived([...(v ?? [])].filter((r) => r.rota.toLowerCase().includes(acha.trim().toLowerCase())).sort((a, b) => PESO[ordem](b) - PESO[ordem](a)));
  const tudo = $derived((v ?? []).reduce((t, r) => t + PESO.pesa(r), 0) || 1);
  async function abre(e: Event, r: Rota): Promise<void> {
    pop = { r, de: origemDe(e) };
    uma = null;
    falha = '';
    try {
      const x = await le<Uma>(`/plataforma/rotas/uma?rota=${encodeURIComponent(r.rota)}&periodo=${periodo}`);
      if (pop?.r === r) uma = x;
    } catch (x) {
      falha = recado(x);
    }
  }
  const horas = $derived.by(() => {
    if (!uma) return [];
    const m = new Map(uma.linha.map((l) => [l.ha, l]));
    return Array.from({ length: uma.pedacos }, (_, k) => m.get(uma!.pedacos - 1 - k) ?? { ha: uma!.pedacos - 1 - k, pedidos: 0, falhas: 0, p95_ms: 0 });
  });
  const pico = $derived(Math.max(1, ...horas.map((h) => h.p95_ms)));
  const muita = $derived(Math.max(1, ...(uma?.faixas ?? [])));
  const doDia = (n: number): string => { const t = Date.now() - n * uma!.passo_s * 1000; return uma!.passo_s > 3600 ? diaCurto(partes(t, FUSO).dia) : `${diaCurto(partes(t, FUSO).dia)}, ${horaDe(t, FUSO).slice(0, 2)}h`; };
</script>

<div class="linha quebra filtros"><Acha nome="Procurar caminho" dica="Parte do caminho" bind:valor={acha} /><Segmento nome="Ordem" opcoes={[{ v: 'pesa', t: 'Mais pesam' }, { v: 'lenta', t: 'Mais lentos' }, { v: 'falha', t: 'Mais falham' }, { v: 'piorou', t: 'Pioraram' }]} valor={ordem} onmuda={(o) => (ordem = o)} /><span class="cresce"></span><Segmento nome="Período" opcoes={PERIODOS} valor={periodo} onmuda={(p) => (periodo = p)} /></div>
{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
{#if !v}{#if !erro}<Osso n={10} alto={40} />{/if}
{:else if !itens.length}<p class="apoio">{acha.trim() ? 'Nenhum caminho com esse nome.' : 'Nenhum pedido neste período.'}</p>
{:else}<Tabela nome="Caminhos do servidor" vez={itens}>
    {#snippet alto()}<th>Caminho</th><th class="larga">Quanto do servidor</th><th class="num larga">Pedidos</th><th class="num">Falhas</th><th class="num larga">Metade em</th><th class="num">95 em 100</th><th class="num larga">99 em 100</th><th class="larga">Contra antes</th>{/snippet}
    {#snippet linhas()}{#each itens.slice(0, 120) as r (r.rota)}{const m = $derived(mudou(r))}<tr class="toca" onclick={naLinha((e) => abre(e, r))}><td class="um"><button class="nome" onclick={(e) => abre(e, r)}>{r.rota}</button></td><td class="larga"><span class="peso"><i style:width="{(PESO.pesa(r) / tudo) * 100}%"></i></span></td><td class="num larga">{milhar(r.pedidos)}</td><td class={['num dois', { ruim: r.falhas }]}>{r.falhas ? `${r.falhas} (${porCento(taxa(r), 1)})` : ''}</td><td class="num larga">{tempoDe(r.p50_ms)}</td><td class={['num tres', { lento: r.p95_ms >= 1600 }]}>{tempoDe(r.p95_ms)}</td><td class="num larga">{tempoDe(r.p99_ms)}</td><td class={['larga', { lento: m !== null && m >= 50 }]}>{m === null ? '' : Math.abs(m) < 10 ? 'Igual' : `${Math.abs(m)}% mais ${m > 0 ? 'lento' : 'rápido'}`}</td></tr>{/each}{/snippet}
  </Tabela>
  <p class="miudo">O tempo é contado em faixas, então é o fim da faixa em que o pedido caiu. Conta todos os pedidos, não uma amostra.</p>{/if}
{#if pop}<Pop titulo={pop.r.rota} sub="{plural(pop.r.pedidos, 'pedido', 'pedidos')}, {pop.r.falhas ? plural(pop.r.falhas, 'falha', 'falhas') : 'nenhuma falha'}, {plural(pop.r.recusados, 'recusado', 'recusados')}" de={pop.de} tipo="gaveta" largura={560} onfecha={() => (pop = null)}>{#snippet children()}
  {#if falha}<p class="erro" role="alert">{falha}</p>{:else if !uma}<Osso n={4} />{:else}<div class="uma">
    <section><h3>Quanto a maioria esperou</h3><div class="horas" role="img" aria-label="Tempo de resposta no período. Pico de {tempoDe(pico)}.">{#each horas as h (h.ha)}<i class={{ falhou: h.falhas, nada: !h.pedidos }} style:height="{h.pedidos ? Math.max(4, (h.p95_ms / pico) * 100) : 2}%" title="{doDia(h.ha)}: {h.pedidos ? `${tempoDe(h.p95_ms)}, ${plural(h.pedidos, 'pedido', 'pedidos')}${h.falhas ? `, ${plural(h.falhas, 'falha', 'falhas')}` : ''}` : 'sem pedido'}"></i>{/each}</div><p class="pe"><span>{doDia(uma.pedacos - 1)}</span><span>agora</span></p></section>
    <section><h3>Como o tempo se espalha</h3><ul class="faixas">{#each uma.faixas as n, i (i)}{#if n || (i && uma.faixas.slice(i).some(Boolean))}<li><span>até {tempoDe(uma.fins[i]!)}</span><span class="barra"><i class={{ lento: uma.fins[i]! > 1600 }} style:width="{(n / muita) * 100}%"></i></span><b>{milhar(n)}</b></li>{/if}{/each}</ul></section>
    <a class="bt" href={lugar('registros', { rota: pop!.r.rota, periodo })}>Ver nos registros</a>
  </div>{/if}
{/snippet}</Pop>{/if}

<style>
  .filtros {
    margin-bottom: 14px;
  }
  .peso {
    display: block;
    width: 110px;
    height: 6px;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
  }
  .peso i {
    display: block;
    height: 100%;
    background: #85878b;
  }
  .ruim {
    color: var(--critico);
    font-weight: 600;
  }
  .lento {
    color: var(--atencao);
    font-weight: 600;
  }
  .miudo {
    margin-top: 12px;
  }
  .uma {
    display: grid;
    justify-items: start;
    gap: 24px;
  }
  .uma section {
    width: 100%;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  .horas {
    display: flex;
    align-items: flex-end;
    gap: 1.5px;
    height: 110px;
    border-bottom: 1px solid var(--linha-forte);
  }
  .horas i {
    flex: 1;
    min-width: 0;
    border-radius: 2px 2px 0 0;
    background: #b9babb;
  }
  .horas .falhou {
    background: var(--critico);
  }
  .horas .nada {
    background: var(--linha);
  }
  .pe {
    display: flex;
    justify-content: space-between;
    padding-top: 4px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .faixas li {
    display: grid;
    grid-template-columns: 84px minmax(0, 1fr) 62px;
    align-items: center;
    gap: 12px;
    min-height: 26px;
  }
  .faixas span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .faixas b {
    font-weight: 600;
    text-align: right;
  }
  .barra i {
    display: block;
    height: 12px;
    border-radius: 0 3px 3px 0;
    background: #85878b;
  }
  .barra .lento {
    background: var(--atencao);
  }
</style>
