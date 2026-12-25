<script lang="ts">
  /** Um vídeo ao vivo. O navegador pode segurar o som até a pessoa tocar na tela: aí o botão aparece. */
  interface Props { fluxo: MediaStream | null; mudo?: boolean; espelho?: boolean; inteiro?: boolean; rotulo: string; el?: HTMLVideoElement | undefined }
  let { fluxo, mudo = false, espelho = false, inteiro = false, rotulo, el = $bindable() }: Props = $props();
  let preso = $state(false);
  const anda = (): void => void el?.play().then(() => (preso = false), (e: unknown) => (preso = (e as DOMException).name === 'NotAllowedError'));
  $effect(() => {
    if (!el) return;
    if (el.srcObject !== fluxo) el.srcObject = fluxo;
    if (fluxo) anda();
  });
</script>

<!-- svelte-ignore a11y_media_has_caption -->
<video bind:this={el} class={{ espelho, inteiro }} muted={mudo} autoplay playsinline disablepictureinpicture aria-label={rotulo}></video>
{#if preso}<button class="bt tinta ouvir" onclick={anda}>Tocar para ouvir</button>{/if}

<style>
  video {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    background: none;
  }
  .inteiro {
    object-fit: contain;
  }
  .espelho {
    transform: scaleX(-1);
  }
  .ouvir {
    position: absolute;
    left: 50%;
    top: 50%;
    z-index: 2;
    translate: -50% -50%;
    white-space: nowrap;
  }
</style>
