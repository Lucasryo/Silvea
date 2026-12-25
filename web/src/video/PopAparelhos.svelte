<script lang="ts">
  import { onMount } from 'svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { nivel } from './aparelho';
  import { video } from './equipe.svelte';

  const { de, onfecha }: { de: Origem; onfecha: () => void } = $props();
  let l = $state.raw<MediaDeviceInfo[]>([]);
  let voz = $state(0);
  const lig = $derived(video.lig);
  const usa = (k: 'video' | 'audio'): string => lig?.meu?.getTracks().find((t) => t.kind === k)?.getSettings().deviceId ?? '';
  const ha = $derived((k: MediaDeviceKind): MediaDeviceInfo[] => l.filter((d) => d.kind === k && d.deviceId));
  onMount(() => {
    const acha = (): void => void navigator.mediaDevices.enumerateDevices().then((x) => (l = x), () => {});
    acha();
    navigator.mediaDevices.addEventListener('devicechange', acha);
    return () => navigator.mediaDevices.removeEventListener('devicechange', acha);
  });
  $effect(() => (lig?.meu ? nivel(lig.meu, (n) => (voz = n)) : undefined));
</script>

<Pop capa="aparelho" titulo="Câmera, som e conexão" {de} largura={360} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      <label class="campo"><span>Câmera</span><select class="entrada" data-foco value={usa('video')} onchange={(e) => void video.troca({ camera: e.currentTarget.value })}>{#each ha('videoinput') as d, i (d.deviceId)}<option value={d.deviceId}>{d.label || `Câmera ${i + 1}`}</option>{:else}<option>Nenhuma câmera aqui</option>{/each}</select></label>
      <label class="campo"><span>Microfone</span><select class="entrada" value={usa('audio')} onchange={(e) => void video.troca({ microfone: e.currentTarget.value })}>{#each ha('audioinput') as d, i (d.deviceId)}<option value={d.deviceId}>{d.label || `Microfone ${i + 1}`}</option>{/each}</select></label>
      <div><span class="rotulo">Sua voz</span><p class="nivel" role="img" aria-label="Nível do microfone"><i style:transform="scaleX({lig?.som ? voz : 0})"></i></p></div>
      <label class="linha"><input type="checkbox" checked={lig?.soVoz} onchange={(e) => void lig?.poeSoVoz(e.currentTarget.checked)} /><span><b>Mandar só a voz</b><small>Ajuda quando a sua internet está fraca. O sistema também faz isso sozinho, e volta quando melhora.</small></span></label>
      {#if lig?.sala.lugar}<p class="apoio">Disse que está em {lig.sala.lugar}.</p>{/if}
      <p class="miudo">Imagem e som vão direto entre os dois aparelhos, cifrados. Nada fica gravado.</p>
    </div>
  {/snippet}
</Pop>

<style>
  .nivel {
    height: 8px;
    margin-top: 6px;
    border-radius: 4px;
    background: var(--bandeja);
    overflow: hidden;
  }
  .nivel i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: 0 0;
    transition: transform 100ms linear;
  }
  .linha {
    align-items: flex-start;
    min-height: var(--alvo);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
