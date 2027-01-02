<script lang="ts">
  import { qualParcela } from '../dinheiro/tipos';
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { zap } from '../comercial/regra';
  import { atraso, aVencer, GRUPOS, HOJE, mensagem, oDito, type Como, type Deve, type Fila } from '../devedores/regra';
  import PopCombinar from '../devedores/PopCombinar.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /**
   * Uma conversa por vez: a pessoa à esquerda, a mensagem pronta e o que já foi dito à direita. A fila também diz com quem
   * não falar, e o botão some depois que alguém falou hoje.
   */
  const f = new Fonte(() => le<Fila>('/devedores'));
  onMount(() => {
    void f.busca();
    return vigia(['caixa', 'cobranca'], f.busca);
  });
  const edita = sessao.pode('EditarFinanceiro');
  const d = $derived(f.dado);
  let acha = $state('');
  let vez = $state<Id | null>(null);
  const vistos = $derived(d?.itens.filter((x) => semAcento(x.nome).includes(semAcento(acha.trim()))) ?? []);
  const grupos = $derived(GRUPOS.map((g) => ({ ...g, itens: vistos.filter((x) => x.passo === g.v) })).filter((g) => g.itens.length));
  const ordem = $derived(grupos.flatMap((g) => g.itens));
  const atual = $derived(ordem.find((x) => x.paciente_id === vez) ?? ordem[0]);
  const hoje = $derived(d?.itens.filter((x) => HOJE.includes(x.passo)).length ?? 0);

  let texto = $state('');
  let de = '';
  // A mensagem se escreve quando a pessoa muda, e não por cima do que alguém está digitando.
  $effect.pre(() => {
    const quem = atual ? `${atual.paciente_id}|${atual.passo}` : '';
    if (atual && quem !== de) texto = mensagem(atual, sessao.eu?.clinica.nome ?? 'clínica');
    de = quem;
  });
  let indo = $state(false);
  async function anota(x: Deve, como: Como): Promise<void> {
    indo = true;
    // A próxima da fila já fica escolhida: quem acabou de ser chamado vai para o fim.
    const i = ordem.indexOf(x);
    const prox = ordem.slice(i + 1).find((y) => HOJE.includes(y.passo)) ?? ordem.find((y) => y !== x && HOJE.includes(y.passo));
    try {
      await pede('POST', `/devedores/${x.paciente_id}/conversas`, { id: uuid7(), como });
      avisos.mostra(como === 'parou' ? `A clínica parou de cobrar ${x.nome}` : como === 'voltou' ? `${x.nome} voltou para a fila` : `Anotado: ${x.nome}`);
      if (prox && como !== 'voltou') vez = prox.paciente_id;
    } catch (e) {
      avisos.ruim(recado(e));
    }
    await f.busca();
    indo = false;
  }
  async function copia(): Promise<void> {
    try {
      await navigator.clipboard.writeText(texto);
      avisos.mostra('Mensagem copiada');
    } catch {
      avisos.ruim('Não deu para copiar. Selecione o texto e copie.');
    }
  }
  let pop = $state.raw<{ d: Deve; vezes: number; de: Origem } | null>(null);
  /** Quem veio pagar paga aqui mesmo, com as contas vencidas já marcadas. */
  const recebe = sessao.pode('ReceberNoBalcao') || edita;
  let carta = $state<HTMLElement>();
  function escolhe(x: Deve): void {
    vez = x.paciente_id;
    if (innerWidth <= 1000) requestAnimationFrame(() => carta?.scrollIntoView({ block: 'start', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }));
  }
</script>

