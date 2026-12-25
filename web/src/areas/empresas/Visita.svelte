<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  import { slide } from 'svelte/transition';
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCurto } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Data from '../../pecas/novas/Data.svelte';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import Cita from '../../vigilancia/Cita.svelte';
  import QuemQuando from './QuemQuando.svelte';
  import { DIZ, dizPrazo, falta, gente, itensDe, mudou, proximo } from './regra';
  import type { Pendencia, Resposta, Vale } from './tipos';
  import { Vistoria } from './visita.svelte';

  /**
   * A visita anda sozinha: um item grande no meio da tela, os outros em volta, e os três botões parados onde o polegar já
   * está. Respondeu, o próximo sobe para o lugar. A prancheta não rola, quem rola é o roteiro.
   */
  const { id }: { id: Id } = $props();
  // svelte-ignore state_referenced_locally
  const x = new Vistoria(id);
  let vez = $state<string | null>(null);
  let digita = $state(false);
  let partes = $state.raw<Origem | null>(null);
  let fecha = $state.raw<Origem | null>(null);
  let certeza = $state(false);
  /** O que o "não existe aqui" da parte inteira marcou, para voltar atrás num toque. */
  let lote = $state.raw<{ parte: string; itens: string[] } | null>(null);
  const v = $derived(x.v);
  const c = $derived(x.conta);
  const aberta = $derived(v?.situacao === 'rascunho');
  const grupoDe = $derived(new Map((v?.roteiro.grupos ?? []).flatMap((g) => g.itens.map((i) => [i.id, g] as const))));
  const aqui = $derived((vez && grupoDe.get(vez)) || v?.roteiro.grupos.at(-1));
  const somaAqui = $derived(c?.por_grupo.find((g) => g.id === aqui?.id));
  const nomes = $derived(gente(x.r, v?.pendencias ?? [], []));
  const presa = $derived(new Map((v?.pendencias ?? []).filter((p) => p.situacao === 'aberta' && p.item_id && p.visita_id !== id).map((p) => [p.item_id!, p])));
  const respondidas = $derived(c ? x.ids.length - c.sem_resposta : 0);
  const ESTADO = { salvo: 'Guardado', salvando: 'Guardando', sem_conexao: 'Sem internet, guardado aqui', conflito: 'Juntando com o outro aparelho', recusado: 'Não foi guardado' };

  onMount(() => {
    void x.busca();
    // A tela que apaga no meio do item é a pior parte de quem está em pé. Aparelho que não deixa segue como está.
    let luz: { release(): Promise<void> } | undefined;
    let saiu = false;
    const acende = (): void => {
      if (!document.hidden) navigator.wakeLock?.request('screen').then((l) => { if (saiu) void l.release(); else luz = l; }, () => {});
    };
    acende();
    document.addEventListener('visibilitychange', acende);
    return () => {
      saiu = true;
      void luz?.release();
      document.removeEventListener('visibilitychange', acende);
    };
  });
  onDestroy(() => x.larga());
  /** Abre no primeiro sem resposta: quem volta depois continua de onde parou. */
  let abriu = false;
  $effect(() => {
    if (!v || abriu || !aberta) return;
    abriu = true;
    untrack(() => {
      const p = x.ids.find((i) => !x.r[i]) ?? null;
      vez = p;
      if (p && p !== x.ids[0]) void centra(p, false);
    });
  });
  /**
   * Leva o item para o meio do que sobra entre o topo e os botões. Vai de quadro em quadro porque o cartão anterior fecha ao
   * mesmo tempo: medir uma vez só parava no lugar errado. Pôs o dedo na tela, a tela é da pessoa.
   */
  let quadro = 0;
  const solta = (): void => cancelAnimationFrame(quadro);
  async function centra(item: string, suave = true): Promise<void> {
    await tick();
    solta();
    const liso = suave && !prefersReducedMotion.current;
    const fim = performance.now() + (liso ? 620 : 0);
    let antes = performance.now();
    const passo = (agora: number): void => {
      const no = document.querySelector(`[data-item="${item}"]`)?.getBoundingClientRect();
      if (!no) return;
      const alto = (document.querySelector('.topo-da-visita')?.getBoundingClientRect().bottom ?? 0) + 10;
      const doca = document.querySelector('.doca')?.getBoundingClientRect();
      const baixo = (doca?.height ? doca.top : innerHeight) - 10;
      const falta = no.height > baixo - alto ? no.top - alto : no.top + no.height / 2 - (alto + baixo) / 2;
      scrollBy({ top: liso ? falta * (1 - Math.exp(-Math.max(8, agora - antes) / 80)) : falta, behavior: 'instant' });
      antes = agora;
      if (agora < fim) quadro = requestAnimationFrame(passo);
    };
    passo(antes);
  }
  function vai(item: string | null): void {
    vez = item;
    if (item) void centra(item);
    else void tick().then(() => document.querySelector('#fim-da-visita')?.scrollIntoView({ block: 'center', behavior: prefersReducedMotion.current ? 'auto' : 'smooth' }));
  }
  function responde(item: string, q: Vale): void {
    vez = item;
    lote = null;
    navigator.vibrate?.(q === 'nao' ? [12, 40, 12] : 12);
    const era = x.r[item]?.vale;
    x.responde(item, { vale: q });
    // O que ficou certo com pendência aberta pede uma palavra antes de seguir: quem resolve é gente.
    if (q === 'nao' || (q === 'sim' && presa.has(item)) || era) return void centra(item);
    setTimeout(() => vez === item && vai(proximo(x.ids, x.r, item)), prefersReducedMotion.current ? 0 : 240);
  }
  const segue = (item: string): void => vai(proximo(x.ids, x.r, item));
  function resto(g: { id: string; itens: { id: string }[] }): void {
    const itens = g.itens.filter((i) => !x.r[i.id]).map((i) => i.id);
    for (const i of itens) x.responde(i, { vale: 'nao_se_aplica' });
    lote = { parte: g.id, itens };
    vai(proximo(x.ids, x.r, g.itens.at(-1)!.id));
  }
  function desfaz(): void {
    const itens = lote!.itens;
    x.tira(itens);
    lote = null;
    vai(itens[0] ?? null);
  }
  async function acertou(p: Pendencia): Promise<void> {
    try {
      x.trocaPendencia(await pede<Pendencia>('PATCH', `/empresas/pendencias/${p.id}`, { versao: p.versao, situacao: 'resolvida' }, { repete: true }));
      avisos.mostra('Pendência acertada');
      if (vez) segue(vez);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  async function apaga(): Promise<void> {
    if (!certeza) return void (certeza = true);
    try {
      const casa = v!.empresa.id;
      await x.apaga();
      avisos.mostra('Visita apagada');
      rota.vai(`/empresas/${casa}`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  function tecla(e: KeyboardEvent): void {
    const no = e.target as HTMLElement;
    if (!aberta || !vez || fecha || partes || e.ctrlKey || e.metaKey || e.altKey || no.closest?.('input, textarea, select, [contenteditable], [role="dialog"]')) return;
    const q = ({ 1: 'sim', 2: 'nao', 3: 'nao_se_aplica' } as Record<string, Vale>)[e.key];
    const i = x.ids.indexOf(vez);
    if (q) responde(vez, q);
    else if (e.key === 'ArrowDown' && x.ids[i + 1]) vai(x.ids[i + 1]!);
    else if (e.key === 'ArrowUp' && i > 0) vai(x.ids[i - 1]!);
    else return;
    e.preventDefault();
  }
  const curta = (r: Resposta | null): string => (!r ? 'Sem resposta' : [DIZ[r.vale], r.nota, r.quem, r.ate && diaCurto(r.ate)].filter(Boolean).join(', '));
  const diz = $derived(new Map(v ? itensDe(v.roteiro).map((i) => [i.id, i.texto]) : []));
  const conta = (s: { sim: number; nao: number; sem_resposta: number }): string =>
    [s.sem_resposta ? `${s.sem_resposta === 1 ? 'falta' : 'faltam'} ${s.sem_resposta}` : '', s.nao ? `${s.nao} a acertar` : '', s.sim ? `${s.sim} ${s.sim === 1 ? 'certo' : 'certos'}` : ''].filter(Boolean).join(', ') || 'não se aplica';
  const ESCOLHAS: Vale[] = ['nao', 'nao_se_aplica', 'sim'];
</script>

<svelte:window onwheel={solta} ontouchstart={solta} ononline={() => x.acorda()} onkeydown={tecla} />

{#snippet escolhas(item: string)}
  {#each ESCOLHAS as q (q)}<button class={['voto', q]} aria-pressed={x.r[item]?.vale === q} onclick={() => responde(item, q)}>{DIZ[q]}</button>{/each}
{/snippet}

{#if !v}
  <div class="pagina pilha">{#if x.erro}<p class="erro" role="alert">{x.erro} <button class="bt link" onclick={() => x.busca()}>Tentar de novo</button></p><div><button class="bt" onclick={() => rota.vai('/empresas')}>Voltar às empresas</button></div>{:else}<Osso n={7} alto={52} />{/if}</div>
{:else if !aberta}{#await import('./Fechada.svelte') then { default: Fechada }}<Fechada v={x.v!} antes={x.antes} sobras={x.sobras} />{/await}
{:else if c}
  <div class="topo topo-da-visita sem-papel">
    <button class="bt solto volta" onclick={() => rota.vai(`/empresas/${v.empresa.id}`)}><Icone nome="esq" /><span class="corta">{v.empresa.nome}</span></button>
    <span class="cresce"></span>
    <span class={['estado', x.estado]} role="status">{#if x.estado === 'sem_conexao'}<Icone nome="semrede" />{/if}{x.semGaveta && x.estado !== 'salvo' ? 'Sem guardar: não feche a página' : ESTADO[x.estado]}</span>
    <button class="bt tinta" onclick={(e) => (fecha = origemDe(e))}>Fechar a visita</button>
    <button class="partes" onclick={(e) => (partes = origemDe(e))} aria-label="Partes do roteiro. {respondidas} de {x.ids.length} itens respondidos">
      <span class="segs" aria-hidden="true">{#each c.por_grupo as g (g.id)}{const n = $derived(g.sim + g.nao + g.nao_se_aplica + g.sem_resposta)}<i class={{ aqui: g.id === aqui?.id }} style:flex-grow={n}><b style:transform="scaleX({(n - g.sem_resposta) / n})"></b></i>{/each}</span>
      <span class="linha larga"><b class="corta">{aqui?.nome}</b><small>{somaAqui ? conta(somaAqui) : ''}</small></span>
    </button>
  </div>

  <div class="pagina visita">
    <h1 class="so-leitor">Visita em {v.empresa.nome}, {v.roteiro.nome}</h1>
    <nav class="lado" aria-label="Partes do roteiro">
      <p><b>{respondidas}</b> de {x.ids.length} respondidos</p>
      {#each v.roteiro.grupos as g, i (g.id)}{@render parte(g, i)}{/each}
    </nav>
    <div class="roteiro">
      {#if x.estado === 'recusado'}<p class="erro" role="alert">{x.recusa}</p>{/if}
      {#each x.choques as k (k.item)}
        <div class="choque surge" role="alert"><p><b>{diz.get(k.item)}</b>Dois aparelhos responderam diferente. Qual vale?</p><div class="linha quebra"><button class="bt" onclick={() => x.escolhe(k, 'meu')}>{curta(k.meu)}<small>daqui</small></button><button class="bt" onclick={() => x.escolhe(k, 'dele')}>{curta(k.dele)}<small>do outro</small></button></div></div>
      {/each}
      <header class="abre"><p class="apoio">{v.roteiro.nome}. {v.roteiro.vale ?? ''}</p><p><Cita norma={v.roteiro.norma} /></p>
        <div class="linha quebra"><span>Dia da visita</span><Data nome="Dia da visita" valor={x.dia} max={sessao.hoje} onmuda={(d) => x.mudaDia(d)} />{#if v.anterior}<span class="apoio">Comparando com a de {diaCurto(v.anterior.dia)}.</span>{/if}</div></header>
      {#each v.roteiro.grupos as g (g.id)}
        {const s = $derived(c.por_grupo.find((y) => y.id === g.id)!)}
        <section aria-labelledby="g-{g.id}" onfocusin={(e) => (digita = (e.target as HTMLElement).matches('input, textarea'))} onfocusout={() => (digita = false)}>
          <header class="parte"><div class="cresce"><h2 id="g-{g.id}">{g.nome}</h2><small>{conta(s)}</small></div>
            {#if lote?.parte === g.id}<button class="bt" onclick={desfaz}>Voltar atrás</button>{:else if s.sem_resposta}<button class="bt solto" onclick={() => resto(g)}>{s.sem_resposta === g.itens.length ? 'Não existe aqui' : 'O resto não existe aqui'}</button>{/if}</header>
          <ol>
            {#each g.itens as i (i.id)}
              {const r = $derived(x.r[i.id])}
              {const era = $derived(x.antes?.[i.id])}
              {const m = $derived(x.antes && mudou(x.antes, x.r, i.id))}
              {const p = $derived(presa.get(i.id))}
              <li data-item={i.id} class={['item', r?.vale, { vez: vez === i.id }]} aria-current={vez === i.id ? 'step' : undefined}>
                <button class="diz" onclick={() => vai(i.id)}>
                  <span class="cresce"><span class="texto">{i.texto}</span>{#if vez !== i.id && r?.vale === 'nao'}<small>{[r.nota, r.quem, r.ate && diaCurto(r.ate)].filter(Boolean).join(', ')}{#if falta(r)}{' '}<b>{falta(r)}</b>{/if}</small>{/if}</span>
                  {#if r && vez !== i.id}<span class={['etiqueta', { atencao: r.vale === 'nao', feito: r.vale === 'sim' }]}>{m === 'melhorou' ? 'Melhorou' : m === 'piorou' ? 'Piorou' : DIZ[r.vale]}</span>{:else if !r && era?.vale === 'nao' && vez !== i.id}<span class="antes">estava a acertar</span>{/if}
                </button>
                {#if vez === i.id}
                  <div class="dentro" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 260 }}>
                    {#if era?.vale === 'nao'}<p class={['lembra', { melhor: m }]}>{m === 'melhorou' ? 'Melhorou. Em' : 'Estava a acertar em'} {diaCurto(v!.anterior!.dia)}{m === 'melhorou' ? ' estava a acertar' : ''}{era.nota ? `: ${era.nota}` : ''}</p>{:else if m === 'piorou'}<p class="lembra">Piorou. Em {diaCurto(v!.anterior!.dia)} estava certo.</p>{/if}
                    <div class="votos" role="group" aria-label="Resposta">{@render escolhas(i.id)}</div>
                    {#if r?.vale === 'sim' && p}
                      <div class="pend surge"><p>Pendência aberta, {dizPrazo(p.ate, sessao.hoje)}, com {p.quem}: <b>{p.texto}</b></p><div class="linha"><button class="bt tinta" onclick={() => acertou(p)}>Já acertou</button><button class="bt" onclick={() => segue(i.id)}>Ainda não</button></div></div>
                    {:else if r?.vale === 'nao'}
                      <div class="pilha mais">
                        <label class="campo"><span>O que você viu</span><textarea class="entrada" rows="2" maxlength="1000" placeholder="Sai no relatório e na pendência" value={r.nota ?? ''} oninput={(e) => x.responde(i.id, { nota: e.currentTarget.value })}></textarea></label>
                        <QuemQuando quem={r.quem ?? ''} ate={r.ate} {nomes} base={x.dia} onquem={(t) => x.responde(i.id, { quem: t })} onate={(d) => x.responde(i.id, { ate: d })} />
                        <button class="bt segue" onclick={() => segue(i.id)}>{falta(r) ? 'Seguir e completar depois' : 'Próximo item'}</button>
                      </div>
                    {/if}
                    {#if i.onde}<p class="miudo">Na norma: {i.onde}.</p>{/if}
                  </div>
                {/if}
              </li>
            {/each}
          </ol>
        </section>
      {/each}
      <section class="fim pilha" id="fim-da-visita">
        <h2>{c.sem_resposta ? (c.sem_resposta === 1 ? 'Ainda falta 1 item' : `Ainda faltam ${c.sem_resposta} itens`) : 'Roteiro completo'}</h2>
        <label class="campo"><span>O que mais entra no relatório</span><textarea class="entrada" rows="4" maxlength="8000" placeholder="Combinados com a equipe, treinamento feito, o que ficou para a próxima" value={x.texto} oninput={(e) => x.escreve(e.currentTarget.value)}></textarea></label>
        <div class="linha quebra"><button class="bt tinta so-dedo" onclick={(e) => (fecha = origemDe(e))}>Fechar a visita</button>{#if c.sem_resposta}<button class="bt" onclick={() => vai(x.ids.find((i) => !x.r[i]) ?? null)}>Ir para o que falta</button>{/if}<span class="cresce"></span><button class="bt solto" onclick={apaga} onblur={() => (certeza = false)}>{certeza ? 'Toque de novo para apagar tudo' : 'Apagar esta visita'}</button></div>
      </section>
    </div>
  </div>

  {#if vez && !digita}<div class="doca doca-da-visita sem-papel" role="group" aria-label="Resposta do item">{@render escolhas(vez)}</div>{/if}
{/if}

{#snippet parte(g: { id: string; nome: string; itens: { id: string }[] }, i: number)}
  {const s = $derived(c!.por_grupo.find((y) => y.id === g.id)!)}
  <button class="ir" aria-current={g.id === aqui?.id ? 'true' : undefined} onclick={() => { partes = null; vai((g.itens.find((y) => !x.r[y.id]) ?? g.itens[0]!).id); }}><i>{i + 1}</i><span class="cresce"><b>{g.nome}</b><small>{s.sem_resposta ? conta(s) : `completa${s.nao ? `, ${s.nao} a acertar` : ''}`}</small></span></button>
{/snippet}
{#if partes && v}<Pop titulo="Partes do roteiro" sub="{respondidas} de {x.ids.length} respondidos" de={partes} tipo="gaveta" largura={380} onfecha={() => (partes = null)}><div class="lista">{#each v.roteiro.grupos as g, i (g.id)}{@render parte(g, i)}{/each}</div></Pop>{/if}
{#if fecha && v}{#await import('./PopFechar.svelte') then { default: PopFechar }}{#if fecha}<PopFechar {x} de={fecha} onfecha={() => (fecha = null)} onvai={(i) => { fecha = null; vai(i); }} />{/if}{/await}{/if}

<style>
  .topo {
    position: sticky;
    top: 60px;
    z-index: 5;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 10px;
    padding: 9px 24px;
    border-bottom: 1px solid var(--linha);
    background: var(--papel);
  }
  .volta {
    min-width: 0;
    margin-left: -12px;
    padding-left: 6px;
  }
  .estado {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .sem_conexao,
  .conflito {
    color: var(--atencao);
    font-weight: 550;
  }
  .recusado {
    color: var(--critico);
    font-weight: 550;
  }
  .partes {
    display: none;
  }
  .visita {
    display: grid;
    grid-template-columns: 248px minmax(0, 720px);
    gap: 40px;
    justify-content: center;
    align-items: start;
  }
  .lado {
    position: sticky;
    top: 136px;
    max-height: calc(100dvh - 160px);
    overflow: auto;
  }
  .lado p {
    padding: 0 10px 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .lado p b {
    color: var(--tinta);
    font-size: 20px;
    font-weight: 650;
    letter-spacing: -0.02em;
  }
  .ir {
    display: flex;
    gap: 10px;
    width: 100%;
    min-height: 44px;
    padding: 6px 10px;
    border-radius: var(--r-p);
  }
  .ir:hover {
    background: var(--nevoa);
  }
  .ir[aria-current] {
    background: var(--suave);
    box-shadow: inset 3px 0 var(--cor);
  }
  .ir i {
    width: 16px;
    color: var(--tinta-3);
    font-style: normal;
  }
  .ir b {
    display: block;
    font-weight: 550;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .roteiro {
    min-width: 0;
  }
  .abre {
    display: grid;
    gap: 4px;
  }
  .abre .linha {
    margin-top: 6px;
  }
  .parte {
    display: flex;
    align-items: flex-end;
    gap: 10px;
    margin-top: 30px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--linha-forte);
  }
  .item {
    border-bottom: 1px solid var(--linha);
    transition: background-color 200ms, box-shadow 260ms var(--curva), margin 260ms var(--curva);
  }
  .diz {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    width: 100%;
    min-height: 48px;
    padding: 12px 10px;
    color: var(--tinta-2);
    line-height: 1.45;
  }
  .texto {
    display: block;
  }
  .diz small b {
    color: var(--atencao);
    font-weight: 600;
  }
  .diz .etiqueta {
    flex: none;
  }
  .antes {
    flex: none;
    color: var(--atencao);
    font-size: 13px;
    font-weight: 550;
  }
  .nao_se_aplica .texto {
    color: var(--tinta-3);
  }
  /* O item da vez sai da lista: é o único grande, é o único com botão. */
  .vez {
    margin: 10px -14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra);
  }
  .vez .diz {
    padding: 18px 20px 6px;
    color: var(--tinta);
    cursor: default;
  }
  .vez .texto {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.014em;
    line-height: 1.35;
  }
  .dentro {
    display: grid;
    gap: 12px;
    padding: 6px 20px 16px;
  }
  .lembra {
    color: var(--atencao);
    font-weight: 550;
  }
  .melhor {
    color: var(--feito);
  }
  .votos,
  .doca {
    display: grid;
    grid-template-columns: 1fr 1fr 1.25fr;
    gap: 8px;
  }
  .voto {
    min-height: 48px;
    padding: 0 8px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    font-weight: 600;
    text-align: center;
    transition: background-color 160ms, border-color 160ms, transform 200ms var(--curva);
  }
  .voto:hover {
    background: var(--nevoa);
  }
  .voto:active {
    transform: scale(0.97);
  }
  /* A escolhida fica cheia e com o risco embaixo: vale também para quem não separa as cores. */
  .voto[aria-pressed='true'] {
    border-color: currentcolor;
    box-shadow: inset 0 -3px currentcolor;
  }
  .sim[aria-pressed='true'] {
    background: var(--feito-suave);
    color: var(--feito);
  }
  .nao[aria-pressed='true'] {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .nao_se_aplica[aria-pressed='true'] {
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .mais {
    gap: 14px;
  }
  .segue {
    justify-self: start;
  }
  .pend {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .choque {
    display: grid;
    gap: 10px;
    margin-bottom: 12px;
    padding: 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .choque p b {
    display: block;
    font-weight: 600;
  }
  .choque .bt {
    height: auto;
    min-height: 44px;
    padding-block: 5px;
    text-align: left;
    white-space: normal;
  }
  .choque small {
    margin-left: 8px;
  }
  .fim {
    margin-top: 40px;
  }
  .doca,
  .so-dedo {
    display: none;
  }
  @media (max-width: 900px) {
    .topo {
      top: 54px;
      padding: 6px 12px 0 16px;
    }
    .topo .tinta {
      display: none;
    }
    .volta {
      flex: 1 1 0;
      justify-content: flex-start;
    }
    /* O recado sobe: em cima dos botões, ele seguraria a próxima resposta. */
    :global(body:has(.doca-da-visita) .recado:not(.alto)) {
      bottom: calc(150px + env(safe-area-inset-bottom)) !important;
    }
    .topo > .cresce {
      display: none;
    }
    .estado {
      flex: none;
    }
    .so-dedo {
      display: inline-flex;
    }
    .partes {
      display: block;
      flex: 1 0 100%;
      min-height: 44px;
      padding: 2px 0 8px;
    }
    .partes b {
      font-weight: 600;
    }
    .partes small {
      flex: none;
    }
    .segs {
      display: flex;
      align-items: center;
      gap: 3px;
      height: 8px;
      margin-bottom: 5px;
    }
    .segs i {
      flex: 1 1 0;
      height: 4px;
      border-radius: 2px;
      background: var(--linha-forte);
      overflow: hidden;
    }
    .segs .aqui {
      height: 8px;
    }
    .segs b {
      display: block;
      height: 100%;
      background: var(--cor);
      transform-origin: left;
      transition: transform 320ms var(--curva);
    }
    .visita {
      display: block;
      padding-bottom: 110px;
    }
    .lado {
      display: none;
    }
    .vez {
      margin-inline: -8px;
    }
    .vez .votos {
      display: none;
    }
    .vez .texto {
      font-size: 20px;
    }
    /* Parada acima do menu, na altura do polegar. */
    .doca {
      position: fixed;
      inset: auto 0 calc(56px + env(safe-area-inset-bottom));
      z-index: 8;
      display: grid;
      padding: 10px 12px;
      border-top: 1px solid var(--linha);
      background: var(--papel);
      box-shadow: 0 -10px 24px -16px rgb(20 20 22 / 0.25);
    }
    .doca .voto {
      min-height: 60px;
      font-size: 16px;
      line-height: 1.2;
    }
  }
</style>
