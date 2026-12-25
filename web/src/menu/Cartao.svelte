<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Tela } from '../nucleo/telas';
  import { horaDe } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';
  import type { Acao } from './Busca.svelte';
  import type { Lugar } from './lugares';

  /** O que há num lugar do menu. Um cartão só: ao trocar de nome ele escorre até o outro em vez de sumir e nascer. */
  interface Props {
    lugar: Lugar<Tela>;
    de: Origem;
    acoes: Acao[];
    aqui: string;
    presas: string[];
    /** Aberto pelo teclado ou pela setinha: o foco entra. */
    foco: boolean;
    /** Aberto no dedo: a primeira linha é a própria tela, porque o toque no nome não foi até ela. */
    dedo: boolean;
    conta: (raiz: string) => number;
    onfixa: (raiz: string) => void;
    onentra: () => void;
    onsai: () => void;
    onfecha: (volta?: boolean) => void;
  }
  const { lugar, de, acoes, aqui, presas, foco, dedo, conta, onfixa, onentra, onsai, onfecha }: Props = $props();
  let caixa = $state() as HTMLDivElement;
  let y = $state(0);
  let andou = $state(false);
  /** No mouse, a tela com o mesmo nome do lugar está logo ao lado: não se repete aqui. */
  const partes = $derived(lugar.partes.map((p) => ({ t: p.t, l: p.l.filter((t) => dedo || t.nome !== lugar.nome) })).filter((p) => p.l.length));
  const telas = $derived(partes.flatMap((p) => p.l));
  /** A frase do pé fala da linha apontada. */
  let vez = $state('');
  const dita = $derived(telas.find((t) => t.raiz === vez) ?? telas.find((t) => t.raiz === aqui) ?? telas[0]);

  const meu = $derived(sessao.eu?.usuario.profissional_id);
  const mostraDia = $derived(sessao.pode('VerAgenda') && (lugar.id === 'agenda' || (lugar.id === 'atendimento' && Boolean(meu))));
  const seguem = $derived(mostraDia ? agenda.doDia(sessao.hoje).filter((c) => ['chegou', 'confirmado', 'marcado'].includes(c.situacao) && (!meu || c.profissional_id === meu)).slice(0, 3) : []);

  const poe = (): void => void (y = Math.max(12, Math.min(de.y - 8, innerHeight - caixa.offsetHeight - 12)));
  onMount(() => {
    caixa.showPopover();
    poe();
    const o = new ResizeObserver(poe);
    o.observe(caixa);
    requestAnimationFrame(() => requestAnimationFrame(() => (andou = true)));
    return () => o.disconnect();
  });
  $effect(() => {
    void lugar;
    vez = '';
    poe();
    if (foco) caixa.querySelector<HTMLElement>('a, button')?.focus();
  });
  const itens = (): HTMLElement[] => [...caixa.querySelectorAll<HTMLElement>('.vai')];
  function tecla(e: KeyboardEvent): void {
    if (e.key === 'Escape' || e.key === 'ArrowLeft') {
      e.preventDefault();
      e.stopPropagation();
      return onfecha(true);
    }
    const passo = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (!passo) return;
    e.preventDefault();
    const l = itens(), i = l.findIndex((x) => x === document.activeElement || x.parentElement?.contains(document.activeElement));
    l[(i + passo + l.length) % l.length]?.focus();
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && !e.defaultPrevented && onfecha()} onresize={() => onfecha()} />
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div bind:this={caixa} popover="manual" class={['cartao-menu sem-papel', { andou }]} role="group" aria-label={lugar.nome} style:translate="{de.x + de.w + 6}px {y}px" onpointerenter={onentra} onpointerleave={onsai} onkeydown={tecla}
  onfocusout={(e) => foco && !caixa.contains(e.relatedTarget as Node | null) && e.relatedTarget && onfecha()}>
  {#key lugar.id}
    <div class="miolo">
      {#if seguem.length}
        <p class="t">{seguem[0]!.situacao === 'chegou' ? 'Já está aqui' : 'Quem vem agora'}</p>
        <ul class="seguem">
          {#each seguem as c, i (c.id)}<li class="sobe" style:--i={i}><a class="vai" href="/pacientes/{c.paciente.id}" {@attach liga} onclick={() => onfecha()}><Rosto nome={c.paciente.nome} t={28} /><span class="cresce corta">{c.paciente.nome}</span><small>{horaDe(c.inicio, sessao.fuso)}{c.situacao === 'chegou' ? ', chegou' : ''}</small></a></li>{/each}
        </ul>
      {:else if mostraDia}<p class="t">Ninguém {pal.espera} agora</p>{/if}
      {#if telas.length}
        <div class={{ traco: mostraDia }}>
          {#each partes as p, k (p.t)}
            {#if p.t}<p class="t">{p.t}</p>{/if}
            <ul>
              {#each p.l as t, i (t.raiz)}
                {const n = $derived(conta(t.raiz))}
                {const presa = $derived(presas.includes(t.raiz))}
                <li class="sobe linha" style:--i={i + k * 3} onpointerenter={() => (vez = t.raiz)} onfocusin={() => (vez = t.raiz)}>
                  <a class="vai" href="/{t.raiz}" {@attach liga} aria-current={t.raiz === aqui ? 'page' : undefined} onclick={() => onfecha()}><span class="cresce corta">{t.nome}</span>{#if n}<b class="n">{n}</b>{/if}</a>
                  {#if t !== lugar.telas[0]}<button class={['fixa', { presa }]} aria-pressed={presa} aria-label="{presa ? 'Tirar' : 'Deixar'} {t.nome} {presa ? 'do' : 'no'} menu" onclick={() => onfixa(t.raiz)}>{presa ? 'Soltar' : 'Fixar'}</button>{/if}
                </li>
              {/each}
            </ul>
          {/each}
        </div>
      {/if}
      {#if acoes.length}
        <ul class={{ traco: mostraDia || telas.length > 0 }}>{#each acoes as a, i (a.nome)}<li class="sobe" style:--i={i + 2}><button class="vai faz" onclick={() => { onfecha(); a.faz(); }}>{a.nome}</button></li>{/each}</ul>
      {/if}
      {#if dita?.diz}<p class="diz">{dita.diz}</p>{/if}
    </div>
  {/key}
</div>

<style>
  .cartao-menu {
    position: fixed;
    inset: 0 auto auto 0;
    width: 272px;
    max-height: calc(100dvh - 24px);
    margin: 0;
    padding: 0;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    color: var(--tinta);
    box-shadow: var(--sombra);
    overflow: visible;
    font-size: 13.5px;
    transform-origin: 0 24px;
    animation: abre 200ms var(--curva);
  }
  .andou {
    transition: translate 260ms var(--curva);
  }
  /* A ponte até o nome: o mouse atravessa o vão sem o cartão fechar. */
  .cartao-menu::before {
    content: '';
    position: absolute;
    inset: 0 100% 0 -12px;
    width: 12px;
  }
  @keyframes abre {
    from {
      opacity: 0;
      transform: translateX(-8px) scale(0.97);
    }
  }
  .miolo {
    max-height: calc(100dvh - 26px);
    padding: 6px;
    overflow-y: auto;
    scrollbar-width: thin;
  }
  .t {
    padding: 8px 10px 4px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .traco {
    margin-top: 6px;
    padding-top: 6px;
    border-top: 1px solid var(--linha);
  }
  .linha {
    display: flex;
    align-items: center;
    gap: 0;
    border-radius: var(--r);
  }
  .vai {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-width: 0;
    min-height: max(34px, var(--alvo));
    padding: 0 10px;
    border-radius: var(--r);
    font-weight: 500;
    text-align: left;
  }
  .linha:hover,
  .seguem .vai:hover,
  .faz:hover {
    background: var(--nevoa);
  }
  .vai[aria-current] {
    font-weight: 600;
    box-shadow: inset 2px 0 var(--ambar);
    border-radius: 2px;
  }
  .faz {
    color: var(--tinta-2);
  }
  .faz:hover {
    color: var(--tinta);
  }
  .seguem .vai {
    min-height: max(40px, var(--alvo));
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .fixa {
    flex: none;
    min-height: max(30px, var(--alvo));
    padding: 0 10px;
    border-radius: var(--r-p);
    color: var(--tinta-2);
    font-size: 12px;
    opacity: 0;
  }
  .linha:hover .fixa,
  .fixa:focus-visible,
  .fixa.presa {
    opacity: 1;
  }
  .fixa:hover {
    color: var(--tinta);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  @media (hover: none) {
    .fixa {
      opacity: 1;
    }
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
  .diz {
    min-height: 58px;
    margin-top: 6px;
    padding: 10px 10px 6px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 12.5px;
    line-height: 1.45;
  }
</style>