<h1 class="so-leitor">Quem deve</h1>
<Faixa>
  <button class="bt solto" onclick={() => rota.vai('/caixa')}>Voltar ao caixa</button>
  <span class="cresce"></span>
  {#if d?.itens.length}<Acha nome="Procurar pessoa" dica="Nome" bind:valor={acha} />{/if}
</Faixa>

<div class="pagina">
  {#if d}
    {#if !d.itens.length}<Vazio titulo="Nada vencido" texto="{d.a_vencer.contas ? `${aVencer(d.a_vencer)}. ` : 'Nem por vencer. '}Conta de {pal.dono} que passar do vencimento aparece aqui, com a mensagem pronta." />
    {:else}
      <p class="alto"><b>{hoje ? `${plural(hoje, 'conversa', 'conversas')} para hoje` : 'Ninguém para chamar hoje'}</b><span>{reais(d.soma)} em atraso, de {plural(d.itens.length, 'pessoa', 'pessoas')}{d.prometido ? `. ${reais(d.prometido)} com dia prometido` : ''}{d.a_vencer.contas ? `. ${aVencer(d.a_vencer)}` : ''}</span></p>
      <div class="mesa">
        <div class="fila">
          {#each grupos as g (g.v)}
            <section class="bandeja" aria-labelledby="g-{g.v}">
              <header><h2 id="g-{g.v}" class="cresce">{g.t}</h2><span class="nota">{g.diz}</span></header>
              <ul class="miolo">
                {#each g.itens as x (x.paciente_id)}
                  <li><button class={{ vez: x === atual }} aria-current={x === atual ? 'true' : undefined} onclick={() => escolhe(x)}>
                    <span class="cresce"><b>{x.nome}</b><small>{x.passo === 'prometeu' ? `Para ${diaCurto(x.ditos[0]!.promete!)}` : `${plural(x.contas.length, 'conta', 'contas')}, ${atraso(x.dias)}`}</small></span><b class="valor">{reais(x.soma)}</b>
                  </button></li>
                {/each}
              </ul>
            </section>
          {:else}<p class="apoio">Ninguém com esse nome.</p>{/each}
        </div>

        {#if atual}
          {#key atual.paciente_id}
            <section class="bandeja carta surge" aria-labelledby="t-vez" bind:this={carta}>
              <header><h2 id="t-vez" class="cresce"><Pessoa id={atual.paciente_id} nome={atual.nome} /></h2><span class="nota">{reais(atual.soma)}, {atraso(atual.dias)}</span></header>
              <div class="miolo">
                <ul class="contas">{#each atual.contas as c (c.id)}<li><span class="cresce">{c.descricao}{qualParcela(c, '') ? `, ${qualParcela(c, '')}` : ''}<small>Venceu em {diaCurto(c.vence_em)}</small></span><b>{reais(c.valor)}</b></li>{/each}</ul>
                {#if recebe}<button class="bt todo" onclick={(e) => (pedidos.receber = { id: atual.paciente_id, nome: atual.nome, so: true, de: origemDe(e) })}>Veio pagar? Receber</button>{/if}
                {#if edita && atual.passo === 'parado'}
                  <p class="apoio">A clínica decidiu parar. A conta continua no caixa, e nada é enviado.</p>
                  <button class="bt" disabled={indo} onclick={() => anota(atual, 'voltou')}>Voltar a cobrar</button>
                {:else if edita}
                  {#if atual.hoje}<p class="aviso">Já falaram hoje. Uma vez por dia basta.</p>
                  {:else if atual.passo === 'prometeu'}<p class="aviso">Prometeu para {diaCurto(atual.ditos[0]!.promete!)}. Até lá, ninguém precisa falar.</p>
                  {:else if atual.passo === 'esperar'}<p class="aviso">Falaram há pouco. Espere a resposta.</p>
                  {:else}
                    {#if atual.passo === 'decidir'}<p class="aviso forte">Foram três conversas sem combinado. Outra mensagem costuma só cansar: ofereça parcelas ou pare de cobrar.</p>{/if}
                    <label class="campo"><span>A mensagem, só para {atual.nome}</span><textarea class="entrada" rows="5" bind:value={texto}></textarea></label>
                    <div class="linha">
                      {#if atual.telefone}<a class="bt tinta" href={zap(atual.telefone.replace(/\D/g, ''), texto)} target="_blank" rel="noopener">Abrir no WhatsApp</a>{/if}
                      <button class={['bt', { tinta: !atual.telefone }]} onclick={copia}>Copiar</button>
                    </div>
                  {/if}
                  <div class="gestos">
                    <span class="rotulo">Como foi?</span>
                    <button class="bt" disabled={indo} onclick={(e) => (pop = { d: atual, vezes: 1, de: origemDe(e) })}>Prometeu um dia</button>
                    <button class="bt" disabled={indo} onclick={(e) => (pop = { d: atual, vezes: 3, de: origemDe(e) })}>Parcelar</button>
                    {#if !atual.hoje}<button class="bt" disabled={indo} onclick={() => anota(atual, 'falou')}>Falei, sem combinar</button><button class="bt" disabled={indo} onclick={() => anota(atual, 'sem_resposta')}>Não respondeu</button>{/if}
                    <button class="bt solto" disabled={indo} onclick={() => anota(atual, 'parou')}>Parar de cobrar</button>
                  </div>
                {/if}
                {#if atual.ditos.length}
                  <h3>O que já foi dito</h3>
                  <ol>{#each atual.ditos as x (x.id)}<li>{oDito(x)}<small>{diaCurto(x.dia)}, {x.por}</small></li>{/each}</ol>
                {/if}
                <p class="miudo">Fale só com a própria pessoa, uma vez por dia, sem recado para família ou trabalho. A lei protege quem deve de ameaça e de vergonha.</p>
              </div>
            </section>
          {/key}
        {/if}
      </div>
    {/if}
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={6} />{/if}
</div>

{#if pop}{#key pop}<PopCombinar d={pop.d} vezes={pop.vezes} de={pop.de} onfecha={() => (pop = null)} onmudou={f.busca} />{/key}{/if}

<style>
  .alto {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 14px;
    margin-bottom: 14px;
  }
  .alto b {
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .alto span {
    color: var(--tinta-2);
  }
  .mesa {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.1fr);
    align-items: start;
    gap: 16px;
  }
  .fila {
    display: grid;
    gap: 16px;
    min-width: 0;
  }
  .carta {
    position: sticky;
    top: 76px;
    scroll-margin-top: 72px;
  }
  .bandeja > header {
    flex-wrap: wrap;
    row-gap: 2px;
    padding-block: 7px;
  }
  .bandeja > header h2 {
    flex-basis: 170px;
  }
  .carta .miolo {
    display: grid;
    gap: 14px;
    padding: 14px 16px;
  }
  ul,
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .fila .miolo {
    padding: 0;
    overflow: hidden;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .fila li button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 54px;
    padding: 8px 14px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: background-color 160ms;
  }
  .fila li button:hover {
    background: var(--nevoa);
  }
  .fila li .vez {
    background: var(--suave);
    box-shadow: inset 3px 0 0 var(--cor);
  }
  li b {
    font-weight: 550;
  }
  .valor,
  .contas b {
    flex: none;
    font-variant-numeric: tabular-nums;
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 400;
  }
  .contas li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 7px 0;
  }
  .cresce {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  textarea {
    width: 100%;
    resize: vertical;
    line-height: 1.5;
  }
  .gestos {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .gestos .rotulo {
    flex: 1 1 100%;
  }
  .aviso {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .aviso.forte {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  h3 {
    font-size: 13px;
    font-weight: 600;
  }
  ol li {
    padding: 7px 0;
  }
  @media (max-width: 1000px) {
    .mesa {
      grid-template-columns: minmax(0, 1fr);
    }
    .carta {
      position: static;
      order: -1;
    }
  }
</style>
