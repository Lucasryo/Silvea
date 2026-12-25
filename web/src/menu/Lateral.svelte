<script lang="ts">
  import type { Component } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Tela } from '../nucleo/telas';
  import { dizPrazo, plural } from '../nucleo/texto';
  import type { Clinica, Eu } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Logo from '../pecas/Logo.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import type { Acao } from './Busca.svelte';
  import { fixas, troca, type Lugar } from './lugares';

  /**
   * Poucos nomes à vista. Parar o mouse num deles abre, ao lado, as outras telas do lugar e o que dá para fazer ali.
   * Quem usa muito uma tela a deixa fixa embaixo do nome. No teclado é a setinha; no dedo, o primeiro toque.
   */
  interface Props {
    lugares: Lugar<Tela>[];
    /** A conversa que faz: fica acima dos lugares, sempre à mão. */
    assistente?: Tela | undefined;
    atual: Tela | undefined;
    eu: Eu;
    clinica: Clinica;
    acoes: Acao[];
    conta: (raiz: string) => number;
    onperfil: (e: Event) => void;
  }
  const { lugares, assistente, atual, eu, clinica, acoes, conta, onperfil }: Props = $props();

  type DoCartao = { lugar: Lugar<Tela>; de: Origem; acoes: Acao[]; aqui: string; presas: string[]; foco: boolean; dedo: boolean; conta: Props['conta']; onfixa: (raiz: string) => void; onentra: () => void; onsai: () => void; onfecha: (volta?: boolean) => void };
  let Cartao = $state.raw<Component<DoCartao> | null>(null);
  const baixa = (): void => void (Cartao ?? import('./Cartao.svelte').then((m) => (Cartao = m.default), () => {}));
  let aberto = $state.raw<{ id: string; de: Origem; foco: boolean } | null>(null);
  // svelte-ignore state_referenced_locally
  let presas = $state.raw(fixas(eu.usuario.id));
  let t: ReturnType<typeof setTimeout> | undefined;
  let dedo = $state(false);

  const dentro = (l: Lugar<Tela>): boolean => l.telas.some((x) => x === atual || (atual?.dentro && atual.dentro === x.raiz));
  const eAqui = (x: Tela): boolean => x === atual || atual?.dentro === x.raiz;
  const daqui = (l: Lugar<Tela>): Acao[] => acoes.filter((a) => a.onde === l.id);
  const abrivel = (l: Lugar<Tela>): boolean => l.telas.length > 1 || daqui(l).length > 0;
  const soma = (l: Lugar<Tela>): number => l.telas.reduce((n, x) => n + conta(x.raiz), 0);
  const doLugar = $derived(aberto && lugares.find((l) => l.id === aberto?.id));

  function mostra(l: Lugar<Tela>, no: Element, foco = false): void {
    clearTimeout(t);
    baixa();
    aberto = { id: l.id, de: origemDe(no), foco };
  }
  function entra(e: PointerEvent, l: Lugar<Tela>): void {
    clearTimeout(t);
    if (e.pointerType !== 'mouse') return;
    const no = e.currentTarget as Element;
    if (!abrivel(l)) return void (aberto && (t = setTimeout(() => (aberto = null), 160)));
    // Com um cartão já aberto, passar por cima de outro nome a caminho dele não troca na hora.
    if (aberto?.id !== l.id) t = setTimeout(() => mostra(l, no), aberto ? 190 : 110);
  }
  function sai(): void {
    clearTimeout(t);
    if (!aberto?.foco) t = setTimeout(() => (aberto = null), 220);
  }
  function fecha(volta = false): void {
    clearTimeout(t);
    const id = aberto?.id;
    aberto = null;
    if (volta && id) document.querySelector<HTMLElement>(`[data-lugar="${id}"] .abre`)?.focus();
  }
  /** O dedo não tem como parar em cima: o primeiro toque mostra o que há, e a primeira linha é a própria tela. */
  function toca(e: MouseEvent, l: Lugar<Tela>): void {
    if (!dedo || l.telas.length < 2) return fecha();
    e.preventDefault();
    if (aberto?.id === l.id) fecha();
    else mostra(l, (e.currentTarget as Element).parentElement!);
  }
  $effect(() => () => clearTimeout(t));
