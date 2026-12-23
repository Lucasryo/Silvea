<script lang="ts">
  import { onDestroy } from 'svelte';
  import { noAndroid } from '../nucleo/noapp';
  import { voz } from './voz.svelte';

  /** Um botão que ouve. Enquanto ouve, a dica do que dá para falar fica no lugar das outras ferramentas. */
  interface Props { ondito: (t: string) => void; solto?: boolean; parado?: boolean }
  const { ondito, solto = false, parado = false }: Props = $props();
  let volta: Element | null = null;
  function liga(): void {
    volta = document.activeElement;
    if (voz.estado === 'parado') void voz.comeca(ondito);
    else voz.para();
  }
  /** Depois do aviso, o cursor volta para o texto de onde saiu. */
  function aceita(): void {
    voz.aceita();
    if (volta instanceof HTMLElement) volta.focus({ preventScroll: true });
  }
  // Outra janela por cima, ou a consulta sendo ouvida: o ditado sai do caminho.
  $effect(() => {
    if (parado && voz.estado !== 'parado') voz.para();
  });
  onDestroy(() => voz.para());
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.altKey && !e.ctrlKey && !e.metaKey && e.code === 'KeyV' && !parado) {
      e.preventDefault();
      liga();
    }
  }}
/>

{#if voz.estado === 'avisa'}
  <div class="avisa surge" role="group" aria-label="Antes de ditar">
    <p>O som vai para o serviço de voz do seu {noAndroid ? 'celular' : 'navegador'} e volta como texto. A Silvea não guarda o som.</p>
    <!-- svelte-ignore a11y_autofocus -->
    <button class="bt tinta" autofocus onclick={aceita}>Entendi, ditar</button>
    <button class="bt solto" onclick={() => voz.para()}>Agora não</button>
  </div>
{:else}
  <!-- O toque não tira o cursor do texto: a fala entra onde ele está. -->
  <button class={['bt ditar', { tinta: voz.estado === 'ouvindo', solto: solto && voz.estado !== 'ouvindo' }]} disabled={parado} title="Alt V" aria-pressed={voz.estado === 'ouvindo'} onpointerdown={(e) => e.preventDefault()} onclick={liga}>{#if voz.estado === 'ouvindo'}<i></i>Parar{:else}Ditar{/if}</button>
  {#if voz.estado === 'ouvindo'}<p class="dica surge">Ouvindo. Diga vírgula, ponto, nova linha ou apaga isso.</p>
  {:else if voz.erro}<p class="dica ruim" role="alert">{voz.erro}</p>{/if}
{/if}

<style>
  .ditar {
    min-width: 72px;
  }
  .ditar i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--sobre-cor);
    animation: ouve 900ms ease-in-out infinite alternate;
  }
  @keyframes ouve {
    from {
      opacity: 0.35;
      scale: 0.7;
    }
  }
  .avisa {
    flex: 1 1 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
  }
  .avisa p,
  .dica {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .avisa p {
    flex: 1 1 220px;
    padding: 0 4px 0 12px;
  }
  .dica {
    padding: 0 10px;
  }
  .ruim {
    color: var(--atencao);
  }
</style>
