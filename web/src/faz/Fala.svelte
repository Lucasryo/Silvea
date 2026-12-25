<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { noAndroid } from '../nucleo/noapp';
  import { voz } from '../atendimento/voz.svelte';

  /** Falar o pedido. Um toque liga e desliga; segurar o botão ou Alt V ouve enquanto está apertado. */
  const { ondito, onvindo, onfim }: { ondito: (t: string) => void; onvindo: (t: string) => void; /** Parou de ouvir. */ onfim?: () => void } = $props();
  let ouvia = false;
  $effect(() => {
    if (voz.estado === 'ouvindo') ouvia = true;
    else if (ouvia && voz.estado === 'parado') {
      ouvia = false;
      untrack(() => onfim?.());
    }
  });
  let desde = 0;
  export function aperta(): void {
    desde = Date.now();
    if (voz.estado === 'parado') void voz.comeca(ondito);
    else {
      desde = 0;
      voz.para();
    }
  }
  export function solta(): void {
    if (desde && Date.now() - desde > 450 && voz.estado === 'ouvindo') voz.para();
    desde = 0;
  }
  $effect(() => onvindo(voz.parcial));
  onDestroy(() => voz.para());
</script>

<!-- O toque não tira o cursor da frase. -->
<button type="button" class={['bt falar', { tinta: voz.estado === 'ouvindo' }]} title="Segure Alt V e fale" aria-pressed={voz.estado === 'ouvindo'}
  onpointerdown={(e) => { e.preventDefault(); aperta(); }} onpointerup={solta} onclick={(e) => e.detail === 0 && aperta()}>{voz.estado === 'ouvindo' ? 'Parar' : voz.estado === 'abrindo' ? 'Abrindo' : 'Falar'}</button>
{#if voz.estado === 'avisa'}
  <div class="nota surge" role="group" aria-label="Antes de falar">
    <p>O som vai para o serviço de voz do seu {noAndroid ? 'celular' : 'navegador'} e volta como texto. A Silvea não guarda o som.</p>
    <button type="button" class="bt tinta" onclick={() => voz.aceita()}>Entendi, falar</button><button type="button" class="bt solto" onclick={() => voz.para()}>Agora não</button>
  </div>
{:else if voz.erro}<p class="nota erro" role="alert">{voz.erro}</p>{/if}

<style>
  .falar {
    flex: none;
  }
  .nota {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    order: 9;
    width: 100%;
    font-size: 13px;
  }
  .nota p {
    flex: 1 1 100%;
    color: var(--tinta-2);
  }
</style>
