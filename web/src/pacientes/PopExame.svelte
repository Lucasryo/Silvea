<script lang="ts">
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import { lista } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Retira from './Retira.svelte';
  import { brasileiro, dizFaixa, dizValor, temFaixa, type Exame, type Ponto, type Serie } from './exames';

  /** Um item de perto: o valor de verdade no eixo, a faixa de cada laudo atrás, e a lista de onde veio cada ponto. */
  interface Props { paciente: Id; serie: Serie; de: Origem; onfecha: () => void; onmudou: () => void }
  const { paciente, serie, de, onfecha, onmudou }: Props = $props();
  let exames = $state.raw<Exame[]>([]);
  let vez = $state<number | null>(null);
  let sai = $state.raw<Exame | null>(null);
  void (async () => {
    // A lista diz de que exame veio cada ponto. Se não vier, o desenho continua de pé.
    let cursor: string | null = null;
    for (let i = 0; i < 4; i++) {
      const r: Lista<Exame> | null = await le<Lista<Exame>>(`/pacientes/${paciente}/exames${cursor ? `?cursor=${cursor}` : ''}`).catch(() => null);
      if (!r) return;
      exames = [...exames, ...r.itens];
      cursor = r.cursor ?? null;
      if (!cursor) return;
    }
  })();
  // Uma unidade do desenho é um pixel da tela: o texto do eixo não encolhe no celular.
  let cabe = $state(620);
  const L = $derived(Math.max(280, cabe));
  const A = 250, E = 50, D = 16, T = 18, P = 30;
  const p = $derived(serie.pontos);
  const comNumero = $derived(p.filter((x) => x.valor !== null));
  const [lo, hi] = $derived.by(() => {
    const v = comNumero.flatMap((x) => [x.valor!, x.faixa_min, x.faixa_max]).filter((x) => x !== null);
    const a = Math.min(...v), b = Math.max(...v), folga = (b - a || Math.abs(b) || 1) * 0.12;
    return [a >= 0 ? Math.max(0, a - folga) : a - folga, b + folga];
  });
  const passo = $derived.by(() => {
    const cru = (hi - lo) / 4, m = 10 ** Math.floor(Math.log10(cru));
    return [1, 2, 5, 10].map((k) => k * m).find((k) => k >= cru)!;
  });
  const linhas = $derived(Array.from({ length: Math.floor(hi / passo) - Math.ceil(lo / passo) + 1 }, (_, i) => +((Math.ceil(lo / passo) + i) * passo).toPrecision(6)));
  const t0 = $derived(Date.parse(p[0]!.feito_em)), t1 = $derived(Date.parse(p[p.length - 1]!.feito_em));
  const x = (d: string): number => (t1 === t0 ? (E + L - D) / 2 : E + 14 + ((Date.parse(d) - t0) / (t1 - t0)) * (L - E - D - 28));
  const y = (v: number): number => T + (1 - (v - lo) / (hi - lo)) * (A - T - P);
  /** Cada ponto leva a faixa do seu laudo até o meio do caminho para o próximo. */
  const faixas = $derived(comNumero.filter(temFaixa).map((q) => {
    const i = comNumero.indexOf(q);
    const a = i ? (x(comNumero[i - 1]!.feito_em) + x(q.feito_em)) / 2 : E, b = i < comNumero.length - 1 ? (x(comNumero[i + 1]!.feito_em) + x(q.feito_em)) / 2 : L - D;
    const topo = q.faixa_max === null ? T : y(q.faixa_max), pe = q.faixa_min === null ? A - P : y(q.faixa_min);
    return { a, l: b - a, topo, h: Math.max(1, pe - topo) };
  }));
  const fora = (q: Ponto): boolean => q.fora === 'acima' || q.fora === 'abaixo';
  function aponta(e: PointerEvent): void {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    const px = ((e.clientX - r.x) / r.width) * L;
    vez = comNumero.reduce((a, _, i) => (Math.abs(x(comNumero[i]!.feito_em) - px) < Math.abs(x(comNumero[a]!.feito_em) - px) ? i : a), 0);
  }
  const q = $derived(vez === null ? null : comNumero[vez]!);
</script>

