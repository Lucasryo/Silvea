<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { temVoz } from '../atendimento/voz.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { conversa } from './conversa.svelte';

  /** A caixa de escrever e falar. Enter manda; o que foi dito em voz alta vai sozinho quando a pessoa para. */
  let texto = $state('');
  const { convite, onmanda }: { convite: string; onmanda: (t: string) => void } = $props();
  let falando = $state('');
  let campo = $state<HTMLTextAreaElement>();
  let fala = $state<{ aperta: () => void; solta: () => void }>();
  /** Quem começou a escrever e completou falando confere antes de mandar. */
  let soVoz = false;
  const mouse = matchMedia('(hover: hover)').matches;
  export const foca = (): void => campo?.focus({ preventScroll: true });
  /** Põe a frase na caixa com a lacuna já escolhida: é só escrever por cima. */
  export function poe(t: string): void {
    texto = t;
    void tick().then(() => {
      foca();
      const i = t.indexOf('___');
      if (i >= 0) campo?.setSelectionRange(i, i + 3);
    });
  }
  function manda(): void {
    const t = texto.trim();
    if (!t || conversa.indo) return;
    texto = '';
    soVoz = false;
    onmanda(t);
    foca();
  }
  function dita(t: string): void {
    if (!texto.trim()) soVoz = true;
    texto = [texto.trim(), t.trim()].filter(Boolean).join(' ').replace(/[.]$/, '');
  }
  // A caixa cresce com o texto, até seis linhas.
  $effect(() => {
    void texto;
    if (!campo) return;
    campo.style.height = 'auto';
    campo.style.height = `${Math.min(campo.scrollHeight, 150)}px`;
  });
  onMount(() => void (mouse && foca()));
</script>

<svelte:window
  onkeydowncapture={(e) => {
    if (!fala || !e.altKey || e.ctrlKey || e.metaKey || e.code !== 'KeyV' || document.querySelector('dialog[open]')) return;
    e.preventDefault();
    if (!e.repeat) fala.aperta();
  }}
  onkeyup={(e) => (e.code === 'KeyV' || e.key === 'Alt') && fala?.solta()}
/>
<form onsubmit={(e) => { e.preventDefault(); manda(); }}>
  {#if conversa.pessoa}<p class="sobre surge">Falando de {conversa.pessoa.nome}<button type="button" class="tira" aria-label="Parar de falar de {conversa.pessoa.nome}" onclick={() => { conversa.pessoa = null; foca(); }}><Icone nome="x" /></button></p>{/if}
  <textarea bind:this={campo} bind:value={texto} rows="1" maxlength="600" aria-label="Peça ou pergunte" placeholder={falando || convite}
    oninput={() => (soVoz = false)} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); manda(); } }}></textarea>
  {#if temVoz && sessao.tem('ditado')}{#await import('../faz/Fala.svelte') then { default: Fala }}<Fala bind:this={fala} ondito={dita} onvindo={(x) => (falando = x)} onfim={() => soVoz && manda()} />{/await}{/if}
  <button class="bt tinta so vai" aria-label="Mandar" disabled={!texto.trim() || conversa.indo}><Icone nome="sobe" /></button>
</form>
<style>
  form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 6px 8px;
    padding: 9px 10px 9px 22px;
    border: 1px solid var(--linha-forte);
    border-radius: 28px;
    background: var(--papel);
    box-shadow: var(--sombra);
    transition: border-color 200ms, box-shadow 200ms;
  }
  form:hover {
    border-color: var(--tinta-3);
  }
  form:focus-within {
    border-color: var(--cor-funda);
    box-shadow: 0 0 0 3px var(--suave), var(--sombra);
  }
  form :global(.bt) {
    min-height: 38px;
    border-radius: 999px;
  }
  .vai {
    width: 38px;
    height: 38px;
    min-height: 38px;
  }
  .sobre {
    display: flex;
    flex: 1 1 100%;
    align-items: center;
    min-width: 0;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .tira {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: 26px;
    color: var(--tinta-3);
  }
  textarea {
    flex: 1 1 0;
    min-width: 0;
    min-height: 38px;
    padding: 8px 0;
    border: 0;
    outline: 0;
    background: none;
    font: inherit;
    font-size: max(var(--campo), 16px);
    line-height: 22px;
    resize: none;
  }
  textarea::placeholder {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--tinta-3);
  }
  @media (hover: none) {
    .tira {
      height: 40px;
    }
    .vai {
      width: 44px;
      height: 44px;
    }
  }
</style>
