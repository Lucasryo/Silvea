<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { SEMANA, alta, diaCheio, diaCurto, diaDaSemana, diaFalado, diaLongo, horaDe, partes, segunda, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia } from '../nucleo/tipos';
  import { TEM_PAPEL } from '../pecas/novas/papel';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import AltoDoPapel from '../pecas/novas/AltoDoPapel.svelte';
  import Data from '../pecas/novas/Data.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Anotacoes from './Anotacoes.svelte';
  import { apoioDoDia, cabeca, ehNumero, gotas, mancheteDoDia, mostra, type Gota } from './leitura';
  import Partes from './Partes.svelte';
  import PopDia from './PopDia.svelte';
  import type { NumeroDoDia, Rdo, Tabela } from './tipos';

  /** O RDO: um dia inteiro numa folha, e a folha da tela é a que sai da impressora. O que muda depois de fechado aparece no próprio número. */
  const pedido = $derived(rota.parametros.get('dia') ?? '');
  const dia = $derived<Dia>(/^\d{4}-\d\d-\d\d$/.test(pedido) && pedido <= sessao.hoje ? pedido : sessao.hoje);
  const vai = (d: Dia): void => rota.vai(d === sessao.hoje ? '/relatorios/dia' : `/relatorios/dia?dia=${d}`, true);
  const f = new Fonte(() => le<Rdo>(`/rdo?dia=${dia}`));
  $effect(() => {
    void dia;
    untrack(() => void f.busca());
  });
  onMount(() => vigia(['caixa', 'producao', 'opiniao', 'orcamento'], f.busca));
  const r = $derived(f.dado);
  const sem = $derived(segunda(dia));
  const semana = $derived(Array.from({ length: 7 }, (_, i) => somaDias(sem, i)));
  const g = $derived(r && gotas(r));
  const NOMES: Record<Gota, [string, string]> = { atendido: ['atendido', 'atendidos'], espera: ['pela frente', 'pela frente'], faltou: ['faltou', 'faltaram'], cancelado: ['cancelou', 'cancelaram'] };
  const ORDEM: Gota[] = ['atendido', 'espera', 'faltou', 'cancelado'];
  const desenho = $derived(g ? ORDEM.flatMap((k) => Array.from({ length: g[k] }, () => k)) : []);
  const grupos = $derived(r ? [...new Set(r.numeros.map((n) => n.grupo))].map((x) => ({ x, v: r.numeros.filter((n) => n.grupo === x) })) : []);
  const era = (n: NumeroDoDia) => r?.mudou.find((m) => m.chave === n.chave);
  let papel = $state.raw<Origem | null>(null);
  let pop = $state.raw<{ n: NumeroDoDia; de: Origem } | null>(null);
  const NOME_TABELA: Record<string, string> = { atendimentos: 'Agenda de cada profissional', recebido: 'Recebido por forma', producao: 'Produção' };
  const folhas = $derived<[string, Tabela][]>(r ? Object.entries(r.tabelas).filter((x): x is [string, Tabela] => Boolean(x[1]?.linhas.length)) : []);
  const LADOS = [['Agenda', 'Pacientes'], ['Dinheiro', 'Produção']];
  const fechou = $derived(r?.fechado_em ? partes(r.fechado_em, sessao.fuso) : null);
</script>

