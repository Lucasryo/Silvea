<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { SEMANA, alta, diaCheio, diaCurto, diaDaSemana, diaFalado, diaLongo, horaDe, partes, segunda, somaDias } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Vazio from '../pecas/Vazio.svelte';
  import Anotacoes from './Anotacoes.svelte';
  import { apoioDoDia, cabeca, ehNumero, gotas, mancheteDoDia, mostra, type Gota } from './leitura';
  import PopDia from './PopDia.svelte';
  import type { NumeroDoDia, Rdo, Tabela } from './tipos';

  /** O RDO: um dia inteiro numa folha. Fecha sozinho de madrugada, e o que muda depois aparece no próprio número. */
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
  /** Os grandes ficam no alto do cartão; o resto vem em linha, e o que é zero fica quieto. */
  const GRANDES = ['ocupacao', 'recebido', 'saiu', 'produzido', 'novos', 'nps'];
  const formas = $derived(r?.tabelas.recebido?.linhas.map((l) => ({ nome: String(l[0]), v: Number(l[2] ?? 0) })) ?? []);
  const maiorForma = $derived(Math.max(1, ...formas.map((x) => x.v)));
  const era = (n: NumeroDoDia) => r?.mudou.find((m) => m.chave === n.chave);
  let pop = $state.raw<{ n: NumeroDoDia; de: Origem } | null>(null);
  const NOME_TABELA: Record<string, string> = { atendimentos: 'Agenda de cada profissional', recebido: 'Recebido por forma', producao: 'Produção' };
  const folhas = $derived<[string, Tabela][]>(r ? Object.entries(r.tabelas).filter((x): x is [string, Tabela] => Boolean(x[1]?.linhas.length)) : []);
  const fechou = $derived(r?.fechado_em ? partes(r.fechado_em, sessao.fuso) : null);
</script>

