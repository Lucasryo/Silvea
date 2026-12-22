<script lang="ts">
  import { onMount } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { pasta } from '../agenda/pasta';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe, mesFalado } from '../dinheiro/mes';
  import type { Convenio, Curto, LinhaRepasse, Mes, Regra, Repasse, Repasses, SemRegra } from '../dinheiro/tipos';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { AgendaResposta, Procedimento } from '../nucleo/tipos';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Valor from '../pecas/novas/Valor.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { impede, teto, type Qual } from '../repasses/conta';
  import Linhas from '../repasses/Linhas.svelte';
  import PopAjuste from '../repasses/PopAjuste.svelte';
  import PopEncerrar from '../repasses/PopEncerrar.svelte';
  import PopFechar from '../repasses/PopFechar.svelte';
  import PopLinhas from '../repasses/PopLinhas.svelte';
  import PopRegra from '../repasses/PopRegra.svelte';
  import Regras from '../repasses/Regras.svelte';
  import { atendeSo } from '../repasses/sozinho';
  import RioPessoa from '../repasses/RioPessoa.svelte';
  import Todos from '../repasses/Todos.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Quem vê o dinheiro da clínica vê todos. O profissional vê só o próprio rio, com as linhas ao lado. */
  const todos = sessao.pode('VerFinanceiro');
  const edita = sessao.pode('EditarFinanceiro');
  let mes = $state<Mes>(/^\d{4}-(0[1-9]|1[0-2])$/.test(rota.parametros.get('mes') ?? '') ? rota.parametros.get('mes')! : mesDe(sessao.hoje));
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
  /** Quem atende sozinho não deve repasse a si: a tela diz isso em vez de cobrar regra. */
  const so = $derived(Boolean(d && !d.fechado && d.itens.length < 2 && g.dado && atendeSo(g.dado.equipe.length, g.dado.regras.length)));
  const sem = $derived((d?.itens ?? []).flatMap((r) => r.sem_regra.map((s) => ({ s, r }))));
  const fora = $derived((d?.itens ?? []).filter((r) => r.nao_entrou > 0));
  const trava = $derived(d ? impede(d.mes, sessao.hoje, d.itens) : '');
  const nomeRegra = (r: Regra): string => {
    const p = g.dado?.procs.find((x) => x.id === r.procedimento_id)?.nome ?? (r.procedimento_id ? 'Procedimento desligado' : '');
    const c = r.particular ? 'particular' : (g.dado?.convs.find((x) => x.id === r.convenio_id)?.nome ?? (r.convenio_id ? 'convênio desligado' : ''));
    return p && c ? `${p}, ${c}` : p || (c ? (r.particular ? 'Tudo que for particular' : `Tudo do ${c}`) : 'Todo o resto');
  };
  /** A pessoa escolhida na tabela. O caminho do dinheiro dela fica ao lado; em tela estreita, na gaveta. */
  let escolhida = $state('');
  const estreita = new MediaQuery('max-width: 1180px');
  const uma = $derived(d?.itens.find((r) => r.profissional.id === escolhida) ?? d?.itens[0]);
  type Aberto =
    | { q: 'linhas'; r: Repasse; qual: Qual; de: Origem } | { q: 'ajuste'; r: Repasse; de: Origem } | { q: 'fechar'; de: Origem }
    | { q: 'regra'; para?: { quem: string; falta?: SemRegra }; de: Origem } | { q: 'encerrar'; r: Regra; de: Origem } | { q: 'rio'; id: string; de: Origem } | { q: 'papel'; r: Repasse; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (p: Aberto): void => void (pop === p && (pop = null));
  const ver = (r: Repasse) => (q: Qual | 'ajuste', de: Origem): void => void (pop = q === 'ajuste' ? { q, r, de } : { q: 'linhas', r, qual: q, de });
  const papel = (r: Repasse) => (de: Origem): void => void (pop = { q: 'papel', r, de });
</script>

<h1 class="so-leitor">Repasses</h1>
<Faixa>
  {#if edita}<Abas naFaixa nome="O que ver" opcoes={[{ v: 'caminho', t: 'O mês' }, { v: 'regras', t: 'Regras' }]} valor={aba} onmuda={(v) => rota.vai(v === 'regras' ? '/repasses/regras' : '/repasses', true)} /><span class="cresce"></span>{/if}
  {#if aba === 'caminho'}<EscolheMes {mes} max={mesDe(sessao.hoje)} onmuda={(m) => { mes = m; busca(); }} />{/if}
  {#if edita}
    {#if aba === 'regras'}<button class="bt tinta" disabled={!g.dado || !quem.length} onclick={(e) => (pop = { q: 'regra', de: origemDe(e) })}><Icone nome="mais" t={17} />Nova regra</button>
    {:else if d && !so && !d.fechado && d.itens.length}<button class="bt tinta" disabled={Boolean(trava)} aria-describedby={trava ? 'trava' : undefined} onclick={(e) => (pop = { q: 'fechar', de: origemDe(e) })}><Icone nome="cadeado" t={16} />Fechar {nome}</button>{/if}
  {/if}
</Faixa>

<div class="pagina">
  {#if aba === 'regras' && g.dado && d}
    <Regras {quem} regras={g.dado.regras} procs={g.dado.procs} convs={g.dado.convs} nome={nomeRegra} onnova={(q, de) => (pop = { q: 'regra', para: { quem: q }, de })} onencerra={(r, de) => (pop = { q: 'encerrar', r, de })} />
  {:else if aba === 'caminho' && edita && d && !d.fechado && d.itens.length < 2 && !g.dado && !g.erro}<Osso n={7} />
  {:else if aba === 'caminho' && so && d}
    {const r = $derived(d.itens[0])}
    <Vazio titulo={r ? `${reais(r.produzido)} de ${nome}, tudo da clínica` : 'Aqui não há repasse a fazer'} texto="{g.dado!.equipe[0]!.curto} atende sem dividir com ninguém, então não há mês para fechar. Quando mais alguém atender, diga quanto cada pessoa recebe."><button class="bt" onclick={() => rota.vai('/repasses/regras')}>Criar uma regra</button></Vazio>
  {:else if aba === 'caminho' && d?.itens.length}
    <div class={['corpo', { indo: d.mes !== mes, so: !todos }]}>
      {#if todos}
        <div class="lado">
          <header class="total">
            <p><Valor v={d.total} /><span>{d.fechado ? `repassados em ${nome}` : `a repassar em ${nome}`}, por {plural(d.itens.reduce((s, r) => s + r.linhas, 0), 'atendimento', 'atendimentos')}</span></p>
            {#if d.fechado}<span class="etiqueta feito"><Icone nome="cadeado" t={13} />Fechado {d.fechado.por ? `por ${d.fechado.por}, ` : ''}{diaCurto(partes(d.fechado.em, sessao.fuso).dia)}</span>
            {:else if trava}<span class="etiqueta atencao" id="trava">{trava}</span>{:else}<span class="etiqueta feito">Pronto para fechar</span>{/if}
          </header>
          <Todos itens={d.itens} total={d.total} vez={estreita.current ? '' : (uma?.profissional.id ?? '')} onpessoa={(r, de) => { escolhida = r.profissional.id; if (estreita.current) pop = { q: 'rio', id: r.profissional.id, de }; }} onver={(r, q, de) => ver(r)(q, de)} />
          {#if d.fechado}<Aconteceu alvo={d.fechado.id} />{/if}
          {#if !d.fechado && (sem.length || fora.length)}
            <section class="bandeja" aria-labelledby="t-antes">
              <header><h2 id="t-antes">{sem.length ? 'Antes de fechar' : 'Não segura o fechamento'}</h2></header>
              <ul class="miolo">
                {#each sem as x (x.s.id)}<li><i class="falta"><Icone nome="alerta" t={17} /></i><span class="cresce"><b>{x.s.procedimento ?? 'Atendimento'} de {x.s.paciente ?? 'paciente'} está sem regra</b><small>{reais(x.s.valor)}, em {diaCurto(x.s.dia)}. Sem regra, {x.r.profissional.curto} recebe zero por ele.</small></span>{#if edita}<button class="bt" disabled={!g.dado} onclick={(e) => (pop = { q: 'regra', para: { quem: x.r.profissional.id, falta: x.s }, de: origemDe(e) })}>Criar regra</button>{/if}</li>{/each}
                {#each fora as r (r.profissional.id)}<li><i><Icone nome="relogio" t={17} /></i><span class="cresce"><b>{r.profissional.curto}: {reais(r.nao_entrou)} ainda não {r.nao_entrou === 100 ? 'entrou' : 'entraram'}</b><small>{r.retido ? `Seguram ${reais(r.retido)} de repasse. Contam no mês em que o dinheiro chegar.` : 'O repasse é fixo e não espera por eles.'}</small></span><button class="bt" onclick={(e) => ver(r)('nao_entrou', origemDe(e))}>Ver quais</button></li>{/each}
              </ul>
            </section>
          {/if}
        </div>
        {#if uma && !estreita.current}
          <section class="bandeja rio" aria-label="Caminho do dinheiro de {uma.profissional.nome}">
            <header><i style:background={pasta(uma.profissional.id)}></i><h2 class="corta">{uma.profissional.nome}</h2></header>
            <div class="miolo">{#key uma.profissional.id}<RioPessoa r={uma} teto={alto} onver={ver(uma)} onpapel={papel(uma)} />{/key}</div>
          </section>
        {/if}
      {:else}
        {const r = $derived(d.itens[0]!)}
        <section class="bandeja rio">
          <header><h2>{d.fechado ? `Seu repasse de ${nome}` : `O que você tem a receber em ${nome}`}</h2></header>
          <div class="miolo"><RioPessoa {r} teto={alto} onver={ver(r)} onpapel={papel(r)} so />{#if d.fechado}<p class="miudo">Fechado {diaCurto(partes(d.fechado.em, sessao.fuso).dia)}.</p>{/if}</div>
        </section>
        <section class="bandeja"><header><h2>Linha a linha</h2></header><div class="miolo">{#if meu.dado}<Linhas linhas={meu.dado} qual="a_receber" />{:else if meu.erro}<p class="erro" role="alert">{meu.erro}</p>{/if}</div></section>
      {/if}
    </div>
  {:else if d && aba === 'caminho'}<Vazio titulo="Nenhum atendimento em {nome}" texto={g.dado && !g.dado.equipe.length ? 'Primeiro ponha na agenda quem atende. Depois diga quanto cada pessoa recebe.' : g.dado && !g.dado.regras.length ? 'Primeiro diga quanto cada pessoa recebe. Depois, o que for atendido e pago aparece aqui com a conta feita.' : 'O que for atendido e pago aparece aqui, já com a conta do repasse.'}>{#if edita && g.dado && !g.dado.equipe.length && sessao.pode('EditarAgenda')}<a class="bt" href="/equipe" {@attach liga}>Pôr na agenda quem atende</a>{:else if edita && g.dado && !g.dado.regras.length}<button class="bt tinta" onclick={() => rota.vai('/repasses/regras')}>Definir quem recebe</button>{:else if sessao.pode('VerAgenda')}<a class="bt" href="/agenda" {@attach liga}>Abrir a agenda</a>{/if}</Vazio>
  {:else if f.erro || g.erro}<Vazio titulo="Não deu para buscar" texto={f.erro || g.erro}><button class="bt tinta" onclick={busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={7} />{/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    {#if p.q === 'rio'}
      {const r = $derived(d?.itens.find((x) => x.profissional.id === p.id))}
      {#if r}<Pop titulo={r.profissional.nome} sub="O caminho do dinheiro em {nome}" tipo="gaveta" largura={420} de={p.de} onfecha={() => some(p)}>{#snippet children()}<RioPessoa {r} teto={alto} onver={ver(r)} onpapel={papel(r)} />{/snippet}</Pop>{/if}
    {:else if p.q === 'papel'}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Repasse de {p.r.profissional.nome}" sub={alta(nome)} folhas={[{ nome: 'Repasse', caminho: `/repasses/${p.r.profissional.id}/papel?mes=${mes}` }]} de={p.de} onfecha={() => some(p)} />{/await}
    {:else if p.q === 'linhas'}<PopLinhas r={p.r} {mes} qual={p.qual} de={p.de} onfecha={() => some(p)} />
    {:else if p.q === 'ajuste'}<PopAjuste r={p.r} {mes} aberto={!d?.fechado} de={p.de} onfecha={() => some(p)} onmudou={busca} />
    {:else if p.q === 'fechar' && d}<PopFechar {d} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />
    {:else if p.q === 'regra' && g.dado}<PopRegra {quem} regras={g.dado.regras} procs={g.dado.procs} convs={g.dado.convs} {mes} para={p.para} de={p.de} onfecha={() => some(p)} onmudou={busca} />
    {:else if p.q === 'encerrar'}<PopEncerrar r={p.r} nome={nomeRegra(p.r)} de={p.de} onfecha={() => some(p)} onmudou={busca} />{/if}
  {/key}
{/if}

<style>
  .corpo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 366px;
    align-items: start;
    gap: 16px;
    transition: opacity 180ms;
  }
  .so {
    grid-template-columns: minmax(0, 400px) minmax(0, 1fr);
  }
  .indo {
    opacity: 0.55;
  }
  .lado {
    display: grid;
    gap: 14px;
    min-width: 0;
  }
  .total {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 14px;
  }
  .total p {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 8px;
  }
  .total p > span:last-child {
    color: var(--tinta-2);
  }
  h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .rio header i {
    width: 4px;
    height: 16px;
    border-radius: 2px;
  }
  .miolo:is(ul) {
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 12px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li i {
    flex: none;
    color: var(--tinta-3);
  }
  .falta {
    color: var(--atencao);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 1180px) {
    .corpo:not(.so) {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 1000px) {
    .so {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 560px) {
    li {
      flex-wrap: wrap;
    }
    li .cresce {
      flex-basis: 70%;
    }
    li .bt {
      margin-left: 29px;
    }
  }
</style>
