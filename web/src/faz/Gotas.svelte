<script lang="ts">
  import type { Campo, Caso } from './caso.svelte';
  import { acende, naoUsei } from './acesa';

  /**
   * A frase acesa e as gotas de um pedido: cada campo diz de onde veio, e olhar a gota acende o pedaço da frase. Serve à
   * busca e à conversa do Assistente. Quem segura decide o que fazer quando a última resposta chega.
   */
  interface Props { c: Caso; /** O campo aberto para mexer. */ edita?: string; onrespondeu: (k: string) => void }
  let { c, edita = $bindable(''), onrespondeu }: Props = $props();
  /** Vem junto, em arquivo à parte: quem só aperta Enter não espera por ele. */
  const editor = import('./Editor.svelte');
  let olha = $state('');
  let caixa = $state<HTMLElement>();
  /** O que está aberto para mexer: o que a pessoa tocou, o que falta, ou a hora que não está livre. */
  const campo = $derived(c.acha(edita) ?? c.falta ?? c.campos.find((x) => x.confere && x.jeito === 'quando' && x.opcoes?.length));

  export const temAberto = (): boolean => Boolean(campo);
  export function foca(): void {
    const x = ['[aria-pressed="true"]', '[data-primeiro]', 'input, textarea', 'button'].reduce<HTMLElement | null>((a, s) => a ?? caixa?.querySelector<HTMLElement>(`.editor :is(${s})`) ?? null, null);
    x?.focus();
    if (x instanceof HTMLInputElement && x.type === 'text') x.select();
  }
  function abre(x: Campo): void {
    edita = edita === x.k ? '' : x.k;
    if (edita) requestAnimationFrame(foca);
  }
  /** A gota segue a vista: o campo que se respondeu fecha, e o próximo que falta abre. */
  function respondeu(k: string): void {
    edita = '';
    requestAnimationFrame(() => {
      if (c.falta) foca();
      onrespondeu(k);
    });
  }

  const sobrou = $derived(naoUsei(c.p.sobrou, c.campos));
  const frase = $derived(acende(c.p.frase, c.campos, sobrou));
</script>

<div class="caixa" bind:this={caixa}>
  <p class="frase" aria-label="Da sua frase">{#each frase as f, i (i)}{#if f.k === '-'}<s title="Não usei esta parte">{f.t}</s>{:else if f.k}<mark class={{ acesa: olha === f.k || edita === f.k }}>{f.t}</mark>{:else}{f.t}{/if}{/each}</p>
  {#if sobrou}<p class="miudo">Não usei: {sobrou}.</p>{/if}
  <div class="gotas" role="group" aria-label="Campos">
    {#each c.campos as x, i (x.k)}
      <button type="button" class={['sobe', { falta: x.v === null, confere: x.confere, sim: campo?.k === x.k }]} style:--i={i} aria-expanded={campo?.k === x.k}
        onpointerenter={() => (olha = x.k)} onpointerleave={() => (olha = '')} onfocus={() => (olha = x.k)} onblur={() => (olha = '')} onclick={() => abre(x)}>
        <small>{x.nome}</small><b>{x.v === null ? (x.pede ?? 'Falta') : x.t}</b><i>{x.confere ?? (x.v === null ? 'falta' : x.de)}</i>
      </button>
    {/each}
    {#if c.vendo && !c.campos.length}<span class="vendo" role="status">Vendo</span>{/if}
  </div>
  {#if campo && !c.vendo}{#key `${campo.k}${campo.v === null}`}{#await editor then { default: Editor }}<Editor caso={c} {campo} onpronto={respondeu} />{/await}{/key}{/if}
  {#if c.nao}<p class="nao" role="status">{c.nao}</p>{/if}
  {#if c.erro}<p class="erro" role="alert">{c.erro}</p>{/if}
</div>

<style>
  .caixa {
    display: grid;
    align-content: start;
    gap: 12px;
    min-width: 0;
  }
  .frase {
    color: var(--tinta-3);
    line-height: 1.7;
    overflow-wrap: anywhere;
  }
  mark {
    padding: 1px 0;
    background: linear-gradient(var(--cor), var(--cor)) 0 100% / 100% 1.5px no-repeat;
    color: var(--tinta);
    transition: background-size 0.22s var(--curva);
  }
  mark.acesa {
    border-radius: 3px;
    background-size: 100% 100%;
    color: var(--sobre-cor);
  }
  s {
    color: var(--tinta-3);
    text-decoration-thickness: 1px;
  }
  .gotas {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  /* Uma gota deitada: o canto de cima é a ponta dela. */
  .gotas button {
    display: grid;
    gap: 1px;
    max-width: 100%;
    min-height: 58px;
    padding: 7px 14px 8px;
    border: 1px solid var(--linha-forte);
    border-radius: 3px 16px 16px;
    background: var(--papel);
    text-align: left;
    transition: border-color 0.18s var(--curva), transform 0.18s var(--curva), box-shadow 0.18s var(--curva);
  }
  .gotas button:hover {
    transform: translateY(-1px);
    box-shadow: var(--sombra);
  }
  .gotas small,
  .gotas i {
    color: var(--tinta-2);
    font-size: 12px;
    font-style: normal;
  }
  .gotas b {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .gotas .sim {
    border-color: var(--cor-funda);
    box-shadow: 0 0 0 1px var(--cor-funda);
  }
  .gotas .falta {
    border-style: dashed;
    border-color: var(--cor-funda);
    background: var(--suave);
  }
  .gotas .confere i {
    color: var(--atencao);
  }
  .vendo {
    min-height: 58px;
    padding: 18px 2px;
    color: var(--tinta-3);
  }
  .nao {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
</style>
