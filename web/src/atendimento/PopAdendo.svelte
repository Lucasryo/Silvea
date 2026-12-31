<script lang="ts">
  import { avisos } from '../nucleo/avisos.svelte';
  import { pede } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { pontua } from './ditado';
  import Ditar from './Ditar.svelte';
  import { voz } from './voz.svelte';

  /** O que faltou no texto já encerrado. Fechar sem assinar guarda o que foi escrito. */
  interface Props { atendimento: string; texto: string; dita: boolean; de: Origem; onfecha: () => void; onassinado: () => Promise<void> }
  let { atendimento, texto = $bindable(), dita, de, onfecha, onassinado }: Props = $props();
</script>

<Pop capa="papel" titulo="Adendo" sub="O texto encerrado fica como está. O adendo entra logo abaixo." {de} largura={440} {onfecha}>
  {#snippet children(fechaPop)}
    <div class="pilha">
      <label class="campo"><span>O que faltou dizer?</span><textarea data-guardado class="entrada" rows="4" maxlength="10000" data-foco bind:value={texto}></textarea></label>
      {#if dita}<div class="linha quebra"><Ditar ondito={(t) => (texto += pontua(t, texto))} /></div>{#if voz.parcial}<p class="apoio">{voz.parcial}</p>{/if}{/if}
      <Pin acao="Assinar o adendo" pronto={texto.trim().length > 2} onassina={async (pin) => { await pede('POST', `/atendimentos/${atendimento}/adendos`, { id: uuid7(), texto: texto.trim(), pin }); await onassinado(); texto = ''; fechaPop(); avisos.mostra('Adendo assinado'); }} />
    </div>
  {/snippet}
</Pop>
