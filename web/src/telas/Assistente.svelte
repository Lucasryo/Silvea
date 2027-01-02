<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Escreve from '../assistente/Escreve.svelte';
  import { conversa, type Fala } from '../assistente/conversa.svelte';
  import GotaViva from '../assistente/GotaViva.svelte';
  import UmaResposta from '../assistente/UmaResposta.svelte';
  import UmLote from '../assistente/UmLote.svelte';
  import UmPedido from '../assistente/UmPedido.svelte';
  import { semNome, type Atalho } from '../assistente/atalhos';
  import { chega } from '../assistente/envio';
  import Frase from '../assistente/Frase.svelte';
  import Pensa from '../assistente/Pensa.svelte';
  import { desliza } from '../assistente/desliza';
  import { jeito } from '../assistente/jeito.svelte';
  import Palco from '../assistente/Palco.svelte';
  import { voz } from '../atendimento/voz.svelte';
  import { acende } from '../faz/acesa';
  import type { Quem } from '../pergunta/quem';
  import { decideIa, pedemIa } from '../ligacoes/decide.svelte';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe, saudacao, somaDias } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Compromisso } from '../nucleo/tipos';
  import Osso from '../pecas/novas/Osso.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /**
   * Vazia, é só a gota, uma pergunta e a caixa no meio. Na primeira frase a caixa desce e a conversa toma o lugar: o que
   * a pessoa disse à direita, com as palavras entendidas acesas, e à esquerda o cartão que se confere e o canhoto do que saiu.
   */
  conversa.comeca();
  let escreve = $state<{ foca: () => void; poe: (t: string) => void; usa: (a: Atalho) => void }>();
  let lista = $state.raw<{ de: Origem } | null>(null);
  /** `frase` já preenche a folha de criar. */
  let atalhos = $state.raw<{ de: Origem; frase: string | null } | null>(null);
  let ajeita = $state.raw<{ de: Origem } | null>(null);
  const meio = (): Origem => ({ x: innerWidth / 2, y: innerHeight / 2, w: 0, h: 0 });
  let fim = $state<HTMLElement>();
  let abrindo = $state(false);
  const vazia = $derived(!conversa.falas.length && !abrindo);
  const ouve = $derived(voz.estado === 'ouvindo');
  const meuNome = primeiro(sessao.eu?.usuario.nome.replace(/^(?:Dra?|Enf)\.? /, '') ?? '');
  const nome = $derived(jeito.v.chama || meuNome);

  $effect(() => {
    const id = rota.pedacos[1];
    if (!id || id === untrack(() => conversa.id)) return;
    abrindo = true;
    conversa.abre(id).catch((e: unknown) => {
      avisos.ruim(recado(e));
      rota.vai('/assistente', true);
    }).finally(() => (abrindo = false));
  });
  $effect(() => {
    const t = pedidos.assistente;
    if (!t) return;
    pedidos.assistente = '';
    untrack(() => manda(t));
  });
  /** A primeira frase desce a caixa do meio para o pé. As outras só entram. */
  function manda(t: string, apontados: Quem[] = []): void {
    if (conversa.falas.length) return void conversa.manda(t, { apontados });
    void desliza(() => void conversa.manda(t, { apontados }));
  }
  function roda(passos: string[], espera: boolean): void {
    if (conversa.falas.length) return void conversa.roda(passos, espera);
    void desliza(() => void conversa.roda(passos, espera));
  }
  /** Os da pessoa. Quem ainda não fez nenhum encontra os da casa. */
  const fileira = $derived((jeito.v.atalhos.length ? jeito.v.atalhos : conversa.prontos.slice(0, 3)).slice(0, 5));
  /** A frase vira atalho sem o nome de quem era. */
  function guardavel(i: number, texto: string): string {
    for (let j = i + 1; j < conversa.falas.length && conversa.falas[j]!.quem === 'silvea'; j++) {
      const c = conversa.falas[j]!.c;
      if (c?.t === 'pedido' && c.quem) return semNome(texto, c.quem.nome);
    }
    return texto;
  }
  // A frase nova e a resposta dela ficam à vista. Quem subiu para ler não é puxado enquanto o cartão muda.
  let quantas = -1;
  $effect(() => {
    const n = conversa.falas.length;
    const de = untrack(() => quantas);
    quantas = n;
    if (n && n !== de) void tick().then(() => fim?.scrollIntoView({ block: 'end', behavior: de < 1 ? 'auto' : 'smooth' }));
  });
  $effect(() => {
    if (conversa.indo) return;
    void tick().then(() => conversa.falas.length && fim?.scrollIntoView({ block: 'end', behavior: 'smooth' }));
  });

  /** Quantos de amanhã ainda não confirmaram: é o serviço que mais se repete no balcão. */
  let faltam = $state(0);
  $effect(() => {
    if (!vazia || !conversa.pode('mensagem')) return;
    const d = somaDias(sessao.hoje, 1);
    le<{ compromissos: Compromisso[] }>(`/agenda?de=${d}&ate=${d}`).then((r) => (faltam = r.compromissos.filter((x) => x.situacao === 'marcado').length), () => {});
  });
  const TODOS = 'Pedir confirmação para todo mundo de amanhã';
  /** Quem veio de uma ficha já encontra o nome no lugar da lacuna. */
  const ideias = $derived([...(faltam && !conversa.pessoa ? [TODOS] : []), ...conversa.sugestoes().map((x) => x.replace('___', conversa.pessoa?.nome ?? '___'))].slice(0, 3));
  /** Pergunta já vai. O que faz alguma coisa passa pela caixa, para um toque distraído não marcar ninguém. */
  const toca = (x: string): void => (x === TODOS || conversa.eDuvida(x) ? manda(x) : escreve?.poe(x));

  /** Os trechos da frase que os cartões logo abaixo usaram. */
  function acesa(i: number, texto: string): { t: string; k: string }[] {
    const campos: { k: string; trecho?: string | undefined }[] = [];
    for (let j = i + 1; j < conversa.falas.length && conversa.falas[j]!.quem === 'silvea'; j++) campos.push(...(conversa.falas[j]!.caso?.campos ?? []));
    return acende(texto, campos);
  }
  /** A gota roda enquanto lê, pousa quando responde e respinga quando fez. Conversa antiga abre com ela parada. */
  const daGota = (f: Fala): 'calma' | 'le' | 'pousa' | 'feito' => (!f.c ? 'le' : !f.fresca ? 'calma' : (f.c.t === 'pedido' || f.c.t === 'lote') && f.c.fim === 'feito' ? 'feito' : 'pousa');
  const daSilvea = (f: Fala): boolean => f.quem === 'silvea' && f.c?.t !== 'mudou';
  function nova(): void {
    void desliza(() => {
      conversa.nova();
      rota.vai('/assistente');
    }).then(() => escreve?.foca());
  }
