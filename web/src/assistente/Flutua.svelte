<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';
  import GotaViva from './GotaViva.svelte';

  /** A gota no canto de toda tela: um toque e ela vai para o centro, já sabendo onde a pessoa estava. */
  const vai = () => import('./vai');
  let indo = false;
  async function abre(): Promise<void> {
    if (indo) return;
    indo = true;
    await vai().then((m) => m.abreAssistente()).catch(() => rota.vai('/assistente'));
    indo = false;
  }
</script>

<svelte:window onkeydown={(e) => { if (e.altKey && !e.ctrlKey && !e.metaKey && !e.repeat && e.code === 'KeyS' && !document.querySelector('dialog[open]')) { e.preventDefault(); void abre(); } }} />
<button class="flutua sem-papel" aria-label="Pedir ao Assistente" title="Pedir ao Assistente, Alt S" onclick={abre} onpointerenter={() => void vai().catch(() => {})}><GotaViva t={34} /></button>

<style>
  .flutua {
    position: fixed;
    right: 22px;
    bottom: 22px;
    z-index: 8;
    display: grid;
    place-items: center;
    width: 54px;
    height: 54px;
    border: 1px solid var(--linha);
    border-radius: 50%;
    background: var(--papel);
    box-shadow: var(--sombra);
    animation: surge 320ms var(--curva) backwards;
    transition: scale 240ms var(--curva), box-shadow 240ms;
  }
  .flutua:hover {
    scale: 1.08;
    box-shadow: var(--sombra-alta);
  }
  @media (max-width: 900px) {
    .flutua {
      right: 14px;
      bottom: calc(62px + env(safe-area-inset-bottom));
      width: 50px;
      height: 50px;
    }
    :global(body:has(textarea:focus, input:focus:not([type='checkbox'], [type='radio'], [type='range']))) .flutua {
      display: none;
    }
  }
  /* A barra dos marcados e a janela aberta têm a vez. */
  :global(body:has(.lote[role='toolbar'])) .flutua {
    display: none;
  }
</style>