{#snippet detalhe(t: Tabela)}
  <div class="rola"><table class="det"><thead><tr>{#each t.colunas as c (c.nome)}<th scope="col" class={{ dir: ehNumero(c) }}>{cabeca(c)}</th>{/each}</tr></thead>
    <tbody>{#each t.linhas as l, i (i)}<tr>{#each t.colunas as c, n (c.nome)}<td class={{ dir: ehNumero(c) }}>{mostra(c.tipo, l[n] ?? null)}</td>{/each}</tr>{/each}
      {#if t.total && t.linhas.length > 1}<tr class="soma">{#each t.colunas as c, n (c.nome)}<td class={{ dir: ehNumero(c) }}>{mostra(c.tipo, t.total[n] ?? null)}</td>{/each}</tr>{/if}</tbody></table></div>
{/snippet}

<Faixa>
  <Partes />
  <span class="cresce"></span>
  <div class="linha dias">
    <button class="bt so" aria-label="Dia anterior" onclick={() => vai(somaDias(dia, -1))}><Icone nome="esq" t={16} /></button>
    <Data nome="Dia da folha" curto valor={dia} max={sessao.hoje} onmuda={vai} />
    <button class="bt so" aria-label="Dia seguinte" disabled={dia >= sessao.hoje} onclick={() => vai(somaDias(dia, 1))}><Icone nome="dir" t={16} /></button>
  </div>
  <button class="bt tinta" disabled={!r} onclick={(e) => (TEM_PAPEL ? (papel = origemDe(e)) : print())}><Icone nome="papel" t={17} />Imprimir<span class="longo">para assinar</span></button>
</Faixa>

<div class="pagina">
  {#if r && g}
    <div class={['mesa', { indo: f.indo }]}>
      <article class="folha" aria-label="Relatório diário de operações">
        <AltoDoPapel titulo="Relatório diário de operações" sub="{alta(diaLongo(r.dia))} de {r.dia.slice(0, 4)}" />
        <p class="manchete"><strong>{mancheteDoDia(r)}</strong> {apoioDoDia(r)}</p>
        <div class="duas">
          {#each LADOS as lado (lado[0])}
            {const meus = $derived(grupos.filter((k) => lado.includes(k.x)))}
            {#if meus.length}
              <table class="n">
                <thead><tr><th scope="col"><span class="so-leitor">Número</span></th><th scope="col">Dia</th><th scope="col">Mês</th></tr></thead>
                {#each meus as { x, v } (x)}
                  <tbody>
                    <tr class="gr"><th colspan="3" scope="rowgroup">{x}</th></tr>
                    {#each v as n (n.chave)}
                      {const e = $derived(era(n))}
                      <tr class={['toca', { quieto: !n.dia, mudou: e }]} onclick={naLinha((ev) => (pop = { n, de: origemDe(ev) }))}>
                        <th scope="row"><button onclick={(ev) => (pop = { n, de: origemDe(ev) })}>{n.nome}</button></th>
                        <td>{#if e}<s><span class="so-leitor">Era </span>{mostra(e.tipo, e.era)}</s>{/if}{mostra(n.tipo, n.dia) || 'sem dado'}</td>
                        <td>{mostra(n.tipo, n.acumulado) || 'sem dado'}</td>
                      </tr>
                    {/each}
                  </tbody>
                {/each}
              </table>
            {/if}
          {/each}
        </div>
        {#each folhas as [k, t] (k)}<h3>{NOME_TABELA[k]}</h3>{@render detalhe(t)}{/each}
        {#if r.mudou.length}
          <h3>Mudou depois de fechado</h3>
          <ul class="depois">{#each r.mudou as m (m.chave)}<li>{m.nome}: era {mostra(m.tipo, m.era) || 'vazio'}, agora {mostra(m.tipo, m.agora) || 'vazio'}.</li>{/each}{#each r.por_quem as h (h.quando + (h.alvo_id ?? ''))}<li>{h.quem ?? 'Sistema'}, {diaCurto(partes(h.quando, sessao.fuso).dia)} às {horaDe(h.quando, sessao.fuso)}{h.motivo ? `: ${h.motivo}` : ''}.</li>{/each}</ul>
        {/if}
        <Anotacoes dia={r.dia} itens={r.anotacoes} onmudou={(a) => f.dado && (f.dado = { ...f.dado, anotacoes: a })} />
        <div class="assina"><span>Responsável pelo dia</span><span>Conferido por</span></div>
        <footer>{r.fechado_em ? `Fechado em ${diaCheio(partes(r.fechado_em, sessao.fuso).dia)} às ${horaDe(r.fechado_em, sessao.fuso)}.` : r.dia === r.hoje ? 'O dia ainda corre: números de agora.' : 'Este dia não tem foto de fechamento: números de agora.'}{' '}<span class="so-papel">Impresso por {sessao.eu?.usuario.nome} em {diaCheio(sessao.hoje)}.</span></footer>
      </article>

      <aside class="sem-papel">
        <nav class="semana" aria-label="Dias da semana">{#each semana as d (d)}<button aria-current={d === dia ? 'date' : undefined} class={{ hoje: d === sessao.hoje }} disabled={d > sessao.hoje} aria-label={diaLongo(d)} onclick={() => vai(d)}><small>{SEMANA[diaDaSemana(d)]!.slice(0, 3)}</small>{Number(d.slice(8))}</button>{/each}</nav>
        {#if desenho.length && desenho.length <= 140}
          <section class="bandeja">
            <header><h2>Quem estava marcado</h2></header>
            <div class="miolo">
              <div class={['gotas', { muitas: desenho.length > 40 }]} role="img" aria-label={ORDEM.filter((k) => g[k]).map((k) => `${g[k]} ${NOMES[k][g[k] === 1 ? 0 : 1]}`).join(', ')}>{#each desenho as k, n (n)}<i class={k} style:--i={Math.min(n, 40)}></i>{/each}</div>
              <ul class="leg">{#each ORDEM.filter((k) => g[k]) as k (k)}<li><i class={k} aria-hidden="true"></i>{g[k]} {NOMES[k][g[k] === 1 ? 0 : 1]}</li>{/each}</ul>
            </div>
          </section>
        {/if}
        <section class="bandeja">
          <header><h2>Antes de assinar</h2></header>
          <ul class="miolo conf">
            <li class={r.fechado_em ? 'ok' : 'falta'}><Icone nome={r.fechado_em ? 'certo' : 'relogio'} t={17} /><span>{#if fechou && r.fechado_em}<b>Dia fechado</b><small>{alta(diaFalado(fechou.dia, sessao.hoje))} às {horaDe(r.fechado_em, sessao.fuso)}</small>{:else if r.dia === r.hoje}<b>O dia ainda corre</b><small>Fecha sozinho de madrugada</small>{:else}<b>Sem foto de fechamento</b><small>Os números são os de agora</small>{/if}</span></li>
            {#if g.espera}<li class="falta"><Icone nome="alerta" t={17} /><span><b>{plural(g.espera, 'horário sem desfecho', 'horários sem desfecho')}</b><small>{r.dia === r.hoje ? 'Ainda podem chegar.' : 'Diga se veio ou faltou.'}{' '}{#if sessao.pode('VerAgenda')} <a href="/agenda?dia={r.dia}" {@attach liga}>Abrir a agenda</a>{/if}</small></span></li>{/if}
            {#if r.mudou.length}
              {const n = $derived(r.numeros.find((x) => x.chave === r.mudou[0]!.chave))}
              <li class="falta"><Icone nome="historia" t={17} /><span><b>{plural(r.mudou.length, 'número mudou', 'números mudaram')} depois de fechado</b><small>{r.mudou[0]!.nome} era {mostra(r.mudou[0]!.tipo, r.mudou[0]!.era)}.{r.por_quem[0]?.quem ? ` ${r.por_quem[0].quem} mexeu.` : ''} <button class="link dedo" onclick={(ev) => n && (pop = { n, de: origemDe(ev) })}>Ver quem e por quê</button></small></span></li>
            {:else if r.fechado_em}<li class="ok"><Icone nome="certo" t={17} /><span><b>Nada mudou depois</b></span></li>{/if}
            <li class={r.anotacoes.length ? 'ok' : ''}><Icone nome={r.anotacoes.length ? 'certo' : 'nota'} t={17} /><span><b>{r.anotacoes.length ? plural(r.anotacoes.length, 'ocorrência anotada', 'ocorrências anotadas') : 'Nenhuma ocorrência anotada'}</b><small><button class="link dedo" onclick={() => document.getElementById('anota')?.focus()}>Anotar na folha</button></small></span></li>
          </ul>
        </section>
      </aside>
    </div>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={10} />{/if}
</div>

{#if pop && r}{#key pop}<!-- svelte-ignore state_referenced_locally -->{const p = pop}<PopDia {r} n={p.n} de={p.de} onfecha={() => pop === p && (pop = null)} />{/key}{/if}
{#if papel}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Folha do dia" sub={diaCheio(dia)} folhas={[{ nome: 'Folha do dia', caminho: `/rdo/${dia}/papel` }]} de={papel!} onfecha={() => (papel = null)} />{/await}{/if}

<style>
  .dias {
    gap: 4px;
  }
  .dias :disabled {
    color: var(--tinta-3);
    box-shadow: none;
    opacity: 0.6;
  }
  .longo {
    margin-left: -3px;
  }
  .mesa {
    display: grid;
    grid-template-columns: minmax(0, 860px) minmax(260px, 320px);
    justify-content: center;
    gap: 24px;
    align-items: start;
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
  .folha {
    container-type: inline-size;
    padding: 32px 36px 28px;
    border: 1px solid var(--linha);
    border-radius: var(--r-p);
    background: #fff;
    box-shadow: var(--sombra);
    font-size: 13.5px;
  }
  .manchete {
    margin: 14px 0 6px;
    color: var(--tinta-2);
  }
  .manchete strong {
    color: var(--tinta);
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .manchete strong::after {
    content: '.';
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  .duas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(330px, 1fr));
    gap: 0 36px;
    align-items: start;
  }
  th,
  td {
    padding: 5px 0 5px 12px;
    border-bottom: 1px solid var(--linha);
    font-weight: 400;
    text-align: left;
  }
  th:first-child,
  td:first-child {
    padding-left: 0;
  }
  thead th {
    color: var(--tinta-2);
    font-size: 12px;
  }
  .n td,
  .n thead th:not(:first-child),
  .dir {
    text-align: right;
    white-space: nowrap;
  }
  .n thead th,
  .det thead th {
    border-color: var(--linha-forte);
  }
  .gr th {
    padding-top: 14px;
    border-color: var(--linha-forte);
    font-weight: 650;
  }
  tbody:nth-of-type(1) .gr th {
    padding-top: 6px;
  }
  .toca {
    position: relative;
    cursor: pointer;
    transition: background-color 120ms;
  }
  .toca:hover {
    background: var(--nevoa);
  }
  .toca th {
    height: var(--alvo);
  }
  .toca button {
    text-align: left;
  }
  .toca button::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .toca button:focus-visible {
    outline: 0;
  }
  .toca button:focus-visible::after {
    border-radius: 4px;
    outline: 2px solid var(--cor);
  }
  .n td:nth-child(2) {
    font-weight: 600;
  }
  .n td:nth-child(3) {
    width: 104px;
    color: var(--tinta-2);
  }
  .quieto td:nth-child(2) {
    color: var(--tinta-3);
    font-weight: 400;
  }
  s {
    display: block;
    font-size: 0.92em;
    color: var(--atencao);
    font-weight: 500;
  }
  .folha :global(h3) {
    margin: 20px 0 2px;
    font-size: 13.5px;
    font-weight: 650;
  }
  .rola {
    position: relative;
  }
  .det th:not(:first-child),
  .det td:not(:first-child) {
    padding-left: 9px;
  }
  .det {
    font-size: 13px;
  }
  .det thead th {
    font-size: 12px;
    line-height: 1.25;
    vertical-align: bottom;
    white-space: normal;
  }
  .det td {
    white-space: nowrap;
  }
  .soma td {
    border-top: 1px solid var(--linha-forte);
    border-bottom: 0;
    font-weight: 600;
  }
  .depois {
    display: grid;
    gap: 2px;
  }
  .assina {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 40px;
    margin-top: 64px;
  }
  .assina span {
    padding-top: 5px;
    border-top: 1px solid var(--tinta);
    font-size: 12.5px;
    text-align: center;
  }
  .folha footer {
    margin-top: 16px;
    color: var(--tinta-2);
    font-size: 12px;
  }
  .so-papel {
    display: none;
  }
  aside {
    display: grid;
    gap: 14px;
    position: sticky;
    top: 16px;
  }
  .semana {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
  }
  .semana button {
    display: grid;
    justify-items: center;
    min-height: 44px;
    padding: 4px 0;
    border-radius: var(--r);
    font-size: 14px;
    font-weight: 600;
    line-height: 1.25;
  }
  .semana small {
    color: var(--tinta-2);
    font-size: 11.5px;
    font-weight: 500;
  }
  .semana button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .semana button:disabled,
  .semana button:disabled small {
    color: #9aa39e;
  }
  .semana .hoje {
    position: relative;
  }
  .semana .hoje::after {
    content: '';
    position: absolute;
    bottom: 1px;
    width: 18px;
    height: 2px;
    border-radius: 2px;
    background: var(--ambar);
  }
  .semana [aria-current],
  .semana [aria-current]:hover,
  .semana [aria-current] small {
    background: var(--suave);
    color: var(--link);
  }
  .gotas {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    margin: 4px 2px 12px;
  }
  .gotas i,
  .leg i {
    width: 17px;
    height: 17px;
    border-radius: 50% 4px 50% 50%;
    border: 2px solid var(--cor);
    transform: rotate(-45deg);
    animation: pinga 460ms var(--curva) calc(var(--i, 0) * 14ms) backwards;
  }
  .muitas {
    gap: 5px;
  }
  .muitas i {
    width: 13px;
    height: 13px;
  }
  i.atendido {
    background: var(--cor);
  }
  i.espera {
    background: var(--suave);
  }
  i.faltou {
    border-color: var(--atencao);
    background: linear-gradient(90deg, transparent 42%, var(--atencao) 42% 58%, transparent 58%);
  }
  i.cancelado {
    border: 2px dashed var(--tinta-3);
  }
  @keyframes pinga {
    from {
      opacity: 0;
      transform: translateY(-14px) rotate(-45deg) scale(0.4);
    }
  }
  .leg {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    font-size: 13px;
  }
  .leg li {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .leg i {
    width: 12px;
    height: 12px;
    animation: none;
  }
  .conf {
    display: grid;
    gap: 12px;
  }
  .conf li {
    display: flex;
    gap: 10px;
    color: var(--tinta-3);
  }
  .conf li :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .conf .ok {
    color: var(--feito);
  }
  .conf .falta {
    color: var(--atencao);
  }
  .conf span {
    color: var(--tinta);
  }
  .conf b,
  .conf small {
    display: block;
  }
  .conf b {
    font-weight: 600;
  }
  .conf small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .conf a,
  .conf .link {
    color: var(--link);
    font: inherit;
    font-weight: 600;
  }
  .conf a:hover {
    text-decoration: underline;
  }
  @media (max-width: 1100px) {
    .mesa {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
      order: -1;
      grid-template-columns: 1fr 1fr;
    }
    .semana {
      grid-column: 1 / -1;
    }
  }
  @media (max-width: 760px) {
    .longo {
      display: none;
    }
    aside {
      grid-template-columns: minmax(0, 1fr);
    }
    .folha {
      padding: 20px 16px;
    }
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
    .n th,
    .n td {
      padding-block: 9px;
    }
    .n td:nth-child(3) {
      width: 88px;
    }
    .assina {
      gap: 20px;
    }
  }
  @page rdo {
    size: A4;
    margin: 12mm 14mm;
  }
  @media print {
    .pagina,
    .mesa {
      display: block;
      padding: 0;
      page: rdo;
    }
    .folha {
      container-type: normal;
      padding: 0;
      border: 0;
      box-shadow: none;
      font-size: 8.5pt;
      line-height: 1.25;
    }
    .duas {
      grid-template-columns: 1fr 1fr;
      gap: 0 20pt;
    }
    .manchete {
      margin: 7pt 0 2pt;
    }
    .manchete strong {
      font-size: 11pt;
    }
    th,
    td {
      padding: 2pt 0 2pt 6pt;
      border-bottom: 0.5pt solid var(--linha-forte);
    }
    .det {
      font-size: 8.5pt;
    }
    .det :is(th, td):not(:first-child) {
      padding-left: 6pt;
    }
    thead th,
    .det thead th {
      font-size: 7.5pt;
    }
    .gr th {
      padding-top: 6pt;
    }
    .n td:nth-child(3) {
      width: 60pt;
    }
    .quieto td:nth-child(2) {
      color: inherit;
    }
    .rola {
      overflow: visible;
    }
    .folha :global(h3) {
      margin: 8pt 0 1pt;
      font-size: 9pt;
      break-after: avoid;
    }
    tr,
    .assina {
      break-inside: avoid;
    }
    .assina {
      margin-top: 34pt;
    }
    .assina span {
      font-size: 8pt;
    }
    .folha footer {
      margin-top: 8pt;
      font-size: 7.5pt;
      break-before: avoid;
    }
    .so-papel {
      display: inline;
    }
  }
</style>