<Pop titulo={serie.nome} sub={serie.unidade ?? ''} {de} tipo="centro" largura={sai ? 420 : 700} {onfecha}>
  {#snippet children(fecha)}
    {#if sai}
      <p class="nota">Sai o exame inteiro: <b>{sai.nome}</b> de {diaCheio(sai.feito_em)}, com {lista(sai.itens.slice(0, 5).map((i) => i.nome))}{sai.itens.length > 5 ? ` e mais ${sai.itens.length - 5}` : ''}.</p>
      <Retira acao="Retirar o exame" ideias={['É de outra pessoa', 'Valor digitado errado', 'Está repetido']} onvolta={() => (sai = null)} onfaz={async (motivo) => { const e = sai!; const n = await pede<Exame>('POST', `/exames/${e.id}/retirar`, { versao: e.versao, motivo }); onmudou(); avisos.mostra(`${e.nome} saiu da linha do tempo.`, () => void pede('POST', `/exames/${e.id}/voltar`, { versao: n.versao }).then(onmudou, (x: unknown) => avisos.ruim(recado(x)))); fecha(); }} />
    {:else}
      {#if comNumero.length}
        <div class="quadro" bind:clientWidth={cabe}>
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
          <svg viewBox="0 0 {L} {A}" role="img" aria-label="{serie.nome} em {comNumero.length} datas. Os valores estão na tabela abaixo." onpointermove={aponta} onpointerleave={() => (vez = null)}>
            {#each faixas as f, i (i)}<rect class="faixa" x={f.a} y={f.topo} width={f.l} height={f.h} />{/each}
            {#each linhas as v (v)}<line class="grade" x1={E} x2={L - D} y1={y(v)} y2={y(v)} /><text class="eixo" x={E - 9} y={y(v) + 4} text-anchor="end">{brasileiro(v)}</text>{/each}
            {#if q}<line class="fio" x1={x(q.feito_em)} x2={x(q.feito_em)} y1={T} y2={A - P} />{/if}
            <polyline points={comNumero.map((i) => `${x(i.feito_em)},${y(i.valor!)}`).join(' ')} />
            {#each comNumero as i, j (i.exame_id + j)}<circle class={{ fora: fora(i) }} cx={x(i.feito_em)} cy={y(i.valor!)} r={j === vez ? 7 : 5} />{/each}
            {#each [...new Set([comNumero[0]!, comNumero[comNumero.length - 1]!])] as i, j (i.exame_id)}<text class="eixo" x={x(i.feito_em)} y={A - 8} text-anchor={comNumero.length === 1 ? 'middle' : j ? 'end' : 'start'}>{diaCheio(i.feito_em)}</text>{/each}
          </svg>
          {#if q}<p class={['dica', { vira: x(q.feito_em) > L * 0.7 }]} style:left="{(x(q.feito_em) / L) * 100}%" style:top="{(y(q.valor!) / A) * 100}%"><b>{dizValor(q)} {serie.unidade ?? ''}</b>{diaCheio(q.feito_em)}{#if dizFaixa(q)}<small>faixa {dizFaixa(q)}</small>{/if}</p>{/if}
        </div>
      {/if}
      <div class="rola"><table>
        <thead><tr><th>Dia</th><th>Resultado</th><th>Faixa do laudo</th><th>De onde veio</th><th><span class="so-leitor">Retirar</span></th></tr></thead>
        <tbody>{#each [...p].reverse() as i, j (i.exame_id + j)}{const e = $derived(exames.find((k) => k.id === i.exame_id))}
          <tr><td>{diaCheio(i.feito_em)}</td><td><b>{dizValor(i)}</b>{#if fora(i)}<em><Icone nome={i.fora === 'acima' ? 'cima' : 'baixo'} t={13} />{i.fora}</em>{/if}</td><td>{dizFaixa(i) || 'sem faixa'}</td><td>{e ? [e.nome, e.laboratorio].filter(Boolean).join(', ') : ''}</td>
            <td>{#if e && sessao.pode('EditarProntuario')}<button class="bt solto" onclick={() => (sai = e)}>Retirar</button>{/if}</td></tr>{/each}</tbody>
      </table></div>
    {/if}
  {/snippet}
</Pop>

<style>
  .quadro {
    position: relative;
    margin-bottom: 14px;
  }
  svg[role] {
    width: 100%;
    touch-action: pan-y;
  }
  .faixa {
    fill: var(--suave);
  }
  .grade {
    stroke: var(--linha);
  }
  .fio {
    stroke: var(--tinta-3);
  }
  .eixo {
    fill: var(--tinta-2);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  polyline {
    fill: none;
    stroke: var(--cor);
    stroke-width: 2;
    stroke-linejoin: round;
  }
  circle {
    fill: var(--cor);
    stroke: var(--folha, Canvas);
    stroke-width: 2;
    transition: r 180ms var(--curva);
  }
  circle.fora {
    fill: var(--folha, Canvas);
    stroke: var(--atencao);
    stroke-width: 3;
  }
  .dica {
    position: absolute;
    display: grid;
    padding: 9px 13px;
    border-radius: var(--r);
    background: var(--tinta);
    color: var(--folha, Canvas);
    font-size: 12.5px;
    pointer-events: none;
    white-space: nowrap;
    transform: translate(14px, -50%);
  }
  .dica.vira {
    transform: translate(calc(-100% - 14px), -50%);
  }
  .dica b {
    font-size: 14px;
  }
  .rola {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 500;
    text-align: left;
  }
  th,
  td {
    padding: 4px 14px 4px 0;
    border-bottom: 1px solid var(--linha);
  }
  td {
    height: 52px;
  }
  td:last-child {
    padding: 0;
    text-align: right;
  }
  em {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    margin-left: 8px;
    color: var(--atencao);
    font-size: 12.5px;
    font-style: normal;
    font-weight: 600;
  }
  .nota {
    margin-bottom: 14px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  @media (max-width: 560px) {
    td:nth-child(4),
    th:nth-child(4) {
      display: none;
    }
  }
</style>
