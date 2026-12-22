<script lang="ts">
  import { onMount } from 'svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe, mesFalado } from '../dinheiro/mes';
  import type { Convenio, Curto, LinhaRepasse, Mes, Regra, Repasse, Repasses, SemRegra } from '../dinheiro/tipos';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { AgendaResposta, Procedimento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { impede, teto, type Qual } from '../repasses/conta';
  import Linhas from '../repasses/Linhas.svelte';
  import PopAjuste from '../repasses/PopAjuste.svelte';
  import PopEncerrar from '../repasses/PopEncerrar.svelte';
  import PopFechar from '../repasses/PopFechar.svelte';
  import PopLinhas from '../repasses/PopLinhas.svelte';
  import PopRegra from '../repasses/PopRegra.svelte';
  import Regras from '../repasses/Regras.svelte';
  import RioPessoa from '../repasses/RioPessoa.svelte';

  /** Quem vê o dinheiro da clínica vê todos. O profissional vê só o próprio rio, com as linhas ao lado. */
  const todos = sessao.pode('VerFinanceiro');
  const edita = sessao.pode('EditarFinanceiro');
  let mes = $state<Mes>(mesDe(sessao.hoje));
  const aba = $derived(edita && rota.pedacos[1] === 'regras' ? 'regras' : 'caminho');
  const f = new Fonte(() => le<Repasses>(`/repasses?mes=${mes}`));
  const meu = new Fonte(async () => {
    const id = sessao.eu?.usuario.profissional_id;
    return id ? (await tudo<LinhaRepasse>(`/repasses/${id}/linhas?mes=${mes}`)).itens : [];
  });
  /** O que só as regras precisam. */
  const g = new Fonte(async () => {
    const [regras, procs, convs, ag] = await Promise.all([
      tudo<Regra>('/repasses/regras'), tudo<Procedimento>('/procedimentos'), tudo<Convenio>('/convenios'),
      sessao.pode('VerAgenda') ? le<AgendaResposta>(`/agenda?de=${sessao.hoje}&ate=${sessao.hoje}`).catch(() => null) : null,
    ]);
    return { regras: regras.itens, procs: procs.itens.filter((p) => p.ativo !== false).sort((a, b) => a.nome.localeCompare(b.nome, 'pt-BR')), convs: convs.itens.filter((c) => c.ativo), equipe: ag?.profissionais ?? [] };
  });
  function busca(): void {
    void f.busca();
    if (!todos) void meu.busca();
    if (edita) void g.busca();
  }
  onMount(() => {
    busca();
    return vigia(['repasse', 'producao', 'caixa'], busca);
  });
  const d = $derived(f.dado);
  const nome = $derived(mesFalado(mes, sessao.hoje));
  const alto = $derived(teto(d?.itens ?? []));
  const quem = $derived.by<Curto[]>(() => {
    const m = new Map<string, Curto>();
    for (const p of [...(d?.itens ?? []).map((r) => r.profissional), ...(g.dado?.equipe ?? [])]) if (!m.has(p.id)) m.set(p.id, { id: p.id, nome: p.nome, curto: p.curto });
    return [...m.values()];
  });
  const sem = $derived((d?.itens ?? []).flatMap((r) => r.sem_regra.map((s) => ({ s, r }))));
  const fora = $derived((d?.itens ?? []).filter((r) => r.nao_entrou > 0));
  const trava = $derived(d ? impede(d.mes, sessao.hoje, d.itens) : '');
  const nomeRegra = (r: Regra): string => {
    const p = g.dado?.procs.find((x) => x.id === r.procedimento_id)?.nome ?? (r.procedimento_id ? 'Procedimento desligado' : '');
    const c = r.particular ? 'particular' : (g.dado?.convs.find((x) => x.id === r.convenio_id)?.nome ?? (r.convenio_id ? 'convênio desligado' : ''));
    return p && c ? `${p}, ${c}` : p || (c ? (r.particular ? 'Tudo que for particular' : `Tudo do ${c}`) : 'Todo o resto');
  };
  const manchete = $derived(
    !d ? 'Repasses' : aba === 'regras' ? 'Como cada um recebe' : !d.itens.length ? `Nada para repassar em ${nome}` : !todos ? `${d.fechado ? 'Seu repasse de' : 'Você tem'} ${d.fechado ? `${nome}: ${reais(d.total)}` : `${reais(d.itens[0]!.a_receber)} a receber em ${nome}`}` : d.fechado ? `${alta(nome)} fechado em ${reais(d.total)}` : `${reais(d.total)} a repassar em ${nome}`,
  );
  type Aberto =
    | { q: 'linhas'; r: Repasse; qual: Qual; de: Origem } | { q: 'ajuste'; r: Repasse; de: Origem } | { q: 'fechar'; de: Origem }
    | { q: 'regra'; para?: { quem: string; falta?: SemRegra }; de: Origem } | { q: 'encerrar'; r: Regra; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (p: Aberto): void => void (pop === p && (pop = null));
  const ver = (r: Repasse) => (q: Qual | 'ajuste', de: Origem): void => void (pop = q === 'ajuste' ? { q, r, de } : { q: 'linhas', r, qual: q, de });
</script>

<div class="pagina">
  <header class="linha larga quebra">
    <div class="cresce titulo"><h1>{manchete}</h1>
      <p class="apoio">{#if aba === 'regras'}A regra mais específica ganha: primeiro o procedimento, depois quem paga.{:else if d?.fechado}Fechado {d.fechado.por ? `por ${d.fechado.por}, ` : ''}{diaCurto(partes(d.fechado.em, sessao.fuso).dia)}. Não muda mais.{:else}Toque em qualquer valor para ver de onde ele veio.{/if}</p></div>
    <div class="linha quebra">
      {#if aba === 'caminho'}<EscolheMes {mes} max={mesDe(sessao.hoje)} onmuda={(m) => { mes = m; busca(); }} />{/if}
      {#if edita}<Segmento nome="O que ver" opcoes={[{ v: 'caminho', t: 'Caminho do dinheiro' }, { v: 'regras', t: 'Regras' }]} valor={aba} onmuda={(v) => rota.vai(v === 'regras' ? '/repasses/regras' : '/repasses', true)} />
        {#if aba === 'regras'}<button class="bt tinta" disabled={!g.dado || !quem.length} onclick={(e) => (pop = { q: 'regra', de: origemDe(e) })}><Icone nome="mais" t={18} />Nova regra</button>
        {:else if d && !d.fechado && d.itens.length}<button class="bt tinta" disabled={Boolean(trava)} aria-describedby={trava ? 'trava' : undefined} onclick={(e) => (pop = { q: 'fechar', de: origemDe(e) })}>Fechar {nome}</button>{/if}{/if}
    </div>
  </header>

  {#if aba === 'regras' && g.dado && d}
    <Regras {quem} regras={g.dado.regras} procs={g.dado.procs} convs={g.dado.convs} nome={nomeRegra} onnova={(q, de) => (pop = { q: 'regra', para: { quem: q }, de })} onencerra={(r, de) => (pop = { q: 'encerrar', r, de })} />
  {:else if aba === 'caminho' && d?.itens.length}
    <div class={['rios', { indo: d.mes !== mes, so: !todos }]}>
      {#each d.itens as r, i (r.profissional.id)}<RioPessoa {r} {i} teto={alto} onver={ver(r)} so={!todos} />{/each}
      {#if !todos && meu.dado}<section class="sobe" style:--i={2}><h2>Linha a linha</h2><Linhas linhas={meu.dado} qual="a_receber" /></section>{/if}
    </div>
    {#if todos && !d.fechado && (sem.length || fora.length)}
      <section class="antes"><h2 id="trava">{sem.length ? 'Antes de fechar' : 'Não segura o fechamento'}</h2>
        <ul>
          {#each sem as x, i (x.s.id)}<li class="cartao sobe vivo" style:--i={i}><span class="cresce"><b>{x.s.procedimento ?? 'Atendimento'} de {x.s.paciente ?? 'paciente'} está sem regra</b><small>{reais(x.s.valor)}, em {diaCurto(x.s.dia)}. Sem regra, {x.r.profissional.curto} recebe zero por ele.</small></span>{#if edita}<button class="bt" disabled={!g.dado} onclick={(e) => (pop = { q: 'regra', para: { quem: x.r.profissional.id, falta: x.s }, de: origemDe(e) })}>Criar regra</button>{/if}</li>{/each}
          {#each fora as r, i (r.profissional.id)}<li class="cartao sobe" style:--i={sem.length + i}><span class="cresce"><b>{r.profissional.curto}: {reais(r.nao_entrou)} ainda não {r.nao_entrou === 100 ? 'entrou' : 'entraram'}</b><small>{r.retido ? `Seguram ${reais(r.retido)} de repasse. Contam no mês em que o dinheiro chegar.` : 'O repasse é fixo e não espera por eles.'}</small></span><button class="bt" onclick={(e) => ver(r)('nao_entrou', origemDe(e))}>Ver quais</button></li>{/each}
        </ul>
      </section>
    {/if}
    {#if todos}<p class="miudo">{plural(d.itens.reduce((s, r) => s + r.linhas, 0), 'atendimento', 'atendimentos')} no mês. A largura do rio é o valor: todos usam a mesma escala.</p>{/if}
  {:else if d && aba === 'caminho'}<Vazio titulo="Nenhum atendimento neste mês" texto="O que for atendido e lançado aparece aqui, já com a conta do repasse." />
  {:else if f.erro || g.erro}<Vazio titulo="Não deu para buscar" texto={f.erro || g.erro}><button class="bt tinta" onclick={busca}>Tentar de novo</button></Vazio>{/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    {#if p.q === 'linhas'}<PopLinhas r={p.r} {mes} qual={p.qual} de={p.de} onfecha={() => some(p)} />
    {:else if p.q === 'ajuste'}<PopAjuste r={p.r} {mes} aberto={!d?.fechado} de={p.de} onfecha={() => some(p)} onmudou={busca} />
    {:else if p.q === 'fechar' && d}<PopFechar {d} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />
    {:else if p.q === 'regra' && g.dado}<PopRegra {quem} regras={g.dado.regras} procs={g.dado.procs} convs={g.dado.convs} {mes} para={p.para} de={p.de} onfecha={() => some(p)} onmudou={busca} />
    {:else if p.q === 'encerrar'}<PopEncerrar r={p.r} nome={nomeRegra(p.r)} de={p.de} onfecha={() => some(p)} onmudou={busca} />{/if}
  {/key}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 22px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  h1 + p {
    margin-top: 6px;
    font-size: 16px;
  }
  .titulo {
    min-width: min(340px, 100%);
  }
  .rios {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(310px, 100%), 1fr));
    gap: 36px 40px;
    transition: opacity 180ms;
  }
  .rios.so {
    grid-template-columns: minmax(0, 380px) minmax(0, 1fr);
    gap: 32px 56px;
  }
  .so > section {
    padding-top: 16px;
    border-top: 1px solid var(--linha);
  }
  .so h2 {
    margin-bottom: 10px;
    font-size: 19px;
  }
  .indo {
    opacity: 0.55;
  }
  .antes ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(430px, 100%), 1fr));
    gap: 12px;
    margin-top: 12px;
  }
  .antes li {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 14px 14px 18px;
  }
  .vivo {
    border-color: var(--ambar);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    margin-top: 2px;
    font-size: 13.5px;
    color: var(--tinta-2);
  }
  @media (max-width: 1000px) {
    .rios.so {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 620px) {
    .antes li {
      flex-wrap: wrap;
    }
    .antes .cresce {
      flex-basis: 100%;
    }
    .antes .bt {
      flex: 1;
    }
  }
</style>
