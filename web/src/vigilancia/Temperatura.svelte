<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaDaSemana, diaFalado, horaDe, SEMANA, somaDias } from '../nucleo/tempo';
  import { lista, plural, primeiro } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import { type Aparelho, grau, type Leitura, prazo, regua, TIPO, TURNO, type Turno, TURNOS } from './dados';
  import type { Dados } from './dados.svelte';
  import PopAparelho from './PopAparelho.svelte';
  import PopLeitura from './PopLeitura.svelte';
  import VerLeitura from './VerLeitura.svelte';

  /** A folha de cada aparelho: trinta dias contra a faixa, com o turno que ficou sem leitura à vista. */
  const { d, onler }: { d: Dados; onler: (id: Id, de: Origem) => void } = $props();
  const configura = sessao.pode('ConfigurarModulos');
  let qual = $state<Id | null>(null);
  let recuo = $state(0);
  interface Folha { de: Dia; ate: Dia; itens: Leitura[]; faltas: { dia: Dia; turno: Turno }[] }
  let f = $state.raw<Folha | null>(null);
  let erro = $state('');
  type Aberto = { q: 'ver'; l: Leitura; de: Origem } | { q: 'corrige'; l: Leitura; de: Origem } | { q: 'aparelho'; a: Aparelho | null; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const itens = $derived(d.aparelhos?.itens ?? []);
  const a = $derived(itens.find((x) => x.id === qual) ?? itens.find((x) => x.ativo && x.turnos.length) ?? itens[0] ?? null);
  onMount(() => {
    const p = rota.parametros;
    qual = p.get('aparelho');
    if (p.get('novo') && configura) pop = { q: 'aparelho', a: null, de: origemDe(null) };
    if (location.search) rota.vai('/vigilancia/temperatura', true);
  });
  let vez = 0;
  async function busca(id: Id): Promise<void> {
    const v = ++vez;
    try {
      const ate = somaDias(sessao.hoje, -30 * recuo);
      const r = await le<Folha>(`/aparelhos/${id}/leituras?de=${somaDias(ate, -29)}&ate=${ate}`);
      if (v !== vez) return;
      f = r;
      erro = '';
    } catch (e) {
      if (v === vez) erro = recado(e);
    }
  }
  $effect(() => {
    void [d.vez, recuo];
    const id = a?.id;
    if (id) untrack(() => void busca(id));
  });
  const valem = $derived((f?.itens ?? []).filter((l) => !l.corrigida_por));
  const dias = $derived(f ? Array.from({ length: 30 }, (_, i) => somaDias(f!.de, i)) : []);
  const doDia = $derived.by(() => {
    const m = new Map<Dia, { l: Leitura[]; faltas: Turno[] }>();
    for (const x of dias) m.set(x, { l: [], faltas: [] });
    for (const l of valem) m.get(l.dia)?.l.push(l);
    for (const x of f?.faltas ?? []) m.get(x.dia)?.faltas.push(x.turno);
    return m;
  });
  const cheios = $derived([...doDia].filter(([, x]) => x.l.length || x.faltas.length).reverse());
  const escala = $derived.by(() => {
    if (!a?.faixa) return null;
    const v = valem.flatMap((l) => [l.atual, l.minima ?? l.atual, l.maxima ?? l.atual]);
    const longe = v.reduce<number | null>((m, x) => (m === null || Math.abs(x - (a.faixa!.de + a.faixa!.ate) / 2) > Math.abs(m - (a.faixa!.de + a.faixa!.ate) / 2) ? x : m), null);
    return regua(a.faixa, longe);
  });
  const forae = $derived(valem.filter((l) => l.fora).length);
  const resumo = $derived(f && a ? [plural(valem.length, 'leitura', 'leituras'), forae ? `${forae} fora da faixa` : 'nenhuma fora da faixa', f.faltas.length ? plural(f.faltas.length, 'turno sem leitura', 'turnos sem leitura') : 'nenhum turno sem leitura'].join(', ') : '');
  const falta = (dia: Dia): number => Math.round((Date.parse(dia) - Date.parse(sessao.hoje)) / 86_400_000);
  const turnosDe = (x: { l: Leitura[]; faltas: Turno[] }): { t: Turno; l: Leitura | undefined }[] => TURNOS.filter((t) => x.faltas.includes(t) || x.l.some((l) => l.turno === t)).map((t) => ({ t, l: x.l.find((l) => l.turno === t) }));
</script>

{#if !d.aparelhos}<Osso n={6} />
{:else}
  <div class="alto">
    <div class="escolhe" role="radiogroup" aria-label="Aparelho">{#each itens as x (x.id)}<button class="pilula" role="radio" aria-checked={x.id === a?.id} onclick={() => { if (x.id !== a?.id) { qual = x.id; f = null; recuo = 0; } }}>{x.nome}{#if !x.ativo}<small> fora de uso</small>{/if}</button>{/each}</div>
    {#if configura}<button class={['bt', { tinta: !itens.length }]} onclick={(e) => (pop = { q: 'aparelho', a: null, de: origemDe(e) })}>Aparelho novo</button>{/if}
  </div>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => a && busca(a.id)}>Tentar de novo</button></p>{/if}
  {#if a}
    <section class="ficha">
      <div class="cresce">
        <h2>{a.nome}</h2>
        <p class="apoio">{[TIPO[a.tipo] !== a.nome && TIPO[a.tipo], a.onde, a.faixa && `De ${grau(a.faixa.de)} a ${grau(a.faixa.ate)} °C`, a.turnos.length ? `Leitura de ${lista(a.turnos.map((t) => TURNO[t]))}${a.todo_dia ? ', todo dia' : ''}` : 'Sem leitura de turno'].filter(Boolean).join('. ')}</p>
        {#if a.calibrado_ate || a.revisado_ate}<p class="datas">{#each [['Calibração', a.calibrado_ate], ['Revisão', a.revisado_ate]] as const as [n, x] (n)}{#if x}<span class={['etiqueta', { critico: falta(x) < 0, atencao: falta(x) >= 0 && falta(x) <= 30 }]}>{n}: {prazo(falta(x)).toLowerCase()}</span>{/if}{/each}</p>{/if}
      </div>
      {#if configura}<button class="bt" onclick={(e) => (pop = { q: 'aparelho', a, de: origemDe(e) })}>Mudar</button>{/if}
      {#if a.ativo}<button class="bt tinta" onclick={(e) => onler(a.id, origemDe(e))}>Registrar temperatura</button>{/if}
    </section>
    {#if f}
      <div class="mes"><button class="bt so solto" aria-label="Trinta dias antes" onclick={() => recuo++}><Icone nome="esq" /></button><b>{diaCurto(f.de)} a {diaCurto(f.ate)}</b><button class="bt so solto" aria-label="Trinta dias depois" disabled={!recuo} onclick={() => recuo--}><Icone nome="dir" /></button><p class="apoio">{resumo}</p></div>
      {#if escala && a.faixa && cheios.length}
        <div class="grade" role="img" aria-label="Trinta dias contra a faixa: {resumo}">
          <div class="faixa" style:bottom="{escala.x(a.faixa.de)}%" style:height="{escala.x(a.faixa.ate) - escala.x(a.faixa.de)}%"><span>{grau(a.faixa.ate)}</span><span>{grau(a.faixa.de)}</span></div>
          {#each dias as x, i (x)}
            {const v = $derived(doDia.get(x)!)}
            <div class="dia" style:--i={i}>
              {#each v.l as l (l.id)}
                {#if l.minima !== null && l.maxima !== null}<i class="varia" style:bottom="{escala.x(l.minima)}%" style:height="{escala.x(l.maxima) - escala.x(l.minima)}%"></i>{/if}
                <i class={['ponto', { fora: l.fora }]} style:bottom="{escala.x(l.atual)}%"></i>
              {/each}
              {#if v.faltas.length}<i class="sem"></i>{/if}
              {#if diaDaSemana(x) === 1}<small>{diaCurto(x)}</small>{/if}
            </div>
          {/each}
        </div>
        <p class="legenda miudo"><span><i class="ponto"></i>Leitura</span><span><i class="varia"></i>Da mínima à máxima</span><span><i class="sem"></i>Turno sem leitura</span></p>
      {/if}
      {#if cheios.length}
        <ul class="dias">
          {#each cheios as [x, v], k (x)}
            <li class="sobe" style:--i={Math.min(k, 8)}><b class="qual">{x === sessao.hoje || x === somaDias(sessao.hoje, -1) ? alta(diaFalado(x, sessao.hoje)) : `${alta(SEMANA[diaDaSemana(x)]!)}, ${diaCurto(x)}`}</b>
              {#each turnosDe(v) as { t, l } (t)}
                {#if l}<button class={['celula', { fora: l.fora }]} onclick={(e) => (pop = { q: 'ver', l, de: origemDe(e) })}><small>{TURNO[t]}, {horaDe(l.quando, sessao.fuso)}</small><b>{grau(l.atual)} °C</b><small>{l.fora ? 'fora da faixa' : l.corrige ? 'corrigida' : primeiro(l.por.nome)}</small></button>
                {:else}<span class="celula falta"><small>{TURNO[t]}</small><b>{x === sessao.hoje && t === d.aparelhos!.turno ? 'falta ler' : 'sem leitura'}</b></span>{/if}
              {/each}
            </li>
          {/each}
        </ul>
      {:else}<p class="apoio nada">Nenhuma leitura nestes trinta dias.</p>{/if}
    {:else if !erro}<Osso n={6} />{/if}
  {:else}<p class="apoio nada">{configura ? 'Cadastre a geladeira de vacina, a de medicamento, a autoclave. Cada um pede leitura nos turnos que você escolher.' : 'A gerência ainda não cadastrou nenhum aparelho.'}</p>{/if}
{/if}

{#if pop?.q === 'ver'}<VerLeitura l={pop.l} todas={f?.itens ?? []} de={pop.de} onfecha={() => pop?.q === 'ver' && (pop = null)} oncorrige={(l, de) => (pop = { q: 'corrige', l, de })} />
{:else if pop?.q === 'corrige' && a}<PopLeitura fila={[a]} turno={pop.l.turno} corrige={pop.l} de={pop.de} onmudou={(x) => d.troca(x)} onfecha={() => { pop = null; void d.busca(); }} />
{:else if pop?.q === 'aparelho' && d.aparelhos}<PopAparelho a={pop.a} sugestoes={d.aparelhos.sugestoes} de={pop.de} onmudou={(x) => { d.troca(x); qual = x.id; void d.busca(); }} onfecha={() => (pop = null)} />{/if}

<style>
  .alto {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    margin-bottom: 18px;
  }
  .escolhe {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pilula small {
    font-weight: 400;
  }
  .ficha {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--linha);
  }
  .ficha > div {
    flex: 1 1 260px;
  }
  h2 {
    font-size: 17px;
  }
  .datas {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 6px;
  }
  .mes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px;
    margin: 12px 0 10px -8px;
  }
  .mes p {
    margin-left: 10px;
  }
  .grade {
    position: relative;
    display: grid;
    grid-template-columns: repeat(30, minmax(0, 1fr));
    height: 190px;
    margin: 0 0 24px;
    padding-left: 28px;
    border-bottom: 1px solid var(--linha-forte);
  }
  .faixa {
    position: absolute;
    left: 28px;
    right: 0;
    background: var(--bandeja);
    border-block: 1px solid var(--linha-forte);
  }
  .faixa span {
    position: absolute;
    left: -28px;
    width: 22px;
    color: var(--tinta-2);
    font-size: 12px;
    line-height: 1;
    text-align: right;
  }
  .faixa span:first-child {
    top: -6px;
  }
  .faixa span:last-child {
    bottom: -6px;
  }
  .dia {
    position: relative;
  }
  .dia small {
    position: absolute;
    top: calc(100% + 5px);
    left: 50%;
    translate: -50% 0;
    color: var(--tinta-2);
    font-size: 11.5px;
    white-space: nowrap;
  }
  .grade .ponto,
  .grade .varia,
  .grade .sem {
    position: absolute;
    left: 50%;
    animation: surge 300ms calc(var(--i) * 10ms) backwards;
  }
  .ponto {
    width: 8px;
    height: 8px;
    border: 1.5px solid var(--papel);
    border-radius: 50%;
    background: var(--tinta);
    translate: -50% 50%;
  }
  .ponto.fora {
    width: 10px;
    height: 10px;
    background: var(--critico);
  }
  .varia {
    width: 2px;
    background: var(--tinta-3);
    opacity: 0.55;
    translate: -50% 0;
  }
  .sem {
    bottom: 5px;
    width: 8px;
    height: 8px;
    border: 1.5px solid var(--atencao);
    border-radius: 2px;
    background: var(--papel);
    translate: -50% 0;
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-bottom: 16px;
  }
  .legenda span {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .legenda i {
    translate: none;
  }
  .legenda .varia {
    height: 12px;
  }
  .dias li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 6px 0;
    border-bottom: 1px solid var(--linha);
  }
  .qual {
    width: 150px;
    font-weight: 600;
  }
  .celula {
    display: grid;
    width: 134px;
    min-height: 54px;
    padding: 4px 10px;
    border-radius: var(--r-p);
    line-height: 1.3;
  }
  button.celula:hover {
    background: var(--nevoa);
  }
  .celula b {
    font-size: 15px;
    font-weight: 600;
  }
  .celula small {
    color: var(--tinta-2);
    font-size: 12px;
  }
  .celula.fora b,
  .celula.fora small:last-child {
    color: var(--critico);
  }
  .falta b {
    color: var(--atencao);
    font-size: 14px;
  }
  .nada {
    padding: 20px 0;
  }
  @media (max-width: 760px) {
    .alto {
      flex-direction: column;
    }
    .ficha > .tinta {
      flex: 1;
      min-height: 52px;
      font-size: 16px;
    }
    .qual {
      width: 100%;
    }
    .celula {
      flex: 1;
      width: auto;
      padding-inline: 6px;
    }
    .grade {
      height: 160px;
    }
  }
</style>
