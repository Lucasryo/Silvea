<script lang="ts">
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../../nucleo/tempo';
  import type { Dia } from '../../nucleo/tipos';
  import { diferenca, escreve } from '../numero';
  import { pal } from '../palavras.svelte';
  import type { Avaliacao, Ficha, Linha } from '../tipos';
  import { celulas, conta, le as leCelula, daCelula } from './regra';

  /** Todas as medidas no mesmo tempo, uma embaixo da outra. Passar por cima mostra o que era cada uma naquele dia. */
  const { ficha, paciente, vez = 0, onmudou }: { ficha: Ficha; paciente: string; vez?: number; onmudou?: () => void } = $props();
  let l = $state.raw<Linha[] | null>(null);
  let av = $state.raw<Avaliacao[]>([]);
  let erro = $state('');
  let em = $state('');
  async function busca(): Promise<void> {
    try {
      const [a, b] = await Promise.all([le<{ linhas: Linha[] }>(`/pacientes/${paciente}/avaliacoes/linhas?ficha=${ficha.id}`), le<{ itens: Avaliacao[] }>(`/pacientes/${paciente}/avaliacoes?ficha=${ficha.id}`)]);
      l = a.linhas.filter((x) => x.pontos.length);
      av = b.itens;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    void [vez, ficha.id];
    void busca();
  });
  const dia = (q: string): Dia => partes(q, sessao.fuso).dia;
  const quandos = $derived([...new Set((l ?? []).flatMap((s) => s.pontos.map((p) => p.em)))].sort());
  const t = $derived.by(() => { const a = Date.parse(quandos[0] ?? ''), b = Date.parse(quandos.at(-1) ?? ''); return a === b ? [a - 1, b + 1] as const : [a, b] as const; });
  const x = (q: string): number => 3 + ((Date.parse(q) - t[0]) / (t[1] - t[0])) * 94;
  const marcas = $derived.by(() => { const m: string[] = []; for (const q of [...quandos].reverse()) if (!m.length || x(m.at(-1)!) - x(q) > 22) m.push(q); return m.reverse(); });
  const y = (s: Linha, v: number): number => { const vs = s.pontos.map((p) => p.v), a = Math.min(...vs), b = Math.max(...vs); return a === b ? 50 : 82 - ((v - a) / (b - a)) * 64; };
  const noDia = (s: Linha): Linha['pontos'][number] => (em && s.pontos.find((p) => p.em === em)) || s.pontos.at(-1)!;
  function aponta(e: PointerEvent): void {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect(), px = ((e.clientX - r.x) / r.width) * 100;
    em = quandos.reduce((a, b) => (Math.abs(x(b) - px) < Math.abs(x(a) - px) ? b : a), quandos[0]!);
  }
  const casas = (chave: string, id = chave.split('.')[0]!): number => ficha.contas.find((c) => c.id === id)?.casas ?? ficha.partes.flatMap((p) => p.campos).find((c) => c.id === id)?.casas ?? 1;
  // A tabela traz as seis mais novas; as células que ninguém mediu nelas não ocupam linha.
  const col = $derived(av.slice(0, 6));
  const linhas = $derived(celulas(ficha).filter((c) => c.campo.tipo !== 'texto' && col.some((a) => daCelula(a.valores, c) !== null)));
  const contas = $derived(ficha.contas.filter((c) => col.some((a) => a.contas[c.id] !== undefined && a.contas[c.id] !== null)));
  async function tira(a: Avaliacao): Promise<void> {
    try {
      await pede('DELETE', `/avaliacoes/${a.id}`, { versao: a.versao });
      avisos.mostra(`${ficha.nome} de ${diaCheio(dia(a.quando))}: tirada`);
      await busca();
      onmudou?.();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const minha = $derived(av[0]?.pode_mudar ?? false);
  /** Tirar pede um segundo toque, e o botão diz de que dia ela é. */
  let tirando = $state(false);
  let indo = $state(false);
</script>

{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if l?.length}
  <div class="tempo">
    <div class="topo" aria-hidden="true"><span></span><span class="dias">{#each marcas as q (q)}<i style:left="{x(q)}%" class={{ vez: q === em }}>{diaCheio(dia(q)).slice(0, 5)}</i>{/each}</span><span class="qual">{em ? diaCheio(dia(em)) : 'última vez'}</span></div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div onpointerleave={() => (em = '')}>
      {#each l as s, i (s.id)}{const p = $derived(noDia(s))}
        <div class="fila sobe" style:--i={i}>
          <span class="nome">{s.nome}</span>
          <span class="risco" onpointermove={aponta}>
            {#if em}<span class="prumo" style:left="{x(em)}%"></span>{/if}
            <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label="{s.nome}: de {escreve(s.pontos[0]!.v, casas(s.id))} para {escreve(s.pontos.at(-1)!.v, casas(s.id))}"><polyline points={s.pontos.map((q) => `${x(q.em)},${y(s, q.v)}`).join(' ')} /></svg>
            {#each s.pontos as q (q.em)}<i class={{ vez: q === p && em }} style:left="{x(q.em)}%" style:top="{y(s, q.v)}%"></i>{/each}
          </span>
          <span class="quanto"><b>{escreve(p.v, casas(s.id))}<small>{s.unidade ?? ''}</small></b>{#if s.pontos.length > 1}<small>{p === s.pontos[0] ? 'a primeira' : `${diferenca(p.v, s.pontos[0]!.v, casas(s.id)) || 'igual'} desde a primeira`}</small>{/if}</span>
        </div>
      {/each}
    </div>
  </div>
{:else if l && !av.length}<p class="apoio">Nada medido ainda. Depois da segunda vez, cada medida vira uma linha aqui.</p>{/if}
{#if col.length}
  <div class="rola">
    <table class="tabela">
      <caption class="so-leitor">{ficha.nome}, vez a vez</caption>
      <thead><tr><th scope="col">Medida</th>{#each col as a (a.id)}<th scope="col" class="num" title="Por {a.por}">{diaCheio(dia(a.quando)).slice(0, 5)}</th>{/each}</tr></thead>
      <tbody>
        {#each linhas as c (c.k)}<tr><th scope="row">{c.campo.nome}{c.lado ? `, ${c.lado === 'd' ? 'direito' : 'esquerdo'}` : ''}{#if c.campo.unidade}<small>{c.campo.unidade}</small>{/if}</th>{#each col as a (a.id)}<td class="num">{leCelula(c, daCelula(a.valores, c))}</td>{/each}</tr>{/each}
        {#each contas as c (c.id)}<tr class="conta" title="{c.formula}. {c.fonte}"><th scope="row">{c.nome}{#if c.unidade}<small>{c.unidade}</small>{/if}<span>{c.formula}</span></th>{#each col as a (a.id)}<td class="num">{conta(c, a.contas[c.id])}</td>{/each}</tr>{/each}
      </tbody>
    </table>
  </div>
  {#if minha && av[0]}{const a = $derived(av[0])}{const qual = $derived(dia(a.quando) === sessao.hoje ? 'de hoje' : `de ${diaCheio(dia(a.quando))}`)}
    {#if tirando}<div class="linha larga quebra sobe" role="group" aria-label="Tirar a medida {qual}"><b>Tirar a medida {qual}, feita por {a.por}?</b><span class="linha"><button class="bt" onclick={() => (tirando = false)}>Deixar</button><button class="bt critico" disabled={indo} onclick={async () => { indo = true; await tira(a); indo = tirando = false; }}>Tirar</button></span></div>
    {:else}<p class="linha larga quebra"><span class="miudo">{a.atendimento_id ? `A ${qual} ainda pode sair, até ${pal.ato === 'sessão' ? 'a sessão' : 'a consulta'} encerrar.` : `A ${qual} ainda pode sair, até 24 horas depois de guardada.`}</span><button class="bt solto" onclick={() => (tirando = true)}>Tirar a {qual}</button></p>{/if}{/if}
{/if}

<style>
  .tempo {
    margin-bottom: 18px;
  }
  .topo,
  .fila {
    display: grid;
    grid-template-columns: minmax(84px, 20%) minmax(0, 1fr) 132px;
    gap: 14px;
    align-items: center;
  }
  .dias {
    position: relative;
    height: 22px;
    font-size: 12px;
  }
  .dias i {
    position: absolute;
    transform: translateX(-50%);
    font-style: normal;
  }
  .topo,
  small {
    color: var(--tinta-3);
    font-size: 12px;
  }
  .dias i.vez {
    color: var(--tinta);
    font-weight: 600;
  }
  .fila {
    min-height: 60px;
    border-top: 1px solid var(--linha);
  }
  .nome {
    font-weight: 600;
  }
  .risco {
    position: relative;
    height: 56px;
    touch-action: pan-y;
  }
  .risco svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  polyline {
    fill: none;
    stroke: var(--tinta-3);
    stroke-width: 1.5;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  .risco i {
    position: absolute;
    width: 9px;
    height: 9px;
    margin: -4.5px;
    border: 2px solid var(--papel);
    border-radius: 50%;
    background: var(--tinta-2);
    transition: transform 180ms var(--curva);
  }
  .risco i:last-child,
  .risco i.vez {
    background: var(--cor);
    transform: scale(1.35);
  }
  .prumo {
    position: absolute;
    inset: 0 auto;
    width: 1px;
    background: var(--linha-forte);
  }
  .quanto b,
  .quanto > small {
    display: block;
  }
  .quanto b {
    font-size: 16px;
    font-weight: 600;
  }
  .quanto b small,
  tbody th small {
    margin-left: 4px;
    font-weight: 400;
  }
  .tabela tbody th {
    height: 34px;
    background: none;
    color: var(--tinta);
    font-size: 13.5px;
  }
  .tabela td {
    height: 34px;
    white-space: nowrap;
  }
  .tabela td:nth-child(2) {
    font-weight: 600;
  }
  .conta th span {
    display: block;
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 400;
    white-space: normal;
  }
  .conta th {
    padding-block: 5px;
    line-height: 1.3;
  }
  tr:last-child th {
    border-bottom: 0;
  }
  .linha {
    margin-top: 6px;
  }
  @media (max-width: 760px) {
    .topo,
    .fila {
      grid-template-columns: 76px minmax(0, 1fr) 92px;
      gap: 10px;
    }
  }
</style>