</script>

<svelte:window onpointerdown={(e) => { dedo = e.pointerType !== 'mouse'; if (aberto && !(e.target as Element).closest('.menu, .cartao-menu')) aberto = null; }} />

<nav class="menu sem-papel" aria-label="Menu">
  <a class="marca" href="/{lugares[0]?.telas[0]?.raiz ?? ''}" {@attach liga} aria-label="Silvea"><Logo t={22} /></a>
  <p class="casa" title={clinica.nome}><span class="corta">{clinica.nome}</span></p>
  {#if assistente}<a class={['pede', { aqui: atual === assistente }]} href="/assistente" {@attach liga} aria-current={atual === assistente ? 'page' : undefined}><i aria-hidden="true"></i>{assistente.nome}</a>{/if}
  <ul class="indice" onpointerenter={baixa}>
    {#each lugares as l, i (l.id)}
      {const n = $derived(soma(l))}
      {const p = $derived(l.telas[0]!)}
      {const filhas = $derived(l.telas.filter((x) => x !== p && presas.includes(x.raiz)))}
      <li class={{ longe: l.longe && !lugares[i - 1]?.longe }} data-lugar={l.id}>
        <div class={['item', { aqui: dentro(l) && !filhas.some(eAqui), aberto: aberto?.id === l.id }]} role="presentation" onpointerenter={(e) => entra(e, l)} onpointerleave={sai}>
          <a href="/{p.raiz}" {@attach liga} aria-current={eAqui(p) ? 'page' : dentro(l) ? 'true' : undefined} onclickcapture={(e) => toca(e, l)}
            onkeydown={(e) => { if (e.key === 'ArrowRight' && abrivel(l)) { e.preventDefault(); mostra(l, e.currentTarget.parentElement!, true); } }}>
            <span class="cresce corta">{l.nome}</span>{#if n}<b class="n" aria-label={l.id === 'interno' ? plural(n, 'recado novo', 'recados novos') : `${plural(n, pal.pessoa, pal.pessoas)} ${pal.espera}`}>{n}</b>{/if}
          </a>
          {#if abrivel(l)}<button class="abre" aria-label="O que há em {l.nome}" aria-expanded={aberto?.id === l.id} onclick={(e) => (aberto?.id === l.id && aberto.foco ? fecha() : mostra(l, e.currentTarget.parentElement!, true))}><Icone nome="dir" /></button>{/if}
        </div>
        {#each filhas as x (x.raiz)}<a class="presa corta surge" href="/{x.raiz}" {@attach liga} aria-current={eAqui(x) ? 'page' : undefined}>{x.nome}</a>{/each}
      </li>
    {/each}
  </ul>
  {#if eu.teste && !clinica.suspensa}<p class="teste">Teste, {dizPrazo(eu.teste.dias)}</p>{/if}
  <button class="eu" onclick={onperfil}>
    <Rosto nome={eu.usuario.nome} t={32} vivo={sessao.ligado} /><span class="cresce"><b class="corta">{eu.usuario.nome}</b><small>{sessao.ligado ? 'Ao vivo' : 'Reconectando'}</small></span>
  </button>
</nav>
{#if Cartao && aberto && doLugar}
  <Cartao lugar={doLugar} de={aberto?.de ?? { x: 0, y: 0, w: 0, h: 0 }} foco={aberto?.foco ?? false} {dedo} acoes={daqui(doLugar)} aqui={doLugar.telas.find(eAqui)?.raiz ?? ''} {presas} {conta}
    onfixa={(r) => (presas = troca(eu.usuario.id, r))} onentra={() => clearTimeout(t)} onsai={sai} onfecha={fecha} />
{/if}

<style>
  .menu {
    grid-row: 1 / 3;
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    height: 100dvh;
    border-right: 1px solid var(--linha);
  }
  .marca {
    display: flex;
    align-items: center;
    flex: none;
    height: 60px;
    padding: 0 20px;
  }
  .casa {
    flex: none;
    padding: 2px 20px 14px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .casa span {
    display: block;
  }
  /* A conversa que faz: a gota diz que ali se pede. */
  .pede {
    display: flex;
    flex: none;
    align-items: center;
    gap: 9px;
    min-height: max(38px, var(--alvo));
    margin: 0 10px 12px;
    padding: 0 11px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 14px;
    font-weight: 600;
    transition: background-color 140ms, border-color 140ms;
  }
  .pede:hover {
    background: var(--nevoa);
  }
  .pede.aqui {
    background: var(--bandeja);
  }
  .pede i {
    width: 9px;
    height: 9px;
    border-radius: 2px 50% 50%;
    background: var(--cor);
    rotate: 45deg;
    transition: scale 260ms var(--curva);
  }
  .pede:hover i {
    scale: 1.25;
  }
  .indice {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
    padding: 0 10px 16px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--linha-forte) transparent;
  }
  .longe {
    margin-top: 18px;
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    border-radius: var(--r);
    transition: background-color 140ms;
  }
  .item a {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    min-height: max(38px, var(--alvo));
    padding: 0 10px;
    border-radius: var(--r);
    color: var(--tinta-2);
    font-size: 14px;
    font-weight: 500;
    transition: color 140ms;
  }
  .item:hover,
  .item.aberto {
    background: var(--nevoa);
  }
  .item:hover a,
  .item.aberto a,
  .item.aqui a {
    color: var(--tinta);
  }
  .item.aqui a {
    font-weight: 600;
  }
  /* Onde você está: um fio de âmbar, não uma mancha. */
  .item.aqui::before,
  .presa[aria-current]::before {
    content: '';
    position: absolute;
    left: -10px;
    top: 50%;
    width: 3px;
    height: 16px;
    border-radius: 0 3px 3px 0;
    background: var(--ambar);
    translate: 0 -50%;
    animation: cresce 260ms var(--curva);
  }
  @keyframes cresce {
    from {
      height: 0;
    }
  }
  /* A setinha toma o lugar do número: os números ficam todos na mesma linha. */
  .n {
    transition: opacity 140ms;
  }
  .item:hover:has(.abre) .n,
  .item.aberto:has(.abre) .n {
    opacity: 0;
  }
  .abre {
    position: absolute;
    right: 3px;
    display: grid;
    place-items: center;
    width: 28px;
    min-height: max(34px, var(--alvo));
    border-radius: var(--r);
    color: var(--tinta-3);
    opacity: 0;
    transition: opacity 140ms, translate 200ms var(--curva);
    translate: -4px 0;
  }
  .item:hover .abre,
  .item.aberto .abre,
  .abre:focus-visible {
    opacity: 1;
    translate: 0 0;
  }
  @media (hover: none) {
    .item:has(.abre) a {
      padding-right: 34px;
    }
    .item:has(.abre) .n {
      opacity: 1;
    }
    .abre {
      opacity: 1;
      translate: 0 0;
    }
  }
  .presa {
    position: relative;
    display: block;
    padding: 0 10px 0 22px;
    border-radius: var(--r);
    color: var(--tinta-2);
    font-size: 13px;
    line-height: max(30px, var(--alvo));
  }
  .presa:hover {
    background: var(--nevoa);
    color: var(--tinta);
  }
  .presa[aria-current] {
    color: var(--tinta);
    font-weight: 600;
    overflow: visible;
  }
  .n {
    display: grid;
    place-items: center;
    min-width: 19px;
    height: 19px;
    padding: 0 5px;
    border-radius: 6px;
    background: var(--bandeja);
    color: var(--tinta-2);
    font-size: 11.5px;
    font-weight: 600;
  }
  .teste {
    flex: none;
    padding: 9px 20px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .eu {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
    min-height: 58px;
    padding: 8px 18px;
    border-top: 1px solid var(--linha);
    font-size: 13px;
  }
  .eu:hover {
    background: var(--nevoa);
  }
  .eu span {
    min-width: 0;
  }
  .eu b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  @media (max-width: 900px) {
    .menu {
      display: none;
    }
  }
</style>
