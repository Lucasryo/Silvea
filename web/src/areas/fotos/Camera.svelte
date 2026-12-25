<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { recorte } from './regra';

  /**
   * A câmera com a foto anterior transparente por cima: quem fotografa encaixa a pessoa de hoje na de antes. A foto sai
   * com a mesma proporção, para a divisa comparar o mesmo pedaço.
   */
  interface Props { serie: string; antes: string | null; razao: number; onfoto: (b: Blob) => void; onfecha: () => void; onarquivo: () => void }
  const { serie, antes, razao, onfoto, onfecha, onarquivo }: Props = $props();
  let dialogo: HTMLDialogElement;
  let video = $state<HTMLVideoElement>();
  let fio: MediaStream | null = null;
  let erro = $state('');
  let pronta = $state(false);
  let forca = $state(45);
  let lado = $state<'environment' | 'user'>('environment');
  let varias = $state(false);
  let foto = $state.raw<{ blob: Blob; url: string } | null>(null);
  let saiu = false;
  const solta = (): void => {
    fio?.getTracks().forEach((t) => t.stop());
    fio = null;
  };
  async function liga(): Promise<void> {
    solta();
    pronta = false;
    erro = '';
    try {
      if (!navigator.mediaDevices?.getUserMedia) throw new DOMException('', 'NotFoundError');
      const s = await navigator.mediaDevices.getUserMedia({ audio: false, video: { facingMode: { ideal: lado }, width: { ideal: 1920 }, height: { ideal: 1440 } } });
      if (saiu) return s.getTracks().forEach((t) => t.stop());
      fio = s;
      video!.srcObject = s;
      await video!.play();
      pronta = true;
      varias = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'videoinput').length > 1;
    } catch (e) {
      const n = (e as DOMException).name;
      erro = n === 'NotAllowedError' ? 'O navegador não deixou usar a câmera. Libere no cadeado ao lado do endereço, ou escolha uma foto do aparelho.' : n === 'NotReadableError' ? 'Outro programa está usando a câmera. Feche-o e tente de novo.' : 'Este aparelho não tem câmera que o navegador alcance. Escolha uma foto do aparelho.';
    }
  }
  onMount(() => {
    dialogo.showModal();
    void liga();
  });
  onDestroy(() => {
    saiu = true;
    solta();
    if (foto) URL.revokeObjectURL(foto.url);
  });
  function tira(): void {
    const v = video!;
    const r = recorte(v.videoWidth, v.videoHeight, razao);
    const q = Math.min(1, 2000 / Math.max(r.w, r.h));
    const c = document.createElement('canvas');
    c.width = Math.round(r.w * q);
    c.height = Math.round(r.h * q);
    c.getContext('2d')!.drawImage(v, r.x, r.y, r.w, r.h, 0, 0, c.width, c.height);
    navigator.vibrate?.(20);
    c.toBlob((b) => b && (foto = { blob: b, url: URL.createObjectURL(b) }), 'image/jpeg', 0.9);
  }
  function denovo(): void {
    if (foto) URL.revokeObjectURL(foto.url);
    foto = null;
  }
</script>

