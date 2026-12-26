<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  import { desenhoQr, qr } from '../nucleo/qr';

  /** O QR nasce aqui dentro. No celular, que não aponta a câmera para si mesmo, o caminho é abrir ou copiar. */
  const { otpauth, segredo }: { otpauth: string; segredo: string } = $props();
  const m = $derived(qr(otpauth));
  const lado = $derived(m.length);
  let copiou = $state(false);
  let mao = $state(false);
</script>

<div class="cx">
  <svg class="surge sempre-claro" viewBox="-4 -4 {lado + 8} {lado + 8}" role="img" aria-label="QR para apontar a câmera do aplicativo" shape-rendering="crispEdges"><path d={desenhoQr(m)} fill="var(--tinta)" /></svg>
  <a class="bt aqui" href={otpauth}>Abrir no aplicativo</a>
  <button type="button" class="bt link" aria-expanded={mao} onclick={() => (mao = !mao)}>Digitar em vez de apontar</button>
  {#if mao}<div class="mao surge"><code>{segredo.replace(/(.{4})(?=.)/g, '$1 ')}</code><button type="button" class="bt so" aria-label="Copiar o código" onclick={() => navigator.clipboard.writeText(segredo).then(() => (copiou = true), () => {})}><Icone nome={copiou ? 'certo' : 'copia'} /></button></div>{/if}
</div>

<style>
  .cx {
    display: grid;
    justify-items: center;
    gap: 4px;
  }
  svg[role] {
    width: min(212px, 100%);
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
  }
  .aqui {
    display: none;
    margin-top: 8px;
  }
  @media (hover: none) and (max-width: 760px) {
    .aqui {
      display: inline-flex;
    }
  }
  .mao {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  code {
    flex: 1;
    font: 600 15px/1.5 Inter, system-ui, sans-serif;
    letter-spacing: 0.06em;
    overflow-wrap: anywhere;
  }
</style>
