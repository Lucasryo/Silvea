<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ehErro, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { alta, diaFalado, duracao, hora, partes, SEMANA, somaDias, diaDaSemana, MESES } from '../nucleo/tempo';
  import { lista, plural } from '../nucleo/texto';
  import type { Clinica, Dia, Id, Instante } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import Guarda from './Guarda.svelte';
  import { porDia, porTurno, type DiaLivre, type Hora, type Vaga } from './marca';
  import { chama, insiste } from './porta';
  import { quem } from './respostas';
  import { tela } from './tela.svelte';
  import type { Marcar } from './tipos';

  /**
   * O paciente marca sozinho. Cada dia é uma linha com os espaços livres no lugar deles, para ver de relance onde há
   * vaga antes de abrir. A hora tocada cresce até virar a consulta.
   */
  /** O horário que a pessoa está soltando, e os que ela já soltou e ainda podem voltar. */
  let solta = $state<Id | null>(null);
  let soltos = $state<Id[]>([]);
  const { clinica, nome, inicial }: { clinica: Clinica; nome: string; inicial: Marcar } = $props();
  // svelte-ignore state_referenced_locally
  const hoje = partes(Date.now(), clinica.fuso).dia;
  // svelte-ignore state_referenced_locally
  let marcados = $state.raw(inicial.marcados);
  // svelte-ignore state_referenced_locally
  let tipo = $state.raw(inicial.tipos.length === 1 ? inicial.tipos[0]! : null);
  let com = $state<Id | null>(null);
  let dias = $state.raw<DiaLivre[]>([]);
  let proximo = $state<Dia | null>(null);
  let aberto = $state<Dia | null>(null);
  let buscando = $state(false);
  let escolha = $state.raw<{ h: Hora; dia: Dia; quem: Id; id: Id } | null>(null);
  let feito = $state.raw<{ id: Id; inicio: Instante; quem: string } | null>(null);
  let indo = $state(false);
  let erro = $state('');
  let grande = $state<HTMLElement>();
  let titulo = $state<HTMLElement>();
  let vez = 0;
  /** Ninguém marca para depois de 60 dias. */
  const LONGE = 60;
  const FIM = somaDias(hoje, LONGE);
  const nomeDe = (id: Id): string => tipo?.profissionais.find((p) => p.id === id)?.nome ?? '';
  $effect(() => tela.agua(feito ? 1.06 : escolha ? 0.44 : tipo ? 0.12 : 0.2));

  /** Olha a semana e, se ela tem pouco, o resto do prazo de uma vez: agenda cheia não vira tela vazia nem nove esperas. */
  async function busca(de: Dia, junta = false): Promise<void> {
    const eu = ++vez;
    if (!junta) [dias, aberto] = [[], null];
    buscando = true;
    erro = '';
    let ate: Dia | null = de;
    let n = 7;
    const antes = dias.length;
    try {
      while (ate && dias.length < antes + 3) {
        const d: Dia = ate;
        const r = await insiste(() => chama<{ itens: Vaga[] }>('POST', '/vagas', { tipo_id: tipo!.id, ...(com && { profissional_id: com }), de: d, ...(n !== 7 && { dias: n }) }), (e) => (tela.semRede = e));
        if (eu !== vez) return;
        const p = porDia(r.itens, clinica.fuso);
        dias = [...dias, ...p.dias];
        aberto ??= p.dias[0]?.dia ?? null;
        ate = p.continua ?? somaDias(d, n);
        n = p.continua ? 7 : LONGE - 6;
        if (ate > FIM) ate = null;
      }
      proximo = ate;
    } catch (e) {
      if (eu === vez) erro = recado(e);
    }
    if (eu === vez) buscando = false;
  }
  async function escolheTipo(t: Marcar['tipos'][number] | null): Promise<void> {
    tipo = t;
    com = null;
    erro = '';
    if (t) void busca(hoje);
    await tick();
    scrollTo(0, 0);
    titulo?.focus();
  }
  async function toca(h: Hora, dia: Dia, e: MouseEvent): Promise<void> {
    const de = (e.currentTarget as HTMLElement).getBoundingClientRect();
    escolha = { h, dia, quem: h.quem[0]!, id: uuid7() };
    erro = '';
    await tick();
    scrollTo(0, 0);
    if (!grande) return;
    grande.focus({ preventScroll: true });
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const a = grande.getBoundingClientRect();
    grande.animate([{ transform: `translate(${de.left + 14 - a.left}px, ${de.top + de.height / 2 - a.top - a.height / 2}px) scale(.38)` }, { transform: 'none' }], { duration: 520, easing: 'cubic-bezier(.22,1,.36,1)' });
  }
  async function marca(): Promise<void> {
    if (!escolha || !tipo || indo) return;
    const c = escolha;
    indo = true;
    erro = '';
    try {
      const r = await insiste(() => chama<{ id: Id; inicio: Instante }>('POST', '/agendar', { id: c.id, tipo_id: tipo!.id, profissional_id: c.quem, inicio: c.h.inicio }), (e) => (tela.semRede = e));
      feito = { id: r.id, inicio: r.inicio, quem: nomeDe(c.quem) };
      marcados = [...marcados, { id: r.id, inicio: r.inicio, tipo: tipo.nome, profissional: feito.quem }].sort((a, b) => Date.parse(a.inicio) - Date.parse(b.inicio));
      navigator.vibrate?.([30, 50, 30]);
      scrollTo(0, 0);
    } catch (e) {
      const perdeu = ehErro(e, 'horario_ocupado');
      if (perdeu) {
        escolha = null;
        await busca(hoje);
        if (dias.some((d) => d.dia === c.dia)) aberto = c.dia;
      }
      erro = recado(e);
    }
    indo = false;
  }
  async function responde(m: Marcar['marcados'][number], resposta: 'nao_vou' | 'vou'): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await insiste(() => chama('POST', '/presenca', { compromisso_id: m.id, resposta }), (e) => (tela.semRede = e));
      soltos = resposta === 'vou' ? soltos.filter((x) => x !== m.id) : [...soltos, m.id];
      solta = null;
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  onMount(() => void (tipo && busca(hoje)));

  /** O dia da clínica, das 7 às 20: o bastante para comparar um dia com o outro. */
  const lugar = (min: number): number => Math.max(0, Math.min(100, ((min - 420) / 780) * 100));
  const antes = $derived(marcados.filter((m) => m.id !== feito?.id));
  const falado = (d: Dia): string => alta(diaFalado(d, hoje));
