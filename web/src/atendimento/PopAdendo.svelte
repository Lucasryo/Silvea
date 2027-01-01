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
  /** O mesmo texto vai sempre com o mesmo número: se a resposta se perdeu, assinar de novo não cria outro adendo, que não sai mais do prontuário. */
  let ultimo = { id: '', texto: '' };
  async function assina(pin: string): Promise<void> {
    const t = texto.trim();
    if (ultimo.texto !== t) ultimo = { id: uuid7(), texto: t };
    await pede('POST', `/atendimentos/${atendimento}/adendos`, { ...ultimo, pin }, { repete: true });
    await onassinado();
  }
</script>

<Pop capa="papel" titulo="Complemento (adendo)" sub="O texto encerrado fica como está. O complemento entra logo abaixo." {de} largura={440} {onfecha}>
  {#snippet children(fechaPop)}
    <div class="pilha">
      <label class="campo"><span>O que faltou dizer?</span><textarea class="entrada" rows="4" maxlength="10000" data-foco bind:value={texto}></textarea></label>
      {#if dita}<div class="linha quebra"><Ditar ondito={(t) => (texto += pontua(t, texto))} /></div>{#if voz.parcial}<p class="apoio">{voz.parcial}</p>{/if}{/if}
      <Pin acao="Assinar o complemento" pronto={texto.trim().length > 2} onassina={async (pin) => { await assina(pin); texto = ''; fechaPop(); avisos.mostra('Complemento assinado'); }} />
    </div>
  {/snippet}
</Pop>