{#snippet numero(n: NumeroDoDia, grande: boolean)}
  {const e = $derived(era(n))}
  <button class={['num', { grande, quieto: !n.dia }]} onclick={(ev) => (pop = { n, de: origemDe(ev) })}>
    <span class="nome">{n.nome}</span>
    <span class="v">{#if e}<s><span class="so-leitor">Era </span>{mostra(e.tipo, e.era)}</s>{/if}{mostra(n.tipo, n.dia) || 'sem dado'}</span>
    <span class="mes">{mostra(n.tipo, n.acumulado) || ''}{grande && n.acumulado !== null ? ' no mês' : ''}</span>
  </button>
{/snippet}

<header class="linha larga quebra sem-papel">
  <div class="cresce titulo">
    <h1>{r ? mancheteDoDia(r) : 'O dia'}</h1>
    <p class="apoio">{alta(diaFalado(dia, sessao.hoje))}{dia === sessao.hoje || dia === somaDias(sessao.hoje, -1) ? `, ${diaLongo(dia).split(', ')[1]}` : ''}. {r ? apoioDoDia(r) : ''}</p>
  </div>
  <button class="bt" disabled={!r} onclick={() => print()}><Icone nome="papel" t={18} />Imprimir a folha</button>
</header>

<nav class="semana linha sem-papel" aria-label="Escolher o dia">
  <button class="bt so solto" aria-label="Semana anterior" onclick={() => vai(somaDias(dia, -7))}><Icone nome="esq" t={18} /></button>
  {#each semana as d (d)}<button class="d" aria-current={d === dia ? 'date' : undefined} disabled={d > sessao.hoje} aria-label={diaLongo(d)} onclick={() => vai(d)}><small>{d === sessao.hoje ? 'hoje' : SEMANA[diaDaSemana(d)]!.slice(0, 3)}</small>{Number(d.slice(8))}</button>{/each}
  <button class="bt so solto" aria-label="Semana seguinte" disabled={somaDias(sem, 7) > sessao.hoje} onclick={() => vai(somaDias(dia, 7) > sessao.hoje ? sessao.hoje : somaDias(dia, 7))}><Icone nome="dir" t={18} /></button>
  <label class="qual"><span class="so-leitor">Ir para um dia</span><input class="entrada" type="date" max={sessao.hoje} value={dia} onchange={(e) => e.currentTarget.value && vai(e.currentTarget.value)} /></label>
</nav>

{#if r && g}
  <div class={['tudo sem-papel', { indo: f.indo }]}>
    {#if r.mudou.length}
      {const n = $derived(r.numeros.find((x) => x.chave === r.mudou[0]!.chave))}
      <button class="mudou linha sobe" onclick={(ev) => n && (pop = { n, de: origemDe(ev) })}><Icone nome="historia" /><span class="cresce"><b>Mudou depois de fechado</b> {r.mudou.map((m) => `${m.nome} era ${mostra(m.tipo, m.era)}`).join(', ')}.{r.por_quem[0]?.quem ? ` ${r.por_quem[0].quem} mexeu.` : ''}</span><span class="ver">Ver quem e por quê</span></button>
    {/if}
    <div class="grade">
      {#each grupos as { x, v }, i (x)}
        <section class={['cartao sobe', x === 'Agenda' ? 'larga2' : '']} style:--i={i}>
          <h2>{x}</h2>
          {#if x === 'Agenda' && desenho.length && desenho.length <= 140}
            <div class={['gotas', { muitas: desenho.length > 60 }]} role="img" aria-label={ORDEM.filter((k) => g[k]).map((k) => `${g[k]} ${NOMES[k][g[k] === 1 ? 0 : 1]}`).join(', ')}>{#each desenho as k, n (n)}<i class={k} style:--i={Math.min(n, 40)}></i>{/each}</div>
            <ul class="leg">{#each ORDEM.filter((k) => g[k]) as k (k)}<li><i class={k} aria-hidden="true"></i>{g[k]} {NOMES[k][g[k] === 1 ? 0 : 1]}</li>{/each}</ul>
          {/if}
          <div class="grandes">{#each v.filter((n) => GRANDES.includes(n.chave)) as n (n.chave)}{@render numero(n, true)}{/each}</div>
          {#if x === 'Dinheiro' && formas.length}<ul class="formas">{#each formas as k (k.nome)}<li><span class="linha larga"><span>{k.nome}</span><b>{reais(k.v)}</b></span><Tubo p={k.v / maiorForma} alto={8} /></li>{/each}</ul>{/if}
          <div class="linhas"><span class="cab" aria-hidden="true"><small>no dia</small><small>no mês</small></span>{#each v.filter((n) => !GRANDES.includes(n.chave)) as n (n.chave)}{@render numero(n, false)}{/each}</div>
        </section>
      {/each}
      <section class="cartao sobe notas" style:--i={4}><Anotacoes dia={r.dia} itens={r.anotacoes} onmudou={(a) => f.dado && (f.dado = { ...f.dado, anotacoes: a })} /></section>
    </div>
    <p class="miudo">{#if fechou && r.fechado_em}Fechado sozinho {diaFalado(fechou.dia, sessao.hoje)} às {horaDe(r.fechado_em, sessao.fuso)}. O que mudar depois aparece riscado no próprio número.{:else if r.dia === r.hoje}O dia ainda corre. Ele fecha sozinho de madrugada.{:else}Este dia não tem foto de fechamento: os números são os de agora.{/if}</p>
  </div>

  <article class="folha">
    <header><strong>{sessao.clinica?.nome}</strong><span>Relatório diário de operações</span><b>{alta(diaLongo(r.dia))} de {r.dia.slice(0, 4)}</b></header>
    <p>{mancheteDoDia(r)}. {apoioDoDia(r)}</p>
    <div class="duas">{#each [['Agenda', 'Pacientes'], ['Dinheiro', 'Produção']] as lado (lado[0])}<table class="n"><thead><tr><th></th><th>No dia</th><th>No mês</th></tr></thead>
      {#each grupos.filter((k) => lado.includes(k.x)) as { x, v } (x)}<tbody><tr class="gr"><th colspan="3">{x}</th></tr>{#each v as n (n.chave)}{const e = $derived(era(n))}<tr><th>{n.nome}</th><td>{mostra(n.tipo, n.dia) || 'sem dado'}{#if e}<br /><small>era {mostra(e.tipo, e.era)}</small>{/if}</td><td>{mostra(n.tipo, n.acumulado) || 'sem dado'}</td></tr>{/each}</tbody>{/each}
    </table>{/each}</div>
    {#each folhas as [k, t] (k)}
      <h3>{NOME_TABELA[k]}</h3>
      <table><thead><tr>{#each t.colunas as c (c.nome)}<th class={{ dir: ehNumero(c) }}>{cabeca(c)}</th>{/each}</tr></thead>
        <tbody>{#each t.linhas as l, i (i)}<tr>{#each t.colunas as c, n (c.nome)}<td class={{ dir: ehNumero(c) }}>{mostra(c.tipo, l[n] ?? null)}</td>{/each}</tr>{/each}
          {#if t.total && t.linhas.length > 1}<tr class="so">{#each t.colunas as c, n (c.nome)}<td class={{ dir: ehNumero(c) }}>{mostra(c.tipo, t.total[n] ?? null)}</td>{/each}</tr>{/if}</tbody></table>
    {/each}
    {#if r.mudou.length}<h3>Mudou depois de fechado</h3><ul>{#each r.mudou as m (m.chave)}<li>{m.nome}: era {mostra(m.tipo, m.era) || 'vazio'}, agora {mostra(m.tipo, m.agora) || 'vazio'}.</li>{/each}{#each r.por_quem as h (h.quando + (h.alvo_id ?? ''))}<li>{h.quem ?? 'Sistema'}, {diaCurto(partes(h.quando, sessao.fuso).dia)} às {horaDe(h.quando, sessao.fuso)}{h.motivo ? `: ${h.motivo}` : ''}.</li>{/each}</ul>{/if}
    <h3>Ocorrências</h3>
    {#if r.anotacoes.length}<ul>{#each r.anotacoes as a (a.id)}<li>{a.texto} ({a.de}, {horaDe(a.criado_em, sessao.fuso)})</li>{/each}</ul>{:else}<p>Nenhuma anotada.</p>{/if}
    <div class="assina"><span>Responsável pelo dia</span><span>Conferido por</span></div>
    <footer>{r.fechado_em ? `Fechado em ${diaCheio(partes(r.fechado_em, sessao.fuso).dia)} às ${horaDe(r.fechado_em, sessao.fuso)}.` : 'Dia ainda não fechado.'} Impresso por {sessao.eu?.usuario.nome} em {diaCheio(sessao.hoje)}.</footer>
  </article>
{:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>{/if}

{#if pop && r}{#key pop}<!-- svelte-ignore state_referenced_locally -->{const p = pop}<PopDia {r} n={p.n} de={p.de} onfecha={() => pop === p && (pop = null)} />{/key}{/if}

<style>
  .titulo {
    min-width: min(360px, 100%);
  }
  h1 + p {
    margin-top: 6px;
    font-size: 14px;
  }
  .semana {
    gap: 6px;
    margin-top: -4px;
  }
  .d {
    display: grid;
    justify-items: center;
    flex: 0 1 64px;
    min-width: 0;
    padding: 7px 0;
    border-radius: var(--r);
    font-size: 15px;
    font-weight: 600;
    line-height: 1.25;
    transition: background-color 180ms;
  }
  .d small {
    font-size: 11.5px;
    font-weight: 500;
    color: var(--tinta-2);
  }
  .d:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .d:disabled,
  .d:disabled small {
    color: #9aa39e;
  }
  .d[aria-current],
  .d[aria-current]:hover,
  .d[aria-current] small {
    background: var(--suave);
    color: var(--link);
  }
  .qual {
    margin-left: auto;
  }
  .qual .entrada {
    min-height: var(--alvo);
    font-size: 14px;
  }
  .tudo {
    display: grid;
    gap: 16px;
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
  .mudou {
    width: 100%;
    padding: 12px 16px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
    color: #6b3a00;
  }
  .ver {
    font-weight: 600;
    white-space: nowrap;
  }
  .mudou:hover .ver {
    text-decoration: underline;
  }
  b {
    font-weight: 600;
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  section {
    padding: 18px 20px;
  }
  .larga2 {
    grid-row: span 2;
  }
  h2 {
    font-size: 15px;
  }
  .gotas {
    display: flex;
    flex-wrap: wrap;
    gap: 9px;
    margin: 18px 4px 14px;
  }
  .gotas i,
  .leg i {
    width: 22px;
    height: 22px;
    border-radius: 50% 4px 50% 50%;
    border: 2px solid var(--cor);
    transform: rotate(-45deg);
    animation: pinga 460ms var(--curva) calc(var(--i, 0) * 14ms) backwards;
  }
  .muitas {
    gap: 6px;
  }
  .muitas i {
    width: 15px;
    height: 15px;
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
    gap: 6px 16px;
    margin-bottom: 8px;
    font-size: 13px;
  }
  .leg li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .leg i {
    width: 13px;
    height: 13px;
    animation: none;
  }
  .grandes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: end;
    margin: 6px -10px 0;
  }
  .num {
    border-radius: var(--r);
    transition: background-color 180ms;
  }
  .num:hover {
    background: var(--nevoa);
  }
  .grande {
    display: grid;
    gap: 1px;
    padding: 8px 10px;
  }
  .grande .nome,
  .mes {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .grande .v {
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.03em;
    white-space: nowrap;
  }
  .grande s {
    display: block;
    margin-bottom: -4px;
  }
  .linhas s {
    margin-right: 8px;
  }
  s {
    font-size: 13px;
    font-weight: 500;
    letter-spacing: 0;
    color: var(--atencao);
  }
  .formas {
    display: grid;
    gap: 12px;
    margin: 12px 0 14px;
    font-size: 13px;
  }
  .formas li {
    display: grid;
    gap: 5px;
  }
  .linhas {
    display: grid;
    margin: 6px -10px -6px;
    font-variant-numeric: tabular-nums;
  }
  .cab,
  .linhas .num {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 92px;
    align-items: center;
    gap: 10px;
    padding: 0 10px;
  }
  .cab {
    font-size: 12px;
    color: var(--tinta-3);
    text-align: right;
  }
  .cab small:first-child {
    grid-column: 2;
  }
  .linhas .num {
    min-height: var(--alvo);
    border-top: 1px solid var(--linha);
    border-radius: 0;
  }
  .linhas .v {
    font-weight: 600;
    text-align: right;
  }
  .linhas .mes {
    text-align: right;
    white-space: nowrap;
  }
  .linhas .quieto .v {
    font-weight: 400;
    color: var(--tinta-3);
  }
  .folha {
    display: none;
  }
  @media (max-width: 1180px) {
    .grade {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  @media (max-width: 760px) {
    .grade {
      grid-template-columns: minmax(0, 1fr);
    }
    .semana {
      gap: 0;
    }
    .semana .so {
      width: 34px;
    }
    .qual,
    .ver {
      display: none;
    }
    section {
      padding: 16px;
    }
  }
  @media print {
    .folha {
      display: block;
      font-size: 10px;
      line-height: 1.3;
      color: #000;
    }
    .folha header {
      display: grid;
      grid-template-columns: 1fr auto;
      padding-bottom: 8px;
      margin-bottom: 8px;
      border-bottom: 1.5px solid var(--cor);
    }
    .folha header strong {
      font-size: 15px;
      font-weight: 600;
    }
    .folha header span {
      text-align: right;
    }
    .folha header b {
      grid-column: 1 / -1;
      font-size: 12px;
    }
    .folha h3 {
      margin: 9px 0 2px;
      font-size: 11px;
      break-after: avoid;
    }
    .folha table {
      width: 100%;
      margin-top: 4px;
      border-collapse: collapse;
      font-variant-numeric: tabular-nums;
    }
    .duas {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 24px;
      align-items: start;
    }
    .folha th,
    .folha td {
      padding: 2px 5px 2px 0;
      text-align: left;
      font-weight: 400;
      border-bottom: 0.5px solid var(--linha-forte);
    }
    .folha thead th,
    .folha .gr th,
    .folha .so td {
      font-weight: 600;
    }
    .folha .n th + th,
    .folha .n td,
    .folha .dir {
      text-align: right;
    }
    .folha .n th {
      white-space: nowrap;
    }
    .folha tr {
      break-inside: avoid;
    }
    .assina {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 40px;
      margin-top: 32px;
      break-inside: avoid;
    }
    .assina span {
      padding-top: 4px;
      border-top: 0.75px solid #000;
      text-align: center;
    }
    .folha footer {
      margin-top: 10px;
      font-size: 9.5px;
      break-before: avoid;
      color: var(--tinta-2);
    }
  }
</style>