</script>

{#snippet volta(m: Marcar['marcados'][number])}{const p = $derived(partes(m.inicio, clinica.fuso))}
    {#if soltos.includes(m.id)}<p class="sobe" role="status">Desmarcado. <button class="bt link" disabled={indo} onclick={() => responde(m, 'vou')}>Mudei de ideia, eu vou</button></p>
    {:else if solta === m.id}<div class="sai sobe" role="group" aria-label="Desmarcar {falado(p.dia).toLowerCase()}, {hora(p.min)}"><button class="bt cresce" disabled={indo} onclick={() => responde(m, 'nao_vou')}>{indo ? 'Avisando' : 'Sim, desmarcar'}</button><button class="bt link" onclick={() => (solta = null)}>Deixar como está</button></div>
    {:else}<button class="bt link" onclick={() => (solta = m.id)}>Desmarcar</button>{/if}{/snippet}
{#snippet marcado(m: Marcar['marcados'][number])}{const p = $derived(partes(m.inicio, clinica.fuso))}<li><b>{falado(p.dia)}, {hora(p.min)}</b><span class="apoio">{m.tipo}, com {quem(m.profissional)}</span>{@render volta(m)}</li>{/snippet}

{#if feito && tipo}
  {const p = $derived(partes(feito.inicio, clinica.fuso))}
  {const novo = $derived(marcados.find((m) => m.id === feito?.id))}
  {const saiu = $derived(soltos.includes(feito.id))}
  <div class="corpo claro" role="status">
    <div class="sobe"><p class="diz">{saiu ? 'Desmarcado' : 'Marcado'}, {nome}.</p><h1 class={['grande', { saiu }]}>{falado(p.dia)}, {hora(p.min)}</h1><p class="diz">{tipo.nome}, com {quem(feito.quem)}. A {clinica.nome} já sabe.</p>{#if novo}{@render volta(novo)}{/if}</div>
    {#if tipo.preparo && !saiu}<p class="preparo sobe" style:--i={2}><b>Para esse dia</b>{tipo.preparo}</p>{/if}
    {#if antes.length}<section class="sobe" style:--i={3} aria-labelledby="t-antes"><h2 id="t-antes">Você também tem</h2>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<ul>{#each antes as m (m.id)}{@render marcado(m)}{/each}</ul></section>{/if}
    {#if !saiu}<div class="chao sobe" style:--i={3}><Guarda id={feito.id} inicio={feito.inicio} min={tipo.duracao_min} titulo="{tipo.nome} na {clinica.nome}" nota={[`Com ${feito.quem}.`, tipo.preparo].filter(Boolean).join(' ')} /><p class="apoio">Se precisar mudar, abra este mesmo endereço.</p></div>{/if}
  </div>
{:else if escolha && tipo}
  <div class="corpo">
    <button class="bt link volta" onclick={() => (escolha = null)}><Icone nome="esq" />Ver outros horários</button>
    <div><p class="diz">{falado(escolha.dia)}</p><h1 class="hora" tabindex="-1" bind:this={grande}>{hora(escolha.h.min)}</h1><p class="diz sobe">{tipo.nome}, {duracao(tipo.duracao_min)}{escolha.h.quem.length === 1 ? `, com ${quem(nomeDe(escolha.quem))}` : ''}</p></div>
    {#if escolha.h.quem.length > 1}
      <div class="sobe" style:--i={1}><h2 id="t-quem">Com quem?</h2><div class="fichas" role="radiogroup" aria-labelledby="t-quem">{#each escolha.h.quem as q (q)}<button class="op" role="radio" aria-checked={escolha.quem === q} onclick={() => (escolha = { ...escolha!, quem: q })}>{nomeDe(q)}</button>{/each}</div></div>
    {/if}
    {#if tipo.preparo}<p class="preparo sobe" style:--i={2}><b>Para esse dia</b>{tipo.preparo}</p>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="chao sobe" style:--i={3}><button class="bt tinta todo" disabled={indo} onclick={marca}>{indo ? 'Marcando' : 'Marcar este horário'}</button></div>
  </div>
{:else if tipo}
  <div class="corpo">
    {#if inicial.tipos.length > 1}<button class="bt link volta" onclick={() => escolheTipo(null)}><Icone nome="esq" />{tipo.nome}, {duracao(tipo.duracao_min)}</button>{/if}
    <h1 bind:this={titulo} tabindex="-1">{nome}, que dia é bom?</h1>
    {#if tipo.profissionais.length > 1}<div class="fichas" role="radiogroup" aria-label="Com quem">{#each [{ id: null, nome: 'Tanto faz' }, ...tipo.profissionais] as p (p.id)}<button class="op" role="radio" aria-checked={com === p.id} onclick={() => { com = p.id; void busca(hoje); }}>{p.nome}</button>{/each}</div>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <ol>
      {#each dias as d, i (d.dia)}
        {const on = $derived(aberto === d.dia)}
        <li class="dia sobe" style:--i={i % 5}>
          <button class="topo" aria-expanded={on} onclick={() => (aberto = on ? null : d.dia)}>
            <span class="data"><b>{Number(d.dia.slice(8))}</b><span>{SEMANA[diaDaSemana(d.dia)]!.slice(0, 3)}</span></span>
            <span class="cresce"><span class="qual">{d.dia <= somaDias(hoje, 1) ? falado(d.dia) : MESES[Number(d.dia.slice(5, 7)) - 1]}<em>{plural(d.horas.length, 'horário', 'horários')}</em></span>
              <span class="faixa" aria-hidden="true">{#each d.horas as h (h.min)}<i style:left="{lugar(h.min)}%" style:width="{(tipo.duracao_min / 780) * 100}%"></i>{/each}</span></span>
          </button>
          {#if on}
            <div class="horas">{#each porTurno(d.horas) as [n, l] (n)}<div role="group" aria-label="{n} de {falado(d.dia).toLowerCase()}"><span class="miudo">{n}</span><div class="grade">{#each l as h, k (h.min)}<button class="op cai" style:--i={k} onclick={(e) => toca(h, d.dia, e)}>{hora(h.min)}</button>{/each}</div></div>{/each}</div>
          {/if}
        </li>
      {/each}
    </ol>
    {#if buscando}<p class="olhando" role="status"><Gota t={24} />Olhando a agenda</p>
    {:else if !dias.length && !erro}<p class="diz">Não há horário livre nos próximos dois meses{com ? `, com ${quem(nomeDe(com))}` : ''}. A {clinica.nome} pode encaixar você: fale com a recepção.</p>
    {:else if proximo}<button class="bt todo" onclick={() => busca(proximo!, true)}>Ver mais dias</button>{/if}
  </div>
{:else}
  <div class="corpo">
    <div class="sobe"><h1 bind:this={titulo} tabindex="-1">{inicial.tipos.length ? `${nome}, vamos marcar.` : `Oi, ${nome}.`}</h1><p class="diz">{inicial.tipos.length ? 'O que você precisa?' : `Agora não dá para marcar por aqui. Fale com a ${clinica.nome}.`}</p></div>
    <div class="tipos">{#each inicial.tipos as t, i (t.id)}<button class="op sobe" style:--i={i + 1} onclick={() => escolheTipo(t)}><span><b>{t.nome}</b><span class="apoio">{duracao(t.duracao_min)}, com {t.profissionais.length > 3 ? plural(t.profissionais.length, 'profissional', 'profissionais') : lista(t.profissionais.map((p) => p.nome)).replace(/ e (?=[^ ]+ [^,]*$)/, ' ou ')}</span></span></button>{/each}</div>
    {#if marcados.length}<section class="sobe" style:--i={4} aria-labelledby="t-ja"><h2 id="t-ja">Já está marcado</h2>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<ul>{#each marcados as m (m.id)}{@render marcado(m)}{/each}</ul></section>{/if}
  </div>
{/if}

<style>
  b {
    font-weight: 600;
  }
  .tipos,
  ol,
  ul {
    display: grid;
    gap: 10px;
  }
  .tipos .op {
    padding-block: 0.8em;
  }
  .tipos b,
  .tipos .apoio,
  ul b,
  ul .apoio {
    display: block;
  }
  .tipos .apoio {
    font-weight: 400;
  }
  ul {
    margin-top: 8px;
  }
  ul li {
    padding: 12px 0;
    border-top: 1px solid var(--linha-forte);
  }
  ul .link {
    margin-left: -12px;
  }
  .sai {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }
  .volta {
    align-self: flex-start;
    margin: -14px 0 -8px -12px;
    gap: 4px;
  }
  .hora {
    width: max-content;
    font-size: 5.4em;
    letter-spacing: -0.05em;
    line-height: 1.05;
    font-variant-numeric: tabular-nums;
    transform-origin: 0 50%;
  }
  .preparo {
    padding: 14px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    color: var(--tinta);
  }
  .preparo b {
    display: block;
  }
  .fichas {
    margin-top: 8px;
  }
  .dia {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    overflow: clip;
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 16px;
    width: 100%;
    min-height: 4.2em;
    padding: 10px 16px;
    text-align: left;
  }
  .data {
    display: grid;
    justify-items: center;
    width: 2.4em;
    line-height: 1.15;
  }
  .data b {
    font-size: 1.6em;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  .data span,
  .qual {
    font-size: 0.88em;
  }
  .qual {
    display: flex;
    justify-content: space-between;
  }
  .qual em {
    font-style: normal;
    color: var(--tinta-2);
  }
  .faixa {
    position: relative;
    display: block;
    height: 8px;
    margin-top: 8px;
    border-radius: 4px;
    background: var(--bandeja);
    overflow: hidden;
  }
  .faixa i {
    position: absolute;
    inset-block: 0;
    background: var(--cor);
    box-shadow: inset -1.5px 0 #fff;
  }
  .horas {
    display: grid;
    gap: 14px;
    padding: 4px 16px 18px;
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(4.6em, 1fr));
    gap: 8px;
    margin-top: 6px;
  }
  .grade .op {
    justify-content: center;
    min-height: 48px;
    padding: 0;
    font-variant-numeric: tabular-nums;
  }
  .cai {
    animation: sobe 300ms calc(var(--i) * 22ms) var(--curva) backwards;
  }
  .olhando {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 20px 0;
  }
  /* Sobre o âmbar do "Marcado", o link é da cor do texto. */
  .claro .bt.link { color: inherit; padding-inline: 0; }
  .saiu { text-decoration: line-through; text-decoration-thickness: 3px; }
</style>
