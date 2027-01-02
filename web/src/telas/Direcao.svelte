<script lang="ts">
  import { noAparelho } from '../nucleo/caixa';
  import { pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import { pasta } from '../agenda/pasta';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe, nomeMes, primeiroDia, somaMes, ultimoDia } from '../dinheiro/mes';
  import type { Direcao, Mes } from '../dinheiro/tipos';
  import Vaza from '../agenda/Vaza.svelte';
  import Dias from '../direcao/Dias.svelte';
  import { caiu, contra, decisoes, faltas, insatisfeitos, manchete, porque, temAntes } from '../direcao/leitura';
  import Pede from '../direcao/Pede.svelte';
  import PopAgenda from '../direcao/PopAgenda.svelte';
  import PopMeta from '../direcao/PopMeta.svelte';
  import PopNumero, { type Qual } from '../direcao/PopNumero.svelte';
  import PopParados from '../direcao/PopParados.svelte';
  import { le } from '../nucleo/api';
  import { centoCheio, reais } from '../nucleo/dinheiro';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Centavos } from '../nucleo/tipos';
  import type { Opinioes } from '../relatorios/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Valor from '../pecas/novas/Valor.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  let mes = $state<Mes>(mesDe(sessao.hoje));
  const f = new Fonte(() => le<Direcao>(`/direcao?mes=${mes}`));
  const tristes = new Fonte(() => le<Opinioes>(`/opinioes?de=${somaDias(sessao.hoje, -29)}&ate=${sessao.hoje}&abertas=true`));
  onMount(() => {
    void f.busca();
    void tristes.busca();
    const larga = [vigia(['caixa', 'orcamento', 'autorizacao', 'meta', 'repasse'], f.busca), vigia(['opiniao'], tristes.busca)];
    return () => larga.forEach((l) => l());
  });
  const d = $derived(f.dado);
  const antes = $derived(nomeMes(somaMes(mes, -1)));
  /** Com gente por perto, os valores somem e a tela continua útil. Fica guardado neste aparelho. */
  const CHAVE = 'silvea-esconde-valores';
  let esconde = $state(noAparelho.le(CHAVE) === '1');
  function vira(): void {
    esconde = !esconde;
    noAparelho.poe(CHAVE, esconde ? '1' : '0');
  }
  const R = $derived((v: Centavos): string => (esconde ? 'R$ \u2022\u2022\u2022' : reais(v)));
  const pede = $derived(d ? [...(d.acabou ? [] : insatisfeitos(tristes.dado?.itens ?? [])), ...decisoes(d, { meta: sessao.pode('DefinirMetas') }, R)] : []);
  /** O mês sem nada ainda não é um mês ruim: mostra o que vai ser, em vez de zeros. */
  const vazia = $derived(d && !d.acabou && !d.entrou.valor && !d.saiu.valor && !d.vai_entrar.valor && !d.agenda.horarios && !d.orcamentos_parados.n);
  type Aberto = { q: 'numero'; qual: Qual; de: Origem } | { q: 'agenda'; foco?: string; de: Origem } | { q: 'meta'; de: Origem } | { q: 'parados' | 'guias'; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (p: Aberto): void => void (pop === p && (pop = null));
  // O Ctrl K manda direto para a meta, e a janela abre quando o mês chega.
  $effect(() => {
    if (d && rota.parametros.get('faz') === 'meta') untrack(() => { rota.colhe('faz'); pop = { q: 'meta', de: origemDe(null) }; });
  });
  const num = (qual: Qual) => (ev: Event & { currentTarget: EventTarget | null }): void => void (pop = { q: 'numero', qual, de: origemDe(ev as MouseEvent) });
  const profs = $derived([...(d?.agenda.profissionais ?? [])].sort((a, b) => b.ocupacao - a.ocupacao));
  /** O resto, em linhas: nome, valor, o que dizer dele e onde se abre. */
  const resto = $derived<{ t: string; v: string; s: string; tom?: string; faz: (de: Origem) => Aberto }[]>(
    !d ? [] : [
      ...(d.hoje ? [{ t: 'Entrou hoje', v: R(d.hoje.entrou), s: d.hoje.saiu ? `e saiu ${R(d.hoje.saiu)}` : 'até agora', faz: (de: Origem): Aberto => ({ q: 'numero', qual: 'hoje', de }) }] : []),
      { t: d.acabou ? 'Sobrou no mês' : 'Deve sobrar no mês', v: R(d.acabou ? d.sobra.valor : d.previsao), s: d.meta ? (d.meta.falta > 0 ? `${d.acabou ? 'faltaram' : 'faltam'} ${R(d.meta.falta)} para a meta` : `passa da meta de ${R(d.meta.valor)}`) : d.acabou ? 'não havia meta' : 'ainda sem meta', tom: d.meta && d.meta.falta > 0 ? 'falta' : '', faz: (de) => ({ q: 'meta', de }) },
      { t: 'Orçamentos parados', v: R(d.orcamentos_parados.valor), s: d.orcamentos_parados.n ? `${d.orcamentos_parados.n} sem resposta há 15 dias` : 'todos tiveram resposta', faz: (de) => ({ q: 'parados', de }) },
      { t: 'Autorizações esperando', v: String(d.autorizacoes.esperando), s: d.autorizacoes.mais_antigas[0] ? `a mais antiga há ${plural(d.autorizacoes.mais_antigas[0].dias, 'dia', 'dias')}` : 'nenhuma parada', faz: (de) => ({ q: 'guias', de }) },
      { t: 'Faltas na agenda', v: centoCheio(faltas(d.agenda)), s: !d.agenda.horarios ? 'nenhum horário ainda' : `${d.agenda.faltas} em ${plural(d.agenda.horarios, 'horário', 'horários')}${d.agenda.antes.horarios ? `, era ${centoCheio(faltas(d.agenda.antes))}` : ''}`, faz: (de) => ({ q: 'agenda', de }) },
    ],
  );
</script>

<h1 class="so-leitor">Direção</h1>
<Faixa>
  <EscolheMes {mes} max={mesDe(sessao.hoje)} onmuda={(m) => { mes = m; void f.busca(); }} />
  <span class="cresce"></span>
  <button class="bt" aria-pressed={esconde} onclick={vira}>{esconde ? 'Mostrar' : 'Esconder'}<span class="so-leitor"> os valores</span></button>
</Faixa>

<div class="pagina">
  {#if vazia}
    {#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="direcao" titulo="O seu mês aparece aqui, começa na primeira {pal.ato}" texto="Quanto entrou, quanto sobra e o que pede uma decisão sua, sem planilha." botao={sessao.pode('EditarAgenda') ? 'Marcar um horário' : undefined} onfaz={() => { pedidos.marcar = { paciente: null }; rota.vai('/agenda'); }} />{/await}
  {:else if d}
    <div class={['grade', { indo: d.mes !== mes }]}>
      <section class="bandeja" aria-labelledby="t-mes">
        <header><h2 id="t-mes">{manchete(d, R)}</h2></header>
        <div class="miolo">
          <button class="principal" onclick={num('entrou')}><span class="rotulinho">Entrou{d.acabou ? '' : ' até ontem'}</span><Valor v={d.entrou.valor} {esconde} />
            {#if d.entrou.variacao !== null}<span class={['etiqueta', d.entrou.variacao >= 100 ? 'feito' : d.entrou.variacao <= -100 ? 'atencao' : '']}>{Math.abs(d.entrou.variacao) < 100 ? 'Igual' : `${centoCheio(Math.abs(d.entrou.variacao))} a ${d.entrou.variacao > 0 ? 'mais' : 'menos'}`} por dia aberto</span>{/if}</button>
          <p class="porque">{porque(d, R)} <button class="como dedo" onclick={num('como')}>Como comparamos</button></p>
          {#if d.dias.length}<Dias v={d.dias} media={d.por_dia.valor} abertos={d.dias_abertos.valor} reais={R} />{/if}
          <div class="tres">
            <button onclick={num('saiu')}><span class="rotulinho">Saiu</span><Valor v={d.saiu.valor} {esconde} /><small>{contra(d.saiu, R) || 'até aqui'}</small></button>
            <button onclick={num('sobra')}><span class="rotulinho">{d.sobra.valor < 0 ? 'Falta' : 'Sobra'}</span><Valor v={Math.abs(d.sobra.valor)} {esconde} /><small>{contra(d.sobra, R) || (d.acabou ? 'no mês' : 'até ontem')}</small></button>
            <button onclick={num('vai_entrar')}><span class="rotulinho">{d.acabou ? 'Não entrou' : 'Vai entrar'}</span><Valor v={d.vai_entrar.valor} {esconde} /><small class={{ falta: d.vai_entrar.atrasado }}>{d.vai_entrar.atrasado ? `${R(d.vai_entrar.atrasado)} já venceu` : d.acabou ? 'no mês' : 'até o fim do mês'}</small></button>
          </div>
        </div>
      </section>

      <div class="inteira">{#await import('../pix/SemConta.svelte') then { default: SemConta }}<SemConta de={primeiroDia(d.mes)} ate={ultimoDia(d.mes)} {esconde} />{/await}</div>
      <Pede v={pede} onabre={(q, x, de) => (pop = q === 'agenda' ? { q, foco: x.id.replace('agenda-', ''), de } : { q, de })} />

      <section class="caixa" aria-labelledby="t-ocupa">
        <h2 id="t-ocupa">Agenda ocupada <span>{centoCheio(d.agenda.ocupacao)}{d.agenda.antes.horarios ? `, em ${antes} ${centoCheio(d.agenda.antes.ocupacao)}` : ''}</span></h2>
        <ul>
          {#each profs as p, i (p.id)}
            <li><button aria-label="{p.nome}: {centoCheio(p.ocupacao)} da agenda ocupada{temAntes(p) ? `, ${antes} ${centoCheio(p.antes.ocupacao)}` : ''}" onclick={(ev) => (pop = { q: 'agenda', foco: p.id, de: origemDe(ev) })}>
              <b class="corta">{p.curto}</b>
              <span class="trilho" style:--pasta={pasta(p.id)}><i style:--i={i} style:width="{Math.min(100, p.ocupacao / 100)}%"></i>{#if temAntes(p)}<u style:left="{Math.min(100, p.antes.ocupacao / 100)}%"></u>{/if}</span>
              <strong>{p.abertas_min ? centoCheio(p.ocupacao) : 'Fechada'}</strong>
              <small class={{ falta: caiu(p) }}>{caiu(p) ? `caiu, era ${centoCheio(p.antes.ocupacao)}` : p.faltas ? plural(p.faltas, 'falta', 'faltas') : 'sem falta'}</small>
            </button></li>
          {:else}<li class="apoio vazio">Ninguém com agenda aberta neste mês.{#if sessao.pode('EditarAgenda')}{' '}<a href="/equipe" {@attach liga}>Abrir a agenda de quem atende</a>{/if}</li>{/each}
        </ul>
        {#if d.agenda.antes.horarios}<p class="miudo">O traço é {antes}{d.acabou ? '' : ' no mesmo dia'}.</p>{/if}
      </section>

      <section class="caixa" aria-labelledby="t-resto">
        <h2 id="t-resto">Mais do mês</h2>
        <table>
          <tbody>
            {#each resto as r (r.t)}<tr onclick={naLinha((ev) => (pop = r.faz(origemDe(ev.target as Element))))}><th scope="row"><button class="dedo" onclick={(ev) => (pop = r.faz(origemDe(ev)))}>{r.t}</button><small class={r.tom}>{r.s}</small></th><td class="num">{r.v}</td></tr>{/each}
          </tbody>
        </table>
      </section>
      <section class="caixa inteira" aria-labelledby="t-vaza">
        <h2 id="t-vaza">Horários que ficam vazios</h2>
        <Vaza {R} />
      </section>
    </div>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={1} alto={380} /><Osso n={5} />{/if}
</div>

{#if pop && d}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    {#if p.q === 'numero'}<PopNumero {d} qual={p.qual} de={p.de} onfecha={() => some(p)} />
    {:else if p.q === 'agenda'}<PopAgenda {d} foco={p.foco} de={p.de} onfecha={() => some(p)} />
    {:else if p.q === 'meta'}<PopMeta {d} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />
    {:else}<PopParados {d} qual={p.q} de={p.de} onfecha={() => some(p)} />{/if}
  {/key}
{/if}

<style>
  .grade {
    display: grid;
    grid-template-columns: minmax(0, 1.7fr) minmax(0, 1fr);
    gap: 18px 16px;
    transition: opacity 180ms;
  }
  .inteira {
    grid-column: 1 / -1;
  }
  .pagina > :global(.ossos + .ossos) {
    margin-top: 16px;
  }
  .indo {
    opacity: 0.55;
  }
  header h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  /* O gráfico cresce até a altura do que pede decisão, ao lado. */
  .miolo {
    display: flex;
    flex-direction: column;
    padding: 14px 16px 6px;
  }
  .rotulinho {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .principal {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 12px;
    border-radius: 6px;
    text-align: left;
  }
  .principal .rotulinho {
    flex: 1 1 100%;
  }
  .principal :global(.valor) {
    font-size: 38px;
    line-height: 1.15;
  }
  .principal:hover :global(.valor),
  .tres button:hover :global(.valor) {
    color: var(--tinta);
  }
  .porque {
    margin: 2px 0 10px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .como {
    padding: 4px;
    margin: -4px 0;
    border-radius: 6px;
    color: var(--tinta);
    font-weight: 550;
  }
  .como:hover {
    text-decoration: underline;
  }
  .tres {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    margin: 10px -16px 0;
    border-top: 1px solid var(--linha);
  }
  .tres button {
    display: grid;
    justify-items: start;
    align-content: start;
    padding: 11px 16px 9px;
    text-align: left;
  }
  .tres button + button {
    border-left: 1px solid var(--linha);
  }
  .tres :global(.valor) {
    font-size: 20px;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  small.falta {
    color: var(--atencao);
    font-weight: 500;
  }
  .caixa h2 {
    margin: 4px 0 8px;
    font-size: 14px;
  }
  .caixa h2 span {
    margin-left: 6px;
    color: var(--tinta-2);
    font-weight: 400;
  }
  ul,
  table {
    width: 100%;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  table {
    border-collapse: separate;
    border-spacing: 0;
  }
  li + li,
  tr + tr > * {
    border-top: 1px solid var(--linha);
  }
  li button {
    display: grid;
    grid-template-columns: 116px 1fr 52px 106px;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 48px;
    padding: 0 14px;
    border-radius: var(--r-g);
    text-align: left;
  }
  li button:hover,
  tr:hover {
    background: var(--nevoa);
  }
  li b,
  strong {
    font-weight: 600;
  }
  strong {
    text-align: right;
  }
  .trilho {
    position: relative;
    height: 10px;
    border-radius: 4px;
    background: var(--bandeja);
  }
  .trilho i {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: var(--pasta);
    transform-origin: left;
    animation: enche 620ms var(--curva) calc(var(--i) * 60ms) backwards;
    transition: width 420ms var(--curva);
  }
  .trilho u {
    position: absolute;
    top: -4px;
    bottom: -4px;
    width: 2px;
    margin-left: -1px;
    border-radius: 2px;
    background: var(--tinta);
    box-shadow: 0 0 0 1.5px var(--papel);
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  .caixa .miudo {
    margin: 7px 2px 0;
  }
  .vazio {
    padding: 14px;
  }
  tr {
    cursor: pointer;
  }
  th,
  td {
    padding: 8px 14px;
    text-align: left;
  }
  th button {
    display: block;
    font-weight: 500;
  }
  th small {
    font-weight: 400;
  }
  td.num {
    color: var(--tinta);
    font-size: 14px;
    font-weight: 600;
    text-align: right;
    white-space: nowrap;
  }
  @media (max-width: 1180px) {
    .grade {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 620px) {
    .miolo {
      padding: 12px 12px 4px;
    }
    .tres {
      grid-template-columns: 1fr;
      margin: 10px -12px 0;
    }
    .tres button {
      grid-template-columns: 1fr auto;
      align-items: center;
      min-height: 52px;
      padding: 7px 12px;
    }
    .tres button + button {
      border-left: 0;
      border-top: 1px solid var(--linha);
    }
    .tres :global(.valor) {
      grid-row: span 2;
      order: 1;
    }
    li button {
      grid-template-columns: 1fr auto;
      gap: 4px 10px;
      padding: 10px 12px;
    }
    .trilho {
      order: 1;
    }
    li small {
      order: 2;
    }
  }
</style>
