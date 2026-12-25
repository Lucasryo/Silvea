<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Agua, { type Presa } from '../adiante/Agua.svelte';
  import PopSaldo from '../adiante/PopSaldo.svelte';
  import { apoio, comoFica, DE_ONDE, diaDoItem, falta, linha, manchete, NADA, oCostume, paraDia, porDia, saidas, vazio, type Ensaio, type Frente, type Item, type Saida } from '../adiante/regra';
  import { nomeCategoria } from '../caixa/rio';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import type { Lancamento } from '../dinheiro/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /**
   * Noventa dias numa linha: em que dia falta e o que faria não faltar. A pessoa puxa uma conta e vê a água responder;
   * só o botão grava. Sem saldo, a tela pergunta e não inventa.
   */
  const f = new Fonte(() => le<Frente>('/caixa/frente'));
  onMount(() => {
    void f.busca();
    return vigia(['caixa', 'extrato'], f.busca);
  });
  const edita = sessao.pode('EditarFinanceiro');
  let com = $state<'combinado' | 'costume'>('costume');
  let e = $state.raw<Ensaio>(NADA);
  // Conta que mudou de lugar no servidor não pode levar o ensaio de outra: cada busca começa limpa, menos o que ainda casa.
  let marcas: Record<string, Dia> = {};
  const chave = (it: Item): string => it.id ?? `${it.nome}|${it.era ?? it.dia}|${it.valor}`;
  const d = $derived(f.dado);
  $effect.pre(() => {
    const novo = f.dado;
    if (!novo) return;
    untrack(() => {
      if (vazio(e)) return;
      const muda: Record<number, Dia> = {};
      novo.itens.forEach((it, i) => { const x = marcas[chave(it)]; if (x && x !== it.dia) muda[i] = x; });
      const nomes = new Set(novo.devem.quem.map((x) => x.nome));
      e = { muda, paga: Object.fromEntries(Object.entries(e.paga).filter(([n]) => nomes.has(n))) };
    });
  });
  const costume = $derived(com === 'costume');
  const v = $derived(d ? linha(d, costume, e) : []);
  const antes = $derived(d && !vazio(e) ? linha(d, costume) : null);
  const agora = $derived(d?.saldo ? falta(v, d.hoje) : null);
  const era = $derived(d && antes ? falta(antes, d.hoje) : null);
  const contas = $derived<Presa[]>(d ? d.itens.flatMap((it, i) => (it.valor < 0 ? [{ i, id: it.id, nome: it.nome, valor: -it.valor, dia: diaDoItem(d, i, e), era: it.dia }] : [])) : []);
  const ideias = $derived(d ? saidas(d, costume, e).slice(0, 5) : []);
  const dias = $derived(d ? porDia(d, v, e) : []);
  const mexidas = $derived(d ? Object.entries(e.muda).map(([i, para]) => ({ i: Number(i), para, it: d.itens[Number(i)]! })).filter((x) => x.it) : []);
  const pagas = $derived(d ? d.devem.quem.filter((x) => e.paga[x.nome]) : []);

  function move(i: number, para: Dia): void {
    if (!d) return;
    const it = d.itens[i]!;
    if (para === it.dia) return solta(i);
    marcas[chave(it)] = para;
    e = { ...e, muda: { ...e.muda, [i]: para } };
  }
  function solta(i: number): void {
    if (d?.itens[i]) delete marcas[chave(d.itens[i])];
    const { [i]: _, ...muda } = e.muda;
    e = { ...e, muda };
  }
  function limpa(): void {
    marcas = {};
    e = NADA;
  }
  function experimenta(s: Saida): void {
    if (s.tipo === 'adia') return move(s.i!, s.para);
    const quem = s.tipo === 'todos' ? d!.devem.quem.map((x) => x.nome) : [s.nome];
    e = { ...e, paga: { ...e.paga, ...Object.fromEntries(quem.map((n) => [n, s.para])) } };
  }
  function naoPaga(nome: string): void {
    const { [nome]: _, ...paga } = e.paga;
    e = { ...e, paga };
  }

  let indo = $state('');
  async function adia(x: { i: number; para: Dia; it: Item }): Promise<void> {
    if (!x.it.id || indo) return;
    indo = x.it.id;
    try {
      await pede<Lancamento>('POST', `/caixa/${x.it.id}/adiar`, { versao: x.it.versao, para: x.para }, { repete: true });
      avisos.mostra(`${x.it.nome} agora vence em ${diaCurto(x.para)}`);
    } catch (erro) {
      avisos.ruim(recado(erro));
    }
    await f.busca();
    indo = '';
  }

  let pop = $state.raw<{ de: Origem } | null>(null);
  let lista = $state<HTMLElement>();
  let aceso = $state<Dia | null>(null);
  /** Tocar num dia da linha leva à lista, no primeiro dia com algo dali em diante. */
  function vaiDia(x: Dia): void {
    const alvo = dias.find((n) => n.dia >= x)?.dia;
    if (!alvo) return;
    aceso = alvo;
    lista?.querySelector(`[data-dia="${alvo}"]`)?.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  const sinal = (q: number): string => (q < 0 ? `\u2212 ${reais(-q)}` : reais(q));
  function cobra(nome: string): void {
    pedidos.caixa = nome;
    rota.vai('/caixa');
  }
</script>

<h1 class="so-leitor">Próximos 90 dias</h1>
<Faixa>
  <button class="bt solto" onclick={() => rota.vai('/caixa')}>Voltar ao caixa</button>
  <span class="cresce"></span>
  {#if d?.costume}<Segmento nome="O que entra na linha" opcoes={[{ v: 'combinado', t: 'Só o combinado' }, { v: 'costume', t: 'Com o costume' }]} valor={com} onmuda={(x) => (com = x)} />{/if}
</Faixa>

<div class="pagina">
  {#if d}
    <div class="corpo">
      <section class="bandeja tudo" aria-labelledby="t-frente">
        <header>
          <h2 id="t-frente" class="cresce" aria-live="polite">{manchete(d, agora)}</h2>
          {#if d.saldo}
            <span class="nota">{sinal(d.saldo.valor)} nas contas{d.saldo.fonte === 'extrato' ? ', pelo extrato' : ''} de {diaFalado(d.saldo.dia, d.hoje)}{d.saldo.desde ? ', mais o que o caixa confirmou depois' : ''}</span>
            {#if edita}<button class={['bt', { atencao: d.saldo.velho }]} onclick={(x) => (pop = { de: origemDe(x) })}>{d.saldo.velho ? 'Saldo antigo, atualizar' : 'Atualizar saldo'}</button>{/if}
          {/if}
        </header>
        <div class="miolo">
          {#if d.saldo}
            <p class={['frase', { ruim: agora }]}>{apoio(d, v, agora)}{#if antes && !agora && era}{' '}Com o que você experimentou.{/if}</p>
            <Agua {v} {antes} hoje={d.hoje} falta={agora} {contas} onmove={move} onsolta={solta} ondia={vaiDia} />
            <p class="miudo pe">{#if contas.length}Puxe uma conta para outro dia e veja a linha responder. Nada muda no caixa sem o seu botão.{' '}{/if}{costume ? oCostume(d) : 'Só o que já tem dia e valor. O que costuma entrar e sair ficou de fora.'}</p>
          {:else}
            <div class="pergunta">
              <p class="grande">Quanto há nas contas agora?</p>
              <p class="apoio">A linha parte do saldo de hoje. Diga um número, somando todas as contas, ou solte o extrato do banco. {d.itens.length ? `${plural(d.itens.length, 'conta', 'contas')} dos próximos 90 dias já ${d.itens.length === 1 ? 'está' : 'estão'} aqui embaixo.` : ''}</p>
              {#if edita}<div class="linha"><button class="bt tinta" onclick={(x) => (pop = { de: origemDe(x) })}>Dizer o saldo</button><button class="bt" onclick={() => rota.vai('/extrato')}>Trazer o extrato</button></div>{:else}<p class="apoio">Quem cuida do dinheiro pode dizer.</p>{/if}
            </div>
          {/if}
        </div>
      </section>

      <section class="bandeja dias" aria-labelledby="t-dias" bind:this={lista}>
        <header><h2 id="t-dias" class="cresce">Dia a dia</h2><span class="nota">{d.saldo ? 'Como cada dia termina' : ''}</span></header>
        <div class="miolo sem">
          {#each dias as n (n.dia)}
            <div class={['dia', { aceso: aceso === n.dia, ruim: d.saldo && n.fica < 0 }]} data-dia={n.dia}>
              <p class="quando"><b>{alta(diaFalado(n.dia, d.hoje))}</b>{#if d.saldo}<span>{n.fica < 0 ? `Faltam ${reais(-n.fica)}` : `Sobram ${reais(n.fica)}`}</span>{/if}</p>
              <ul>
                {#each n.itens as { it, i } (i)}
                  <li class={{ mexida: e.muda[i] }}><span class="cresce">{it.nome}<small>{DE_ONDE[it.fonte]}{it.fonte === 'caixa' || it.fonte === 'maquininha' ? '' : `, ${nomeCategoria(it.categoria).toLowerCase()}`}{it.porque ? `. ${it.porque}` : ''}{e.muda[i] ? `. Era ${diaCurto(it.dia)}` : it.era && !it.porque ? `. Vencia em ${diaCurto(it.era)}` : ''}</small></span><b>{sinal(it.valor)}</b></li>
                {/each}
              </ul>
            </div>
          {:else}<p class="apoio nada">Nada com dia marcado até {diaCurto(d.ate)}. O que for lançado no caixa com vencimento aparece aqui.</p>{/each}
        </div>
      </section>

      <div class="lado">
        {#if !vazio(e)}
          <section class="bandeja surge" aria-labelledby="t-ensaio">
            <header><h2 id="t-ensaio" class="cresce">Você está experimentando</h2><button class="bt solto" onclick={limpa}>Voltar como era</button></header>
            <div class="miolo sem">
              <ul>
                {#each mexidas as x (x.i)}
                  <li class="ideia"><span class="cresce">{x.it.nome}<small>{x.it.id ? '' : 'Ainda não está no caixa. '}De {paraDia(x.it.dia, d.hoje)} para {paraDia(x.para, d.hoje)}</small></span>
                    <span class="gestos">{#if edita && x.it.id && x.para > x.it.dia}<button class="bt tinta" disabled={Boolean(indo)} onclick={() => adia(x)}>{indo === x.it.id ? 'Mudando' : 'Mudar no caixa'}</button>{/if}<button class="bt" aria-label="Voltar {x.it.nome} para {paraDia(x.it.dia, d.hoje)}" onclick={() => solta(x.i)}>Voltar</button></span></li>
                {/each}
                {#each pagas as x (x.nome)}
                  <li class="ideia"><span class="cresce">{x.nome}<small>Pagaria {reais(x.soma)} até {paraDia(e.paga[x.nome]!, d.hoje)}</small></span>
                    <span class="gestos"><button class="bt" onclick={() => cobra(x.nome)}>Ver contas</button><button class="bt" aria-label="Tirar {x.nome}" onclick={() => naoPaga(x.nome)}>Tirar</button></span></li>
                {/each}
              </ul>
              {#if mexidas.length}<p class="miudo pad">Combine antes com quem recebe. Aqui só muda o dia esperado.</p>{/if}
            </div>
          </section>
        {/if}
        {#if agora}
          <section class="bandeja" aria-labelledby="t-ideias">
            <header><h2 id="t-ideias" class="cresce">O que faria não faltar</h2></header>
            <div class="miolo sem">
              <ul>
                {#each ideias as s (s.chave)}
                  <li><button class="ideia toca" onclick={() => experimenta(s)}>
                    <span class="cresce">{s.tipo === 'adia' ? `${s.nome} para ${paraDia(s.para, d.hoje)}` : s.tipo === 'todos' ? `Receber o que está em atraso até ${paraDia(s.para, d.hoje)}` : `Receber de ${s.nome} até ${paraDia(s.para, d.hoje)}`}<small>{reais(s.valor)}</small></span>
                    <span class={['etiqueta', s.depois ? 'feito' : 'cor']}>{comoFica(s, d.hoje, agora)}</span></button></li>
                {:else}<li class="apoio pad">Nenhuma conta sozinha resolve. Puxe mais de uma na linha, ou veja quem ainda deve.</li>{/each}
              </ul>
              <p class="miudo pad">Salário, imposto e repasse não entram nas ideias. Toque numa e a linha mostra.</p>
            </div>
          </section>
        {/if}
        {#if d.devem.quantas || d.esquecidas.quantas || d.cartao_sem_dia}
          <section class="bandeja" aria-labelledby="t-fora">
            <header><h2 id="t-fora" class="cresce">O que não está na linha</h2></header>
            <div class="miolo sem"><ul>
              {#if d.devem.quantas}<li><button class="ideia toca" onclick={() => rota.vai('/devedores')}><span class="cresce">Já devia ter entrado<small>{plural(d.devem.quantas, 'conta vencida', 'contas vencidas')}. Só conta quando entrar</small></span><b>{reais(d.devem.soma)}</b></button></li>{/if}
              {#if d.esquecidas.quantas}<li><button class="ideia toca" onclick={() => rota.vai('/caixa')}><span class="cresce">Contas vencidas há mais de um mês<small>{d.esquecidas.quantas === 1 ? 'Uma' : d.esquecidas.quantas}, sem ninguém confirmar. Já foi paga ou não vale mais?</small></span><b>{reais(d.esquecidas.soma)}</b></button></li>{/if}
              {#if d.cartao_sem_dia}<li><button class="ideia toca" onclick={() => rota.vai('/extrato')}><span class="cresce">Crédito dos últimos 30 dias<small>Sem o relatório da maquininha não se sabe o dia em que cai</small></span><b>{reais(d.cartao_sem_dia)}</b></button></li>{/if}
            </ul></div>
          </section>
        {/if}
      </div>
    </div>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={1} alto={360} /><Osso n={5} />{/if}
</div>

{#if pop}{#key pop}<PopSaldo de={pop.de} onfecha={() => (pop = null)} onmudou={f.busca} />{/key}{/if}

<style>
  .corpo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 400px;
    align-items: start;
    gap: 16px;
  }
  .tudo {
    grid-column: 1 / -1;
  }
  .tudo > header {
    flex-wrap: wrap;
    row-gap: 2px;
    padding-block: 7px;
  }
  .tudo > header h2 {
    flex-basis: 230px;
  }
  .tudo h2 {
    font-size: 18px;
    letter-spacing: -0.02em;
  }
  .miolo {
    padding: 14px 16px 12px;
  }
  .miolo.sem {
    padding: 0;
    overflow: hidden;
  }
  .frase {
    margin-bottom: 16px;
    color: var(--tinta-2);
  }
  .frase.ruim {
    color: var(--critico);
    font-weight: 550;
  }
  .pe {
    margin-top: 10px;
    max-width: 92ch;
  }
  .atencao {
    color: var(--atencao);
  }
  .pergunta {
    display: grid;
    justify-items: start;
    gap: 12px;
    max-width: 560px;
    padding: 20px 0 14px;
  }
  .grande {
    font-size: clamp(22px, 3vw, 28px);
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  .lado {
    display: grid;
    gap: 16px;
    min-width: 0;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .dia {
    display: grid;
    grid-template-columns: 176px minmax(0, 1fr);
    gap: 4px 16px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--linha);
    transition: background-color 400ms;
  }
  .dia:last-child {
    border-bottom: 0;
  }
  .dia.aceso {
    background: var(--suave);
  }
  .quando b {
    font-weight: 600;
  }
  .quando span {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .dia.ruim .quando span {
    color: var(--critico);
    font-weight: 550;
  }
  .dia li {
    display: flex;
    align-items: baseline;
    gap: 14px;
    padding: 3px 0;
  }
  .dia li b,
  .ideia > b {
    flex: none;
    font-weight: 550;
    font-variant-numeric: tabular-nums;
  }
  .mexida {
    box-shadow: -3px 0 0 var(--cor);
    margin-left: -8px;
    padding-left: 8px !important;
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 400;
  }
  .cresce {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .ideia {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    width: 100%;
    min-height: 54px;
    padding: 9px 14px;
    border: 0;
    border-bottom: 1px solid var(--linha);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .ideia > .cresce {
    flex: 1 1 170px;
  }
  .toca {
    cursor: pointer;
    transition: background-color 160ms;
  }
  .toca:hover {
    background: var(--nevoa);
  }
  .gestos {
    display: flex;
    gap: 6px;
  }
  .etiqueta {
    flex: none;
  }
  .pad {
    padding: 10px 14px;
  }
  .nada {
    padding: 22px 14px;
  }
  @media (max-width: 1100px) {
    .corpo {
      grid-template-columns: minmax(0, 1fr);
    }
    .lado {
      order: 1;
    }
    .dias {
      order: 2;
    }
  }
  @media (max-width: 560px) {
    .dia {
      grid-template-columns: minmax(0, 1fr);
    }
    .quando {
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      gap: 0 10px;
    }
  }
</style>
