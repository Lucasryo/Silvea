<script lang="ts">
  import { onMount } from 'svelte';
  import type { Plano } from '../gestao/tipos';
  import { SISTEMAS } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { telefone } from '../pacientes/diz';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import PopInteresses from './PopInteresses.svelte';
  import { chamado, chegou, DEGRAUS, dizConvite, dizParou, dizTeste, entradaDoConvite, NOME, parou, PORTA, type Abertura, type ConviteFeito, type Degrau, type EmTeste, type Feito, type Pedido } from './abertura';
  import { ha } from './console';
  import PopConvite from './PopConvite.svelte';
  import PopPorta from './PopPorta.svelte';
  import PopTeste from './PopTeste.svelte';
  import { posso } from './posso.svelte';

  /** De quem abriu o link à primeira consulta: quantos passam em cada degrau, e quem ficou parado em qual. */
  const { planos, novo, dono, onclinica, onmudou }: { planos: Plano[]; novo: boolean; dono: boolean; onclinica: (id: Id) => void; onmudou: () => void } = $props();
  const f = new Fonte<Abertura>(() => '/plataforma/abertura');
  const manda = $derived(posso('clientes'));
  type Aberto = { q: 'convite'; de?: Origem; veio?: Feito } | { q: 'porta'; de: Origem } | { q: 'interesses'; de: Origem } | { q: 'teste'; de: Origem; t: EmTeste } | { q: 'corta'; de: Origem; c: ConviteFeito } | { q: 'semcobrar'; de: Origem; p: Pedido };
  let pop = $state.raw<Aberto | null>(null);
  let so = $state<Degrau | null>(null);
  let indo = $state(false);
  onMount(() => {
    void f.olha();
    if (novo) pop = { q: 'convite' };
    const t = setInterval(() => void (document.hidden || f.olha()), 20_000);
    return () => clearInterval(t);
  });
  const recarrega = (): void => { void f.olha(); onmudou(); };
  const v = $derived(f.v);
  const parada = $derived(v ? dizParou(v.porta) : null);
  const esperam = $derived(Object.entries(v?.interesses ?? {}).sort((a, b) => b[1]! - a[1]!) as [AreaId, number][]);
  const topo = $derived(Math.max(1, v?.funil.abriu ?? 0));
  const visitas = $derived((v?.funil.visitas ?? []).filter((x) => !so || chegou(x) === so));
  /** Quantos ficaram em cada degrau: o maior é onde a página precisa melhorar. */
  const ficou = $derived(DEGRAUS.map((d, i) => (v ? v.funil[d] - (i < 7 ? v.funil[DEGRAUS[i + 1]!] : 0) : 0)));
  const pior = $derived(Math.max(1, ...ficou.slice(0, 5)));
  async function responde(p: Pedido, sim: boolean, de: Origem, sem_cobrar = false): Promise<void> {
    indo = true;
    try {
      const r = await pede<Feito | undefined>('POST', `/plataforma/abertura/pedidos/${p.id}/${sim ? 'aprovar' : 'recusar'}`, sem_cobrar ? { sem_cobrar } : {}, { repete: false });
      if (sim && r) pop = { q: 'convite', de, veio: r };
      else avisos.mostra('Saiu da fila. A pessoa não recebe nada.');
    } catch (e) {
      // A clínica entraria de graça. Quem aprova diz que é isso mesmo, ou liga a cobrança antes.
      if (ehErro(e, 'aprova_sem_cobrar')) pop = { q: 'semcobrar', de, p };
      else avisos.ruim(recado(e));
    }
    indo = false;
    recarrega();
  }
  async function corta(c: ConviteFeito): Promise<void> {
    try {
      await pede('DELETE', `/plataforma/abertura/convites/${c.id}`);
      avisos.mostra(`O link de ${c.para} parou de valer.`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
    recarrega();
  }
</script>

<Faixa>
  <button class="pilula" aria-label="Abrir sem convite: {v ? PORTA[v.porta.porta].t : ''}" disabled={!v} onclick={(e) => (pop = { q: 'porta', de: origemDe(e) })}>Sem convite: {v ? PORTA[v.porta.porta].t.toLowerCase() : ''}</button>
  {#if v && v.porta.porta !== 'fechada'}<span class="miudo">{parada ? 'Parada agora. ' : ''}Vende para {v.porta.areas.map((a) => SISTEMAS[a].nome.toLowerCase()).join(', ')}</span>{/if}
  <span class="cresce"></span>
  {#if manda}<button class="bt tinta" onclick={(e) => (pop = { q: 'convite', de: origemDe(e) })}>Criar convite</button>{/if}
</Faixa>
<div class="pagina-p">
  <Espera {f} n={5} />
  {#if v}
    {#if parada}<div class="parada surge" role="status"><div class="cresce"><b>{parada.t}</b><p>{parada.s}</p></div>{#if dono}{#if v.porta.parou === 'sem_como_pagar'}<a class="bt" href="#provedores">Ver a cobrança</a>{:else}<button class="bt" onclick={(e) => (pop = { q: 'porta', de: origemDe(e) })}>Abrir a porta</button>{/if}{/if}</div>{/if}
    <section aria-labelledby="funil">
      <div class="linha larga"><h2 id="funil">Do link à primeira consulta</h2><span class="miudo">Últimos {v.funil.dias} dias</span></div>
      <div class="funil" role="group" aria-label="Toque num degrau para ver quem parou nele">
        {#each DEGRAUS as d, i (d)}
          <button class={['sobe', { sim: so === d }]} style:--i={i} aria-pressed={so === d} onclick={() => (so = so === d ? null : d)}>
            <span class="nivel" aria-hidden="true"><i style:height="{Math.max(v.funil[d] ? 4 : 0, (v.funil[d] / topo) * 100)}%"></i></span>
            <b>{v.funil[d]}</b><span class="nome">{NOME[d]}</span><small class={{ pior: i < 5 && ficou[i] === pior && pior > 1 }}>{ficou[i]! > 0 && i < 7 ? `${ficou[i]} ${ficou[i] === 1 ? 'parou' : 'pararam'} aqui` : ''}</small>
          </button>
        {/each}
      </div>
    </section>

    {#if v.pedidos.length}<section aria-labelledby="fila"><h2 id="fila">Pediram para entrar</h2>
      <ul>{#each v.pedidos as p (p.id)}<li class="surge"><span class="cresce"><b>{p.clinica}</b><small>{p.nome}, {telefone(p.telefone)}. {SISTEMAS[p.area].nome}, {p.plano ? `plano ${planos.find((x) => x.id === p.plano)?.nome ?? p.plano}, ` : ''}{ha(p.em)}</small></span>{#if manda}<button class="bt" disabled={indo} onclick={() => responde(p, false, { x: 0, y: 0, w: 0, h: 0 })}>Recusar</button><button class="bt tinta" disabled={indo} onclick={(e) => responde(p, true, origemDe(e))}>Aprovar</button>{/if}</li>{/each}</ul></section>{/if}

    <div class="lado">
      <section aria-labelledby="quem"><div class="linha larga"><h2 id="quem">{so ? NOME[so] : 'Onde cada um está'}</h2>{#if so}<button class="bt solto" onclick={() => (so = null)}>Ver todos</button>{/if}</div>
        <ul>{#each visitas as x (x.id)}{const fala = $derived(chamado(x))}<li><span class="cresce"><b>{x.clinica ?? x.para ?? 'Sem convite'}</b><small>{x.area ? `${SISTEMAS[x.area].nome}, ` : ''}{ha(x.mexida_em)}</small></span><span class={['onde', { feito: x.passo > 5 && !x.a_pagar, falta: x.a_pagar }]}>{parou(x)}</span>{#if manda && fala}<a class="bt" href={fala.href} target="_blank" rel="noreferrer" aria-label="Chamar {x.clinica ?? x.para ?? x.pessoa} {fala.por}">Chamar</a>{/if}</li>
        {:else}<li class="nada">{so ? 'Ninguém parou aqui.' : 'Crie um convite e mande pelo WhatsApp. Cada passo da pessoa aparece aqui na hora.'}</li>{/each}</ul></section>
      <section aria-labelledby="teste"><h2 id="teste">Dias grátis</h2>
        <ul>{#each v.testes as t (t.id)}<li><span class="cresce"><button class="nome-c" onclick={() => onclinica(t.id)}>{t.nome}</button><small class={{ perto: t.dias <= 7 && t.situacao !== 'suspensa' }}>{dizTeste(t)}</small></span>{#if manda}<button class="bt" onclick={(e) => (pop = { q: 'teste', de: origemDe(e), t })}>Decidir</button>{/if}</li>
        {:else}<li class="nada">Nenhuma clínica nos dias grátis. O prazo não faz nada sozinho: ele aparece aqui e alguém decide.</li>{/each}</ul></section>
    </div>

    {#if esperam.length}<section aria-labelledby="esperam"><div class="linha larga"><h2 id="esperam">Querem ser avisados</h2>{#if manda}<button class="bt" onclick={(e) => (pop = { q: 'interesses', de: origemDe(e) })}>Ver os e-mails</button>{/if}</div><ul>{#each esperam as [a, n] (a)}<li><span class="cresce"><b>{SISTEMAS[a].nome}</b></span><span class="onde">{n === 1 ? '1 pessoa' : `${n} pessoas`}</span></li>{/each}</ul></section>{/if}

    <section aria-labelledby="convites"><h2 id="convites">Convites</h2>
      <ul>{#each v.convites as c (c.id)}<li class={{ fora: c.estado !== 'vale' }}><span class="cresce"><b>{c.para}</b><small>{dizConvite(c)}. {c.area ? SISTEMAS[c.area].nome : 'Profissão em aberto'}, {entradaDoConvite(c.teste_dias)}{c.quem ? `, por ${c.quem}` : ''}</small></span>{#if manda && c.estado === 'vale'}<button class="bt solto" onclick={(e) => (pop = { q: 'corta', de: origemDe(e), c })}>Cortar</button>{/if}</li>
      {:else}<li class="nada">Nenhum convite ainda.</li>{/each}</ul></section>
  {/if}
</div>

{#if pop?.q === 'convite'}<PopConvite {planos} de={pop.de} veio={pop.veio ?? null} onfecha={() => (pop = null)} onfeito={recarrega} />
{:else if pop?.q === 'porta' && v}<PopPorta porta={v.porta} {planos} areas={v.areas ?? []} manda={dono} de={pop.de} onfecha={() => (pop = null)} onmudou={recarrega} />
{:else if pop?.q === 'interesses'}<PopInteresses de={pop.de} onfecha={() => (pop = null)} onmudou={recarrega} />
{:else if pop?.q === 'teste'}<PopTeste t={pop.t} de={pop.de} onfecha={() => (pop = null)} onmudou={recarrega} />
{:else if pop?.q === 'semcobrar'}{const p = $derived(pop.p), de = $derived(pop.de)}<Pop titulo="{p.clinica} entraria sem pagar" sub="A cobrança está desligada, ou o plano está sem preço. Aprovando agora, o convite abre a clínica direto, e a mensalidade fica para vocês combinarem." {de} largura={380} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="pilha"><a class="bt tinta todo" data-foco href="#provedores" onclick={fecha}>Ligar a cobrança primeiro</a><button class="bt todo" disabled={indo} onclick={() => { void responde(p, true, de, true); fecha(); }}>Aprovar sem cobrar</button></div>{/snippet}</Pop>
{:else if pop?.q === 'corta'}{const c = $derived(pop.c)}<Pop titulo="Cortar o convite de {c.para}" sub="O link para de valer agora, e não volta. A clínica que já nasceu dele continua." de={pop.de} largura={340} onfecha={() => (pop = null)}>{#snippet children(fecha)}<button class="bt critico todo" data-foco onclick={() => { void corta(c); fecha(); }}>Cortar agora</button>{/snippet}</Pop>{/if}

<style>
  .parada {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 20px;
    margin-bottom: 24px;
    padding: 14px 16px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
  }
  .parada .cresce {
    min-width: 220px;
  }
  .parada b {
    font-weight: 600;
  }
  .parada p {
    color: var(--tinta-2);
  }
  section + section,
  section + .lado,
  .lado + section {
    margin-top: 28px;
  }
  h2 {
    font-size: 15px;
  }
  .funil {
    display: grid;
    grid-template-columns: repeat(8, minmax(0, 1fr));
    margin-top: 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .funil button {
    display: grid;
    align-content: start;
    gap: 1px;
    padding: 0 12px 12px;
    text-align: left;
    transition: background-color 160ms;
  }
  .funil button + button {
    border-left: 1px solid var(--linha);
  }
  .funil button:hover,
  .funil .sim {
    background: var(--nevoa);
  }
  .funil button:focus-visible {
    outline-offset: -2px;
  }
  /* O nível desce de degrau em degrau, como água passando de um vaso para o outro. */
  .nivel {
    display: flex;
    align-items: flex-end;
    height: 92px;
    margin: 0 -12px 10px;
    background: var(--nevoa);
  }
  .nivel i {
    width: 100%;
    background: color-mix(in srgb, var(--cor) 45%, #fff);
    transition: height 520ms var(--curva), background-color 200ms;
  }
  .sim .nivel i {
    background: var(--cor);
  }
  .funil b {
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.2;
    font-variant-numeric: tabular-nums;
  }
  .nome {
    font-size: 13px;
    font-weight: 550;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .funil small {
    min-height: 19px;
    font-size: 12.5px;
  }
  .pior,
  .perto {
    color: var(--atencao);
  }
  .lado {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 24px;
    align-items: start;
  }
  .lado section + section {
    margin-top: 0;
  }
  .lado h2 {
    min-height: var(--alvo);
    align-content: center;
  }
  ul {
    margin-top: 8px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    min-height: 58px;
    padding: 8px 14px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li .cresce {
    flex: 1 1 180px;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  li b,
  .nome-c {
    font-weight: 600;
  }
  @media (pointer: coarse) {
    /* O dedo alcança a linha inteira do nome, sem afastar as linhas. */
    .nome-c {
      min-width: 100%;
      margin: -11px 0;
      padding: 11px 0;
      text-align: left;
    }
  }
  li b {
    display: block;
  }
  .nome-c:hover {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  .onde {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .onde.falta {
    color: var(--atencao);
    font-weight: 550;
  }
  .onde.feito {
    color: var(--tinta);
    font-weight: 550;
  }
  .fora b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  .nada {
    color: var(--tinta-2);
  }
  @media (max-width: 1080px) {
    .lado {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  /* No celular o funil deita: um degrau por linha, com o nível enchendo por trás. */
  @media (max-width: 820px) {
    .funil {
      grid-template-columns: minmax(0, 1fr);
    }
    .funil button {
      grid-template-columns: 44px 1fr auto;
      align-items: center;
      gap: 8px;
      min-height: 46px;
      padding: 4px 14px;
    }
    .funil button + button {
      border-top: 1px solid var(--linha);
      border-left: 0;
    }
    .nivel {
      display: none;
    }
    .funil b {
      font-size: 17px;
    }
    .funil small {
      min-height: 0;
    }
  }
</style>
