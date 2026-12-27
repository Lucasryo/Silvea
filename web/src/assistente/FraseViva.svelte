<script lang="ts">
  import type { Campo, Caso, Hora } from '../faz/caso.svelte';
  import { naoUsei } from '../faz/acesa';
  import { monta, mostra, porques } from './monta';

  /** O pedido lido de volta como frase. Cada parte se troca num toque, e a que falta pergunta. */
  interface Props { c: Caso; onrespondeu: (k: string) => void }
  const { c, onrespondeu }: Props = $props();
  const editor = import('../faz/Editor.svelte');
  let edita = $state('');
  let caixa = $state<HTMLElement>();
  const campo = $derived(c.acha(edita) ?? c.falta ?? c.campos.find((x) => x.confere && x.jeito === 'quando' && x.opcoes?.length));
  const f = $derived(monta(c.faz, c.r.titulo(c), c.campos, Boolean(c.p.encaixe || c.v<Hora>('quando')?.encaixe)));
  const conferir = $derived(c.campos.filter((x) => x.confere));
  const sobrou = $derived(naoUsei(c.p.sobrou, c.campos));
  const veio = $derived(porques(c.campos));

  function foca(): void {
    const x = ['[aria-pressed="true"]', '[data-primeiro]', 'input, textarea', 'button'].reduce<HTMLElement | null>((a, s) => a ?? caixa?.querySelector<HTMLElement>(`.editor :is(${s})`) ?? null, null);
    x?.focus({ preventScroll: true });
    if (x instanceof HTMLInputElement && x.type === 'text') x.select();
  }
  function abre(x: Campo): void {
    edita = edita === x.k ? '' : x.k;
    if (edita) requestAnimationFrame(foca);
  }
  function respondeu(k: string): void {
    edita = '';
    requestAnimationFrame(() => {
      if (c.falta) foca();
      onrespondeu(k);
    });
  }
</script>

{#snippet parte(x: Campo, i: number)}<button type="button" class={{ falta: x.v === null, confere: x.confere, sim: campo?.k === x.k }} style:--i={i} aria-expanded={campo?.k === x.k} aria-label="{x.nome}: {x.v === null ? (x.pede ?? 'falta') : x.t}{x.confere ? `. ${x.confere}` : ''}" title={x.v === null ? undefined : x.de} onclick={() => abre(x)}>{mostra(x)}</button>{/snippet}

<div class="caixa" bind:this={caixa}>
  <p class="viva" role="group" aria-label="O que vai ser feito">{f.abre}{#each f.pecas as p, i (p.c.k)}{' '}{p.antes}{p.antes ? ' ' : ''}{@render parte(p.c, i)}{/each}</p>
  {#each f.textos as x, i (x.k)}<div class="texto">{@render parte(x, i)}</div>{/each}
  {#if c.vendo && !c.campos.length}<p class="miudo" role="status">Vendo a agenda</p>{/if}
  {#each conferir as x (x.k)}<p class="duvida">{x.confere}</p>{/each}
  {#if campo && !c.vendo}{#key `${campo.k}${campo.v === null}`}{#await editor then { default: Editor }}<div class="surge"><Editor caso={c} {campo} onpronto={respondeu} /></div>{/await}{/key}{/if}
  {#if veio.length}<p class="miudo">{veio.join('. ')}.</p>{/if}
  {#if sobrou}<p class="miudo">Não usei: {sobrou}.</p>{/if}
  {#if c.nao}<p class="duvida" role="status">{c.nao}</p>{/if}
  {#if c.erro}<p class="erro nega" role="alert">{c.erro}</p>{/if}
</div>

<style>
  .caixa {
    display: grid;
    align-content: start;
    gap: 12px;
    min-width: 0;
  }
  .viva {
    color: var(--tinta-2);
    font-size: 19px;
    letter-spacing: -0.012em;
    line-height: 2.15;
    overflow-wrap: anywhere;
  }
  button {
    max-width: 100%;
    padding: 5px 12px;
    border: 1px solid transparent;
    border-radius: 10px;
    background: var(--bandeja);
    color: var(--tinta);
    font-size: inherit;
    font-weight: 600;
    line-height: 1.35;
    text-align: left;
    animation: surge 260ms var(--curva) backwards;
    animation-delay: calc(var(--i) * 45ms);
    transition: background-color 160ms, box-shadow 160ms;
  }
  button:hover {
    background: var(--linha);
  }
  button.sim {
    background: var(--papel);
    box-shadow: 0 0 0 2px var(--cor);
  }
  button.falta {
    border: 1px dashed var(--cor-funda);
    background: var(--suave);
    font-weight: 550;
  }
  button.confere {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .texto button {
    width: 100%;
    padding: 12px 14px;
    font-size: 15px;
    font-weight: 500;
    line-height: 1.5;
    white-space: pre-line;
  }
  .duvida {
    color: var(--atencao);
    font-weight: 550;
  }
  /* Não deu: balança a cabeça uma vez. */
  .nega {
    animation: nega 340ms ease-in-out;
  }
  @keyframes nega {
    25% {
      transform: translateX(-5px);
    }
    55% {
      transform: translateX(4px);
    }
    80% {
      transform: translateX(-2px);
    }
  }
  @media (max-width: 620px) {
    .viva {
      font-size: 17px;
      line-height: 2.35;
    }
  }
  @media (hover: none) {
    .viva {
      line-height: 2.6;
    }
    .viva button {
      min-height: 40px;
    }
  }
</style>
