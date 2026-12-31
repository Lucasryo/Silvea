<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { flip } from 'svelte/animate';
  import { crossfade, fade } from 'svelte/transition';
  import Caminho from '../comercial/Caminho.svelte';
  import Campanhas from '../comercial/Campanhas.svelte';
  import PopContato from '../comercial/PopContato.svelte';
  import PopFicha from '../comercial/PopFicha.svelte';
  import PopOrigem from '../comercial/PopOrigem.svelte';
  import { agora, mostraFone, MOTIVOS, PASSOS, porque } from '../comercial/regra';
  import type { Contato, DaOrigem, Passo, Quadro } from '../comercial/tipos';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem as Ponto } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** Quem procurou a clínica e ainda não veio. Marcou ou chegou: a agenda anda com o cartão sozinha. */
  type Parte = '' | 'origens' | 'campanhas';
  type Aberto = { q: 'contato'; id: Id; de: Ponto } | { q: 'ficha'; c: Contato | null; de: Ponto } | { q: 'origem'; o: DaOrigem; de: Ponto } | { q: 'motivo'; c: Contato; de: Ponto };
  const temQuadro = $derived(sessao.tem('novos_contatos'));
  /** Endereço guardado de uma parte que a clínica não tem mais abre a que ela tem. */
  const parte = $derived.by((): Parte => {
    const p = (rota.pedacos[1] ?? '') as Parte;
    return !temQuadro ? 'campanhas' : p === 'campanhas' && !sessao.tem('campanhas') ? '' : p;
  });
  let pop = $state<Aberto | null>(null);
  let filtro = $state('');
  let dias = $state(30);
  /** Quem já veio não pede nada: aparecem os últimos, e o resto abre no toque. */
  const CABE = 5;
  let todos = $state<Passo | null>(null);
  let leva = $state<Contato | null>(null);
  let sobre = $state<Passo | null>(null);
  const quadro = new Fonte<Quadro>(() => le('/contatos/quadro'));
  const origens = new Fonte<{ itens: DaOrigem[] }>(() => le(`/origens/resultado?de=${somaDias(sessao.hoje, 1 - dias)}&ate=${sessao.hoje}`));
  const busca = (): void => {
    if (!temQuadro) return;
    void quadro.busca();
    if (parte === 'origens') void origens.busca();
  };
  onMount(() => vigia(['contato', 'compromisso'], busca));
  $effect(() => {
    void [parte, dias];
    untrack(busca);
  });
  // Link de fora: /contatos?abre=id
  $effect(() => {
    const id = rota.parametros.get('abre');
    if (!id) return;
    pop = { q: 'contato', id, de: { x: innerWidth, y: 120, w: 0, h: 0 } };
    rota.vai('/contatos', true);
  });
  const chama = $derived(quadro.dado ? agora(quadro.dado, sessao.hoje) : []);
  const acha = $derived(filtro.trim().toLowerCase());
  const serve = (c: Contato): boolean => !acha || c.nome.toLowerCase().includes(acha) || (c.telefone ?? '').includes(acha.replace(/\D/g, '') || '\0') || (c.interesse ?? '').toLowerCase().includes(acha);
  const ABAS: { v: Parte; t: string }[] = $derived([...(temQuadro ? [{ v: '' as const, t: 'Quadro' }, { v: 'origens' as const, t: 'De onde vêm' }] : []), ...(sessao.tem('campanhas') ? [{ v: 'campanhas' as const, t: 'Campanhas' }] : [])]);
  const [sai, entra] = crossfade({ duration: 320, easing: (t) => 1 - Math.pow(1 - t, 4), fallback: (n) => fade(n, { duration: 140 }) });
  const parado = matchMedia('(prefers-reduced-motion: reduce)').matches;

  async function etapa(c: Contato, para: Contato['etapa'], motivo?: string): Promise<void> {
    const era = c.etapa;
    try {
      const n = await pede<Contato>('POST', `/contatos/${c.id}/etapa`, { versao: c.versao, etapa: para, motivo });
      await quadro.busca();
      avisos.mostra(para === 'perdido' ? `${c.nome} saiu da conversa.` : `${c.nome} voltou para a conversa.`, () => void pede('POST', `/contatos/${c.id}/etapa`, { versao: n.versao, etapa: era, motivo: c.motivo ?? undefined }).then(quadro.busca, (e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      avisos.ruim(recado(e));
      void quadro.busca();
    }
  }
  function solta(p: Passo, e: DragEvent): void {
    e.preventDefault();
    const c = leva;
    leva = sobre = null;
    if (!c || c.passo === p) return;
    const de = { x: e.clientX, y: e.clientY, w: 0, h: 0 };
    if (p === 'perdido') pop = { q: 'motivo', c, de };
    else if (p === 'novo' || p === 'conversa') void etapa(c, p);
    else if (p === 'marcou') pop = { q: 'contato', id: c.id, de };
    else avisos.mostra('Quem chega na clínica passa para cá sozinho.');
  }
</script>

<div class="pagina">
  <header class="ferramentas">
    <nav class="abas" aria-label="Partes de Contatos">{#each ABAS as a (a.v)}<a href="/contatos{a.v ? `/${a.v}` : ''}" aria-current={parte === a.v ? 'page' : undefined} {@attach liga}>{a.t}</a>{/each}</nav>
    <span class="cresce"></span>
    {#if !parte}
      <label class="acha"><Icone nome="busca" /><input type="search" placeholder="Achar no quadro" aria-label="Achar no quadro" bind:value={filtro} /></label>
      <button class="bt tinta" onclick={(e) => (pop = { q: 'ficha', c: null, de: origemDe(e) })}>Novo contato</button>
    {/if}
  </header>

  {#if parte === 'campanhas'}
    <Campanhas />
  {:else if parte === 'origens'}
    <div class="linha larga quebra"><p class="apoio">Cada faixa afina de quem falou para quem marcou e quem veio.</p>
      <span class="linha">{#each [30, 90, 180] as d (d)}<button class={['bt', { solto: dias !== d }]} aria-pressed={dias === d} onclick={() => (dias = d)}>{d} dias</button>{/each}</span></div>
    {#if origens.erro}<p class="erro" role="alert">{origens.erro} <button class="bt link" onclick={origens.busca}>Tentar de novo</button></p>{/if}
    {#if origens.dado}{#if origens.dado.itens.some((o) => o.contatos)}<Caminho itens={origens.dado.itens} onorigem={(o, de) => (pop = { q: 'origem', o, de })} />{:else}<Vazio titulo="Ninguém falou com a clínica neste período" texto="Registre quem liga ou manda mensagem, com a origem, e a conta aparece aqui." />{/if}{/if}
  {:else}
    {#if quadro.erro}<p class="erro" role="alert">{quadro.erro} <button class="bt link" onclick={quadro.busca}>Tentar de novo</button></p>{/if}
    {#if chama.length && !acha}
      <section class="fila" aria-label="Quem responder agora"><span class="linha"><i></i><b>{plural(chama.length, 'pessoa espera', 'pessoas esperam')} resposta</b></span>
        {#each chama.slice(0, 5) as c (c.id)}{const p = $derived(porque(c, sessao.hoje, sessao.agora, sessao.fuso))}
          <button onclick={(e) => (pop = { q: 'contato', id: c.id, de: origemDe(e) })}><b>{c.nome}</b><small class={{ tarde: p.tarde }}>{p.t}</small></button>{/each}
      </section>
    {/if}
    {#if quadro.dado}
      <div class="quadro">
        {#each PASSOS as p (p.v)}
          {const col = $derived(quadro.dado.colunas.find((c) => c.passo === p.v))}
          {const achados = $derived((col?.itens ?? []).filter(serve))}
          {const longa = $derived((p.v === 'veio' || p.v === 'perdido') && !acha && achados.length > CABE + 1)}
          {const curta = $derived(longa && todos !== p.v)}
          {const itens = $derived(curta ? achados.slice(0, CABE) : achados)}
          <section class={{ sobre: sobre === p.v, sai: p.v === 'perdido' }} aria-label={p.t} ondragover={(e) => { if (leva) { e.preventDefault(); sobre = p.v; } }} ondragleave={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) sobre = null; }} ondrop={(e) => solta(p.v, e)}>
            <header><h2>{p.t}</h2><span>{col?.quantos ?? 0}</span>{#if col?.valor}<small>{reais(col.valor)}</small>{/if}</header>
            <ul>
              {#each itens as c (c.id)}
                {const pq = $derived(porque(c, sessao.hoje, sessao.agora, sessao.fuso))}
                <li animate:flip={{ duration: parado ? 0 : 260 }} in:entra={{ key: c.id, duration: parado ? 0 : 320 }} out:sai={{ key: c.id, duration: parado ? 0 : 320 }}>
                  <button draggable="true" class={{ levando: leva?.id === c.id }} ondragstart={(e) => { leva = c; e.dataTransfer?.setData('text/plain', c.nome); }} ondragend={() => (leva = sobre = null)} onclick={(e) => (pop = { q: 'contato', id: c.id, de: origemDe(e) })}>
                    <span class="linha"><Rosto nome={c.nome} t={26} /><b class="cresce corta">{c.nome}</b></span>
                    <span class="linha"><small class="cresce corta">{c.interesse ?? mostraFone(c.telefone)}</small>{#if c.valor}<em>{reais(c.valor)}</em>{/if}</span>
                    <span class="pe"><span class={{ tarde: pq.tarde }}>{pq.t}</span>{#if c.origem}<span>{c.origem.nome}</span>{/if}</span>
                  </button>
                </li>
              {:else}<li class="nada">{acha ? 'Ninguém com este nome aqui.' : p.vazio}</li>{/each}
            </ul>
            {#if longa}<button class="bt solto todo" aria-expanded={!curta} onclick={() => (todos = curta ? p.v : null)}>{curta ? `Mostrar mais ${achados.length - CABE}` : 'Mostrar menos'}</button>{/if}
            {#if !curta && col && col.quantos > col.itens.length}<p class="miudo">Mostrando {col.itens.length} de {col.quantos}. Procure pelo nome para achar os outros.</p>{/if}
          </section>
        {/each}
      </div>
      <p class="apoio">O valor é o preço do que a pessoa procura. No alto de cada coluna, a soma.</p>
    {/if}
  {/if}
</div>

{#if pop?.q === 'contato'}
  <PopContato id={pop.id} de={pop.de} onfecha={() => (pop = null)} onmudou={quadro.busca} onedita={(c, de) => (pop = { q: 'ficha', c, de })} />
{:else if pop?.q === 'ficha'}
  <PopFicha c={pop.c} de={pop.de} onfecha={() => (pop = null)} onabre={(id) => (pop = { q: 'contato', id, de: { x: innerWidth, y: 120, w: 0, h: 0 } })} onpronto={(c, novo) => { void quadro.busca(); if (novo) pop = { q: 'contato', id: c.id, de: { x: innerWidth, y: 120, w: 0, h: 0 } }; }} />
{:else if pop?.q === 'origem'}
  <PopOrigem o={pop.o} de={pop.de} onfecha={() => (pop = null)} onmudou={origens.busca} />
{:else if pop?.q === 'motivo'}
  {const c = $derived(pop.c)}
  <Pop titulo="Por que {c.nome} desistiu?" sub="Ajuda a saber onde a clínica perde gente." de={pop.de} largura={300} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<div class="motivos">{#each MOTIVOS as m, i (m)}<button data-foco={i === 0 || undefined} onclick={() => { fecha(); void etapa(c, 'perdido', m); }}>{m}</button>{/each}</div>{/snippet}
  </Pop>
{/if}

<style>
  .pagina {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 14px;
    padding-top: 0;
  }
  .ferramentas {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 54px;
    margin: 0 -24px;
    padding: 0 24px;
    border-bottom: 1px solid var(--linha);
  }
  @media (max-width: 900px) {
    .ferramentas {
      margin: 0 -16px;
      padding: 0 16px;
    }
  }
  .abas {
    align-self: stretch;
    border: 0;
  }
  .acha {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 210px;
    height: var(--alvo);
    padding: 0 10px;
    border-radius: var(--r);
    background: var(--bandeja);
    color: var(--tinta-3);
  }
  .acha input {
    width: 100%;
    border: 0;
    background: none;
    outline: none;
    color: var(--tinta);
  }
  .acha:focus-within {
    box-shadow: 0 0 0 2px var(--cor);
  }
  .fila {
    display: flex;
    align-items: stretch;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow-x: auto;
    scrollbar-width: none;
  }
  .fila > span {
    flex: none;
    gap: 9px;
    padding: 0 18px;
  }
  .fila i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ambar);
    animation: bate 1.8s ease-in-out infinite alternate;
  }
  @keyframes bate {
    to {
      box-shadow: 0 0 0 4px rgb(249 181 43 / 0.28);
    }
  }
  .fila button {
    flex: 1 1 160px;
    min-width: 150px;
    padding: 8px 14px;
    border-left: 1px solid var(--linha);
    line-height: 1.35;
    text-align: left;
    transition: background-color 140ms;
  }
  .fila button:hover {
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .tarde {
    color: var(--atencao);
    font-weight: 550;
  }
  .quadro {
    display: grid;
    grid-template-columns: repeat(5, minmax(196px, 1fr));
    gap: 10px;
    overflow-x: auto;
    align-items: stretch;
    min-height: calc(100dvh - 240px);
  }
  .quadro > section {
    min-width: 0;
    padding: 0 6px 8px;
    border-radius: var(--r-g);
    background: var(--bandeja);
    transition: background-color 160ms, box-shadow 160ms;
  }
  .quadro > .sobre {
    background: var(--suave);
    box-shadow: inset 0 0 0 1.5px var(--cor);
  }
  .quadro header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 7px;
    min-height: 40px;
    padding: 4px 8px;
  }
  h2 {
    font-size: 13px;
    white-space: nowrap;
  }
  .quadro header > span {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .quadro header small {
    margin-left: auto;
    white-space: nowrap;
  }
  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  li button {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 5px;
    width: 100%;
    padding: 10px 11px;
    border: 1px solid var(--linha);
    border-radius: 10px;
    background: var(--papel);
    box-shadow: var(--sombra-p);
    text-align: left;
    cursor: grab;
    transition: transform 180ms var(--curva), box-shadow 180ms, border-color 180ms;
  }
  li button:hover {
    border-color: var(--linha-forte);
    transform: translateY(-1px);
    box-shadow: var(--sombra);
  }
  .levando {
    opacity: 0.4;
  }
  li .linha {
    gap: 8px;
    min-width: 0;
  }
  em {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-style: normal;
  }
  .pe {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 8px;
    color: var(--tinta-3);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .sai li button {
    background: transparent;
    box-shadow: none;
  }
  .nada {
    padding: 10px 8px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .miudo {
    padding: 8px;
  }
  .motivos {
    display: grid;
  }
  .motivos button {
    min-height: var(--alvo-g);
    padding: 0 10px;
    border-radius: var(--r);
    text-align: left;
  }
  .motivos button:hover {
    background: var(--nevoa);
  }
  @media (max-width: 760px) {
    .ferramentas {
      flex-wrap: wrap;
      margin: 0 -16px;
      padding: 0 16px 10px;
    }
    .abas {
      flex-basis: 100%;
      height: 46px;
    }
    .ferramentas > .cresce {
      display: none;
    }
    .acha {
      flex: 1;
      order: 2;
    }
    .ferramentas .tinta {
      order: 3;
    }
    .quadro {
      grid-template-columns: repeat(5, 82vw);
      align-items: start;
      min-height: 0;
      scroll-snap-type: x mandatory;
    }
    .quadro > section {
      scroll-snap-align: start;
    }
  }
</style>