</script>

{#snippet ideia(x: string)}{#each x.split('___') as p, i (i)}{#if i}<i class="lacuna">alguém</i>{/if}{p}{/each}{/snippet}

<svelte:window onkeydown={(e) => { if (e.altKey && !e.ctrlKey && !e.metaKey && !e.repeat && e.code === 'KeyN' && !document.querySelector('dialog[open]')) { e.preventDefault(); nova(); } }} />
<Palco calmo={!vazia}>
<section class={['assistente', { vazia }]} aria-label="Conversa com o Assistente">
  <h1 class="so-leitor">{conversa.titulo || 'Assistente'}</h1>
  <header>
    {#if decideIa() && pedemIa.n}<a class="bt solto" href="/interno/ia" {@attach liga}>{plural(pedemIa.n, 'pedido da sua IA espera', 'pedidos da sua IA esperam')}</a>{/if}
    <button class="bt" onclick={(e) => (ajeita = { de: origemDe(e) })}>Personalizar</button>
    <button class="bt" onclick={(e) => (lista = { de: origemDe(e) })}>Conversas</button>
    {#if !vazia}<button class="bt" onclick={nova}>Nova</button>{/if}
  </header>

  {#if abrindo}<div class="rola"><div class="fio"><Osso n={4} alto={60} /></div></div>
  {:else if vazia}
    <div class="oi"><span class="centro"><GotaViva t={92} jeito={ouve ? 'ouve' : 'calma'} /></span><p>{saudacao(sessao.minuto)}, {nome}. O que eu faço?</p></div>
  {:else}
    <div class="rola">
    <ol class="fio" aria-live="polite">
      {#each conversa.falas as f, i (f.id)}
        {#if f.quem === 'pessoa' && f.c?.t === 'fala'}
          {const c = $derived(f.c)}
          <li class="disse">{#if jeito.carregou && !jeito.v.atalhos.some((a) => a.passos.includes(guardavel(i, c.texto)))}<button class="bt solto guarda" onclick={(e) => (atalhos = { de: origemDe(e), frase: guardavel(i, c.texto) })}>Guardar como atalho</button>{/if}<p {@attach f.fresca ? chega : null} title={horaDe(f.em, sessao.fuso)}>{#each acesa(i, f.c.texto) as x, j (j)}{#if x.k}<mark>{x.t}</mark>{:else}{x.t}{/if}{/each}</p></li>
        {:else if daSilvea(f)}
          <li class="fez">
            <span class="quem">{#if conversa.falas[i - 1]?.quem === 'pessoa'}<GotaViva t={26} jeito={daGota(f)} />{/if}</span>
            <div class="fala">
              {#if !f.c}<Pensa etapa={f.etapa} longa={conversa.naIa} />
              {:else if f.c.t === 'pedido'}<UmPedido {f} c={f.c} />
              {:else if f.c.t === 'resposta'}<UmaResposta {f} c={f.c} />
              {:else if f.c.t === 'lote'}<UmLote {f} c={f.c} />
              {:else if f.c.t === 'diz'}
                <p class="diz"><Frase t={f.c.texto} viva={f.fresca} /></p>
                {#if f.c.tela}{const t = $derived(f.c.tela)}<a class="bt" href="/{t.raiz}" {@attach liga}>Abrir {t.nome}</a>{/if}{#if f.c.fecha}<button class="bt" onclick={() => { pedidos.fecha = true; rota.vai('/hoje'); }}>Fechar o dia</button>{/if}
                {#if f.c.sugere?.length}<div class="sugere">{#each f.c.sugere as x (x)}<button class="bt" onclick={() => toca(x)}><span>{@render ideia(x)}</span></button>{/each}</div>{/if}
              {/if}
            </div>
          </li>
        {/if}
      {/each}
    </ol>
    <div class="ancora" bind:this={fim}></div>
    </div>
  {/if}

  <div class="pe">
    {#if conversa.solta}<p class="miudo solta" role="status">Sem guardar esta conversa por enquanto. O que ela faz na clínica vale do mesmo jeito.</p>{/if}
    <Escreve bind:this={escreve} onmanda={manda} onroda={roda} onatalhos={() => (atalhos = { de: meio(), frase: null })} embaixo={vazia} convite={ouve ? 'Pode falar' : vazia ? 'Marca o Lucas na sexta às 15h' : 'Muda para as 16h, desfaz'} />
  </div>
  {#if vazia}
    <div class="fileira" role="group" aria-label="Atalhos">
      {#each fileira as a, i (a.id)}<button class="bt sobe" style:--i={i} title={a.passos.join(', ').replaceAll('___', '...')} onclick={() => escreve?.usa(a)}>{a.nome}</button>{/each}
      {#if jeito.carregou}<button class="bt solto sobe" style:--i={fileira.length} onclick={(e) => (atalhos = { de: origemDe(e), frase: null })}>Atalhos</button>{/if}
    </div>
    <ul class="ideias">
      {#each ideias as x, i (x)}<li class="sobe" style:--i={i + 1}><button onclick={() => toca(x)}><span>{@render ideia(x)}</span>{#if x === TODOS}<small>{plural(faltam, 'horário', 'horários')}</small>{/if}</button></li>{/each}
    </ul>
  {/if}
</section>
</Palco>

{#if lista}<Pop titulo="Conversas" tipo="gaveta" de={lista.de} largura={380} onfecha={() => (lista = null)}>{#snippet children(fecha)}{#await import('../assistente/Conversas.svelte') then { default: Conversas }}<Conversas onnova={() => { fecha(); nova(); }} onabriu={fecha} />{/await}{/snippet}</Pop>{/if}
{#if ajeita}{#await import('../assistente/Personaliza.svelte') then { default: Personaliza }}<Personaliza de={ajeita.de} nome={meuNome} onfecha={() => (ajeita = null)} />{/await}{/if}
{#if atalhos}{#await import('../assistente/MeusAtalhos.svelte') then { default: MeusAtalhos }}<MeusAtalhos de={atalhos.de} frase={atalhos.frase} onfecha={() => (atalhos = null)} onusa={(a) => escreve?.usa(a)} />{/await}{/if}
{#if conversa.papel}{#await import('../agenda/PopComprovante.svelte') then { default: PopComprovante }}<PopComprovante c={conversa.papel} de={{ x: innerWidth / 2, y: innerHeight / 2, w: 0, h: 0 }} onfecha={() => (conversa.papel = null)} />{/await}{/if}

<style>
  .assistente {
    /* Sobre a foto, a letra mais clara sobe um tom. */
    --tinta-3: var(--tinta-2);
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }
  .vazia {
    overflow-y: auto;
    padding: 60px max(24px, 50% - 380px) 28px;
  }
  .vazia > :global(*) {
    flex-shrink: 0;
  }
  /* A caixa fica um pouco acima do meio, onde o olho cai primeiro. Com pouca altura, rola em vez de cortar o alto. */
  .vazia .oi {
    margin-top: auto;
  }
  .vazia .ideias {
    margin-bottom: auto;
  }
  header {
    position: absolute;
    top: 14px;
    right: 16px;
    z-index: 4;
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
  /* Conversando, os botões têm a sua linha: nenhum cartão passa por baixo. */
  .assistente:not(.vazia) header {
    position: static;
    padding: 12px 16px 4px;
  }
  header .bt {
    border-radius: 999px;
  }
  .rola {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 max(24px, 50% - 380px);
    overscroll-behavior: contain;
    mask-image: linear-gradient(transparent, var(--tinta) 22px calc(100% - 22px), transparent);
  }
  .oi {
    display: grid;
    justify-items: center;
    gap: 20px;
    padding: 20px 0 30px;
    text-align: center;
  }
  .oi p {
    font-size: clamp(22px, 3vw, 29px);
    font-weight: 600;
    letter-spacing: -0.022em;
    line-height: 1.2;
    text-wrap: balance;
  }
  .centro {
    display: grid;
  }
  .fileira {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    min-height: var(--alvo);
    margin-top: 14px;
  }
  .fileira .bt {
    max-width: 100%;
    overflow: hidden;
    border-radius: 999px;
    text-overflow: ellipsis;
  }
  .fileira .bt.solto {
    background: color-mix(in srgb, var(--papel) 82%, transparent);
  }
  .guarda {
    align-self: center;
    margin-right: 8px;
    color: var(--tinta-2);
    opacity: 0;
    transition: opacity 140ms;
  }
  .disse:is(:hover, :focus-within) .guarda {
    opacity: 1;
  }
  @media (hover: none) {
    .disse {
      flex-wrap: wrap;
    }
    .disse p {
      order: -1;
    }
    /* No dedo, só na última frase: em todas, cansa. */
    .guarda {
      display: none;
      flex-basis: 100%;
      justify-content: flex-end;
      margin-right: 0;
      opacity: 1;
    }
    .disse:not(:has(~ .disse)) .guarda {
      display: flex;
    }
  }
  /* O lugar das três já está guardado: a caixa não pula quando elas chegam. */
  .ideias {
    display: grid;
    align-content: start;
    min-height: 142px;
    margin-top: 14px;
    padding: 8px;
    border-radius: 22px;
    background: color-mix(in srgb, var(--papel) 82%, transparent);
    backdrop-filter: blur(16px);
  }
  .ideias button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: max(42px, var(--alvo));
    padding: 6px 12px;
    border-radius: 12px;
    color: var(--tinta-2);
    font-size: 15px;
    text-align: left;
    transition: background-color 160ms, color 160ms, translate 240ms var(--curva);
  }
  .ideias button:hover {
    background: var(--bandeja);
    color: var(--tinta);
    translate: 4px 0;
  }
  .ideias small {
    color: var(--tinta-3);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .lacuna {
    padding: 0 2px;
    border-bottom: 1.5px dashed var(--cor-funda);
    font-style: normal;
  }
  .fio {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 22px 0 28px;
  }
  .disse {
    /* A frase voa por cima da resposta, que já pode estar chegando. */
    position: relative;
    z-index: 1;
    display: flex;
    justify-content: flex-end;
    padding-left: 15%;
  }
  .disse:not(:first-child) {
    margin-top: 16px;
  }
  .disse p {
    padding: 11px 18px;
    border-radius: 22px 22px 6px;
    background: var(--bandeja);
    font-size: 15.5px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  mark {
    background: linear-gradient(var(--cor), var(--cor)) 0 96% / 100% 2px no-repeat;
    color: inherit;
    font-weight: 600;
    animation: acende 460ms var(--curva) 120ms backwards;
  }
  @keyframes acende {
    from {
      background-size: 0 2px;
    }
  }
  .fez {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr);
    gap: 14px;
  }
  /* Só a gota à vista se mexe: numa conversa comprida, as de cima pesavam em cada tecla. O tamanho dela é fixo, então nada
     pula. A folga em volta guarda a sombra e o respingo, que passam da borda, e não toma o toque da linha ao lado. */
  .quem {
    pointer-events: none;
    margin: -14px;
    padding: 16px 14px 14px;
    contain-intrinsic-size: 26px 26px;
    content-visibility: auto;
  }
  .fala {
    min-width: 0;
    padding-top: 4px;
  }
  .diz {
    max-width: 62ch;
    font-size: 15.5px;
    line-height: 1.55;
  }
  .diz + .bt {
    margin-top: 12px;
  }
  .sugere {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  .sugere .bt {
    height: auto;
    border-radius: 999px;
    text-align: left;
    white-space: normal;
  }
  .pe {
    z-index: 5;
    padding: 6px max(24px, 50% - 380px) 20px;
  }
  .vazia .pe {
    padding: 0;
  }
  .solta {
    padding: 0 0 8px 22px;
  }
  @media (max-width: 900px) {
    header {
      top: 10px;
      right: 10px;
    }
    .assistente:not(.vazia) header {
      padding: 10px 10px 2px;
    }
    .vazia,
    .rola,
    .pe {
      padding-inline: 14px;
    }
    .pe {
      padding-bottom: 12px;
    }
  }
  @media (max-width: 620px) {
    .fez {
      gap: 9px;
    }
    .disse {
      padding-left: 8%;
    }
    .ideias {
      padding: 6px 2px;
    }
  }
  /* A gota e a caixa voam entre os lugares; o resto só troca de lugar por baixo. */
  :global(.gota-voa) .centro,
  :global(.gota-voa .flutua .gota-viva) {
    view-transition-name: gota;
  }
  :global(.gota-voa) .pe {
    view-transition-name: caixa;
  }
  :global(.gota-voa)::view-transition-group(*) {
    animation-duration: 460ms;
    animation-timing-function: cubic-bezier(0.22, 1, 0.36, 1);
  }
  :global(.gota-voa)::view-transition-old(root),
  :global(.gota-voa)::view-transition-new(root) {
    animation-duration: 200ms;
  }
</style>