<dialog class="sempre-claro" bind:this={dialogo} aria-label="Fotografar: {serie}" oncancel={(e) => { e.preventDefault(); if (foto) denovo(); else onfecha(); }}>
  <header><span class="cresce"><b>{serie}</b><small>{foto ? 'Confira antes de guardar' : antes ? 'Encaixe na foto anterior' : 'Esta é a primeira. As próximas se encaixam nela'}</small></span><button type="button" class="claro" onclick={onfecha}>Fechar</button></header>
  <div class="quadro">
    {#if erro}<div class="nao"><p role="alert">{erro}</p><div class="linha"><button class="bt" onclick={liga}>Tentar de novo</button><button class="bt tinta" onclick={onarquivo}>Escolher uma foto</button></div></div>
    {:else}<div class="visor" style:aspect-ratio={razao} style:--razao={razao}>
        <!-- svelte-ignore a11y_media_has_caption --><video bind:this={video} playsinline muted class={{ espelho: lado === 'user' }}></video>
        {#if foto}<img class="surge" src={foto.url} alt="A foto que você tirou" />{/if}
        {#if antes && forca}<img src={antes} alt="" style:opacity={forca / 100} />{/if}
        <i class="terco"></i>
      </div>{/if}
  </div>
  {#if !erro}<footer>
    {#if antes}<label><span>Foto anterior</span><input type="range" min="0" max="90" step="5" bind:value={forca} /></label>{/if}
    {#if foto}<div class="linha acoes"><button type="button" class="bt grande" onclick={denovo}>Tirar outra</button><button type="button" class="bt tinta grande" onclick={() => onfoto(foto!.blob)}>Guardar</button></div>
    {:else}<div class="disparo"><span></span><button type="button" class="tira" aria-label="Tirar a foto" disabled={!pronta} onclick={tira}></button>{#if varias}<button type="button" class="claro" onclick={() => { lado = lado === 'user' ? 'environment' : 'user'; void liga(); }}>Virar</button>{:else}<span></span>{/if}</div>{/if}
  </footer>{/if}
</dialog>

<style>
  dialog {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    width: 100vw;
    max-width: none;
    height: 100dvh;
    max-height: none;
    border: 0;
    background: #111214;
    color: #fff;
  }
  dialog:not([open]) {
    display: none;
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 18px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: #c9c9c6;
    font-size: 13px;
  }
  .claro {
    min-height: 44px;
    padding: 0 12px;
    border-radius: var(--r);
    color: #fff;
    font-weight: 550;
  }
  .claro:hover {
    background: rgb(255 255 255 / 0.12);
  }
  .quadro {
    display: grid;
    place-items: center;
    min-height: 0;
    padding: 0 12px;
    container-type: size;
  }
  .visor {
    position: relative;
    width: min(100cqw, calc(100cqh * var(--razao)));
    border-radius: var(--r);
    background: #1d1e21;
    overflow: hidden;
  }
  video,
  .visor img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .espelho {
    transform: scaleX(-1);
  }
  /* Os terços, bem de leve: ajudam a manter a câmera reta. */
  .terco {
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, transparent calc(33.33% - 0.5px), rgb(255 255 255 / 0.35) 0 calc(33.33% + 0.5px), transparent 0 calc(66.66% - 0.5px), rgb(255 255 255 / 0.35) 0 calc(66.66% + 0.5px), transparent 0), linear-gradient(transparent calc(33.33% - 0.5px), rgb(255 255 255 / 0.35) 0 calc(33.33% + 0.5px), transparent 0 calc(66.66% - 0.5px), rgb(255 255 255 / 0.35) 0 calc(66.66% + 0.5px), transparent 0);
    pointer-events: none;
  }
  .nao {
    display: grid;
    justify-items: center;
    gap: 16px;
    max-width: 42ch;
    text-align: center;
  }
  .nao .bt {
    color: var(--tinta);
  }
  footer {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 14px 18px max(18px, env(safe-area-inset-bottom));
  }
  label {
    display: flex;
    align-items: center;
    gap: 12px;
    width: min(100%, 340px);
    min-height: 44px;
    font-size: 13px;
  }
  input {
    flex: 1;
    accent-color: var(--cor);
  }
  .disparo {
    display: grid;
    grid-template-columns: 90px auto 90px;
    align-items: center;
    justify-items: center;
    gap: 20px;
  }
  .tira {
    width: 70px;
    height: 70px;
    border: 4px solid #111214;
    border-radius: 50%;
    background: var(--cor);
    box-shadow: 0 0 0 3px #fff;
    transition: transform 180ms var(--curva);
  }
  .tira:active {
    transform: scale(0.9);
  }
  .tira:disabled {
    opacity: 0.4;
  }
  .acoes {
    width: min(100%, 340px);
  }
  .grande {
    flex: 1;
    min-height: 48px;
    color: var(--tinta);
  }
</style>
