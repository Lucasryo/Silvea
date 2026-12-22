<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { CANCELA, nomeDa, TROCA } from './regra';
  import type { Nota } from './tipos';

  /** Por que a nota sai de cena. A emitida pede PIN, porque quem cancela é o governo. A que nunca saiu, só o motivo. */
  const { n, trocar, de, onfecha, onfeito }: { n: Nota; trocar: boolean; de: Origem; onfecha: () => void; onfeito: (n: Nota) => void } = $props();
  const emitida = $derived(n.situacao === 'emitida');
  const id = uuid7();
  let codigo = $state<string | null>(null);
  let texto = $state('');
  let erro = $state('');
  let indo = $state(false);
  const minimo = $derived(emitida ? 15 : 5);
  const vale = $derived(trocar ? codigo !== null : texto.trim().length >= minimo && (!emitida || codigo !== null));
  async function manda(fecha: () => void, pin?: string): Promise<void> {
    const x = trocar
      ? await pede<Nota>('POST', `/notas/${n.id}/substituir`, { id, codigo }, { repete: true })
      : await pede<Nota>('POST', `/notas/${n.id}/cancelar`, { versao: n.versao, motivo: texto.trim(), ...(emitida && { codigo: Number(codigo), pin }) }, { repete: true });
    fecha();
    onfeito(x);
    if (!trocar && emitida) avisos.mostra(`${nomeDa(n)} cancelada. O pagamento continua no caixa`);
  }
  async function semPin(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!vale || indo) return;
    indo = true;
    erro = '';
    try {
      await manda(fecha);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop titulo={trocar ? 'Trocar por outra nota' : emitida ? `Cancelar a ${nomeDa(n).toLowerCase()}?` : 'Descartar esta nota?'} sub={trocar ? 'A nova começa igual a esta, para você corrigir. Esta vale até a nova sair.' : `${reais(n.valor)}. O pagamento continua no caixa.`} tipo="centro" {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    {#if trocar || !emitida}
      <form class="pilha" onsubmit={(e) => semPin(e, fecha)}>
        {#if trocar}<Chips nome="Por quê?" opcoes={TROCA} valor={codigo} onmuda={(c) => (codigo = c)} />
        {:else}<label class="campo"><span>Por quê?</span><input class="entrada" maxlength="200" data-foco bind:value={texto} /></label>{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={!vale || indo}>{trocar ? 'Começar a nova' : 'Descartar'}</button>
      </form>
    {:else}
      <div class="pilha">
        <Chips nome="Por quê?" opcoes={CANCELA} valor={codigo} onmuda={(c) => (codigo = c)} />
        <label class="campo"><span>Explique ao governo</span><textarea class="entrada" rows="2" maxlength="255" bind:value={texto}></textarea><small class="apoio" aria-live="polite">{texto.trim().length < minimo ? `Faltam ${minimo - texto.trim().length} letras` : 'Vai junto do pedido.'}</small></label>
        <Pin acao="Cancelar com meu PIN" pronto={vale} onassina={(p) => manda(fecha, p)} />
      </div>
    {/if}
  {/snippet}
</Pop>
