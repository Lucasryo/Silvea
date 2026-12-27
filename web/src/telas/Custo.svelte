<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { conta, diasQuePagam, NADA, semResposta, soma, valeDe, type Custo, type Ensaio, type Onde, type Parte } from '../custo/regra';
  import Gotas from '../custo/Gotas.svelte';
  import PopServico from '../custo/PopServico.svelte';
  import { fica, piso } from '../custo/regra';
  import { nomeCategoria } from '../caixa/rio';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { mesFalado } from '../dinheiro/mes';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao } from '../nucleo/tempo';
  import { lista, plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Puxador from '../pecas/novas/Puxador.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Valor from '../pecas/novas/Valor.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Campo from '../salas/Campo.svelte';

  /**
   * Quanto custa abrir a porta. Cada gota é um atendimento do mês: as primeiras pagam a casa, e só depois delas sobra.
   * As médias vêm do caixa; o que ele não sabe, a pessoa escreve no lugar.
   */
  const f = new Fonte(() => le<Custo>('/custo'));
  onMount(() => {
    void f.busca();
    return vigia(['caixa', 'custo', 'procedimento', 'bloqueio'], f.busca);
  });
  const edita = sessao.pode('EditarFinanceiro');
  let e = $state<Ensaio>({ ...NADA });
  const mexeu = $derived(Boolean(e.gasto || e.atende || e.preco));
  const c = $derived(f.dado);
  const k = $derived(c ? conta(c, e) : null);
  const base = $derived(c ? conta(c) : null);
  const dias = $derived(c && k ? diasQuePagam(k, c.dias) : null);
  const falta = $derived(c ? semResposta(c) : []);
  const frase = $derived.by(() => {
    if (!c || !k) return '';
    if (!k.casa) return 'Falta dizer o que a casa gasta';
    if (k.hora === null) return `A casa custa ${reais(k.casa)} por mês`;
    return `Cada hora de atendimento custa ${reais(k.hora)} antes de sobrar algo`;
  });
  const paga = $derived.by(() => {
    if (!c || !k || !k.casa) return 'Escreva o aluguel, a equipe e as contas aqui embaixo.';
    if (!c.meses.length) return 'O caixa ainda não tem um mês inteiro. Com ele, aparece quantos atendimentos pagam a casa.';
    if (k.traz === null) return 'Nos meses olhados não houve atendimento com dinheiro no caixa.';
    if (k.precisa === null) return 'Do jeito que está, cada atendimento não deixa nada para a casa.';
    if (k.precisa > k.atendimentos) return `${k.precisa - k.atendimentos === 1 ? 'Falta' : 'Faltam'} ${plural(k.precisa - k.atendimentos, 'atendimento', 'atendimentos')} por mês para a casa se pagar: são ${k.precisa}, e você faz ${k.atendimentos}.`;
    return `${k.precisa} dos ${k.atendimentos} atendimentos do mês pagam a casa${dias ? `: são os primeiros ${plural(dias, 'dia', 'dias')} de trabalho` : ''}. Dali em diante, sobra.`;
  });
  const GRUPOS: { onde: Onde; t: string; diz: string }[] = [
    { onde: 'casa', t: 'A casa', diz: `Paga com ou sem ${pal.um}` },
    { onde: 'atendimento', t: 'Vai junto com cada atendimento', diz: 'Só existe porque houve atendimento' },
    { onde: 'fora', t: 'Fica fora da conta', diz: 'Não é gasto de atender' },
  ];

  let indo = $state('');
  async function grava(p: Parte, muda: { onde?: Onde; valor?: number | null }): Promise<void> {
    indo = p.categoria;
    try {
      await pede('PUT', '/custo', { versao: p.versao, categoria: p.categoria, onde: muda.onde ?? p.onde, valor: muda.valor === undefined ? p.dito : muda.valor });
    } catch (x) {
      avisos.ruim(recado(x));
    }
    await f.busca();
    indo = '';
  }
  function escreve(p: Parte, t: string): string | void {
    if (!t) return void grava(p, { valor: null });
    const v = leReais(t);
    if (v === null) return 'Escreva só o valor';
    void grava(p, { valor: v === p.media ? null : v });
  }
  let pop = $state.raw<{ id: string; de: Origem } | null>(null);
  const comPreco = $derived(c && k ? c.servicos.filter((s) => s.preco).map((s) => ({ ...s, piso: piso(k, s.minutos), fica: fica(k, s.preco!, s.minutos) })) : []);
  const escala = $derived(Math.max(1, ...comPreco.flatMap((s) => [s.preco!, s.piso ?? 0])));
  const perdem = $derived(comPreco.filter((s) => s.fica !== null && s.fica < 0).length);
  const aberto = $derived(comPreco.find((s) => s.id === pop?.id));
</script>

<h1 class="so-leitor">Quanto custa abrir a porta</h1>
<Faixa>
  <button class="bt solto" onclick={() => rota.vai('/servicos')}>Voltar aos serviços</button>
  <span class="cresce"></span>
  {#if c?.meses.length}<span class="de-onde">Média de {lista(c.meses.map((m) => mesFalado(m, sessao.hoje)))}, pelo caixa</span>{/if}
</Faixa>

<div class="pagina">
  {#if c && k && base}
    <div class="corpo">
      <section class="bandeja" aria-labelledby="t-custo">
        <header><h2 id="t-custo" class="cresce">{frase}</h2></header>
        <div class="miolo">
          <p class="paga" aria-live="polite">{paga}</p>
          {#if k.atendimentos && k.precisa !== null && k.casa}<Gotas faz={k.atendimentos} precisa={k.precisa} />{/if}
          <div class="numeros">
            <p><span>A casa, por mês</span><Valor v={k.casa} /></p>
            {#if k.deixa !== null}<p><span>Cada atendimento deixa</span><Valor v={k.deixa} /><small>de {reais(k.traz!)} em média, fora o que vai junto</small></p>
              <p class={{ ruim: k.sobra < 0 }}><span>{k.sobra < 0 ? 'Falta no fim do mês' : 'Sobra no fim do mês'}</span><Valor v={Math.abs(k.sobra)} />{#if mexeu}<small>hoje {base.sobra < 0 ? 'faltam' : 'sobram'} {reais(Math.abs(base.sobra))}</small>{/if}</p>{/if}
            {#if k.horaAberta !== null}<p><span>Hora de agenda aberta</span><Valor v={k.horaAberta} /><small>{Math.round((k.minutos * 100) / Math.max(1, c.abertos_min))}% da agenda aberta teve gente</small></p>{/if}
          </div>
          {#if base.precisa !== null && c.atendimentos}
            <div class="ensaio" role="group" aria-label="Experimentar">
              <Puxador rotulo="Atendimentos por mês" diz={String(k.atendimentos)} fala="{k.atendimentos} atendimentos. {paga}" min={-c.atendimentos} max={c.atendimentos} bind:v={e.atende} />
              <Puxador rotulo="Preço médio" diz={e.preco ? `${e.preco > 0 ? '+' : '\u2212'} ${Math.abs(e.preco)}%` : 'como está'} fala="{e.preco}%. {paga}" min={-30} max={50} bind:v={e.preco} />
              <Puxador rotulo="Gasto da casa" diz={e.gasto ? `${e.gasto > 0 ? '+' : '\u2212'} ${reais(Math.abs(e.gasto))}` : 'como está'} fala="{reais(e.gasto)}. {paga}" min={-Math.round(base.casa / 20_000) * 10_000} max={Math.max(500_000, Math.round(base.casa / 20_000) * 10_000)} passo={10_000} bind:v={e.gasto} />
              <button class="bt" disabled={!mexeu} onclick={() => (e = { ...NADA })}>Voltar como está</button>
            </div>
          {/if}
        </div>
      </section>

      <section class="bandeja" aria-labelledby="t-serv">
        <header><h2 id="t-serv" class="cresce">{perdem ? (perdem === 1 ? 'Um serviço não paga o próprio tempo' : `${perdem} serviços não pagam o próprio tempo`) : 'O preço que empata, serviço a serviço'}</h2></header>
        <div class="miolo sem">
          {#if k.hora === null}<p class="apoio pad">Aparece quando a casa tiver custo e a agenda tiver horas atendidas.</p>
          {:else}
            <ul>{#each comPreco as s (s.id)}
              <li><button class="serv" onclick={(x) => (pop = { id: s.id, de: origemDe(x) })}>
                <span class="cresce"><b>{s.nome}</b><small>{duracao(s.minutos)}. {s.piso === null ? '' : `Empata em ${reais(s.piso)}`}</small></span>
                <span class="preco"><b>{reais(s.preco!)}</b>{#if s.fica !== null}<small class={{ ruim: s.fica < 0 }}>{s.fica < 0 ? `perde ${reais(-s.fica)} por vez` : `sobram ${reais(s.fica)}`}</small>{/if}</span>
                <i class={['regua', { ruim: s.fica !== null && s.fica < 0 }]} style:--p={s.preco! / escala} style:--m={(s.piso ?? 0) / escala}><u></u></i>
              </button></li>
            {:else}<li class="apoio pad">Nenhum serviço com preço ainda.</li>{/each}</ul>
            <p class="miudo pad">Contra o tempo marcado na agenda. {k.vai ? `De cada R$ 100, ${reais(k.vai).replace(',00', '')} vão embora em taxa, material, repasse e imposto.` : ''} O que se cobra à parte não tem tempo próprio e não entra.</p>
          {/if}
        </div>
      </section>

      <section class="bandeja" aria-labelledby="t-partes">
        <header><h2 id="t-partes" class="cresce">Para onde vai, por mês</h2>{#if falta.length && edita}<span class="nota">Falta {lista(falta.map((p) => nomeCategoria(p.categoria).toLowerCase()))}</span>{/if}</header>
        <div class="miolo sem">
          {#each GRUPOS as g (g.onde)}
            {const v = $derived(c.partes.filter((p) => p.onde === g.onde))}
            {#if v.length || g.onde === 'atendimento'}
              <div class="grupo"><p class="alto"><span class="cresce"><b>{g.t}</b><small>{g.diz}</small></span><b>{reais(soma(c, g.onde) + (g.onde === 'atendimento' ? c.taxas : 0))}</b></p>
                <ul>
                  {#each v as p (p.categoria)}
                    <li class={['parte', { indo: indo === p.categoria }]}>
                      <span class="cresce">{nomeCategoria(p.categoria)}<small>{p.dito !== null ? `Você disse. No caixa, ${reais(p.media)}` : p.media ? 'Média do caixa' : g.onde === 'casa' ? 'Nada no caixa' : ''}</small></span>
                      {#if edita}
                        <span class="vale"><Campo valor={valeDe(p) || p.dito === 0 ? noCampo(valeDe(p)) : ''} nome="{nomeCategoria(p.categoria)}, em reais por mês" modo="decimal" dir vazio dica="Quanto?" max={14} onmuda={(t) => escreve(p, t)} /></span>
                        <select class="entrada" aria-label="Onde {nomeCategoria(p.categoria)} entra" value={p.onde} onchange={(x) => void grava(p, { onde: x.currentTarget.value as Onde })}><option value="casa">Na casa</option><option value="atendimento">Com cada atendimento</option><option value="fora">Fora da conta</option></select>
                      {:else}<b>{reais(valeDe(p))}</b>{/if}
                    </li>
                  {/each}
                  {#if g.onde === 'atendimento' && c.taxas}<li class="parte"><span class="cresce">Taxa do cartão<small>Já sai do que entra</small></span><b>{reais(c.taxas)}</b></li>{/if}
                </ul></div>
            {/if}
          {/each}
          {#if edita}<p class="miudo pad">Escreva por cima do valor quando a média do caixa não disser a verdade. Apagar volta para a média.</p>{/if}
        </div>
      </section>
    </div>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={1} alto={300} /><Osso n={5} />{/if}
</div>

{#if pop && aberto && k}{#key pop.id}<PopServico s={aberto} {k} de={pop.de} onfecha={() => (pop = null)} />{/key}{/if}

<style>
  .corpo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    align-items: start;
    gap: 16px;
  }
  .corpo > :first-child {
    grid-column: 1 / -1;
  }
  .corpo > :first-child h2 {
    font-size: 18px;
    letter-spacing: -0.02em;
  }
  .bandeja > header {
    flex-wrap: wrap;
    row-gap: 2px;
    padding-block: 7px;
  }
  .bandeja > header h2 {
    flex-basis: 200px;
  }
  .miolo {
    padding: 14px 16px;
  }
  .miolo.sem {
    padding: 0;
    overflow: hidden;
  }
  .de-onde {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .paga {
    margin-bottom: 14px;
    color: var(--tinta-2);
  }
  .numeros {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 14px 20px;
    margin-top: 18px;
  }
  .numeros span:first-child {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ensaio {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr)) auto;
    align-items: end;
    gap: 10px 22px;
    margin-top: 18px;
    padding-top: 14px;
    border-top: 1px solid var(--linha);
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 400;
  }
  .ruim {
    color: var(--critico);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .serv {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px 14px;
    width: 100%;
    padding: 10px 14px 12px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .serv:hover {
    background: var(--nevoa);
  }
  .serv b {
    font-weight: 550;
  }
  .preco {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  /* A barra é o preço; o traço de tinta é onde ele empata. */
  .regua {
    position: relative;
    grid-column: 1 / -1;
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(var(--cor) 0 0) left / calc(var(--p) * 100%) 100% no-repeat, var(--linha);
    transition: background-size 320ms var(--curva);
  }
  .regua.ruim {
    background-image: linear-gradient(var(--critico) 0 0);
  }
  .regua u {
    position: absolute;
    top: -3px;
    left: calc(var(--m) * 100% - 1px);
    width: 2px;
    height: 12px;
    background: var(--tinta);
    outline: 2px solid var(--papel);
    transition: left 320ms var(--curva);
  }
  .alto {
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding: 12px 14px 8px;
    background: var(--nevoa);
  }
  .alto b,
  .parte > b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .parte {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 50px;
    padding: 6px 14px;
    transition: opacity 200ms;
  }
  .indo {
    opacity: 0.55;
  }
  .cresce {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .vale {
    flex: 0 0 108px;
  }
  select {
    flex: 0 0 206px;
    width: 206px;
  }
  .pad {
    padding: 10px 14px;
  }
  @media (max-width: 1100px) {
    .corpo {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 760px) {
    .ensaio {
      grid-template-columns: minmax(0, 1fr);
    }
    .parte {
      flex-wrap: wrap;
    }
    .parte .cresce:not(:has(+ b)) {
      flex: 1 1 100%;
    }
    .vale,
    select {
      flex: 1 1 0;
      width: auto;
    }
  }
</style>
