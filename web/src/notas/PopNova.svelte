<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import ParaQuem from './ParaQuem.svelte';
  import type { Nota, Tomador } from './tipos';

  /** O cadastro não basta: a pessoa diz para quem é a nota, e ela nasce para conferir. */
  const { ids, valor, nome, de, onfecha, onfez }: { ids: Id[]; valor: number; nome: string; de: Origem; onfecha: () => void; onfez: (n: Nota) => void } = $props();
  const id = uuid7();
  let t = $state.raw<Tomador | null>(null);
  let erro = $state('');
  let indo = $state(false);
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!t || indo) return;
    indo = true;
    erro = '';
    try {
      const n = await pede<Nota>('POST', '/notas', { id, lancamentos: ids, tomador: t }, { repete: true });
      fecha();
      onfez(n);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="papel" titulo={nome ? 'Falta o CPF para a nota' : 'Para quem é a nota?'} sub="{reais(valor)}{nome ? `, ${nome}` : ''}. Vale só para esta nota, o cadastro não muda." tipo="centro" {de} largura={480} {onfecha}>
  {#snippet children(fecha)}<form id="nova" onsubmit={(e) => manda(e, fecha)}><ParaQuem valor={nome ? { nome, documento: '' } : null} bind:t />{#if erro}<p class="erro" role="alert">{erro}</p>{/if}</form>{/snippet}
  {#snippet pe()}<span class="cresce"></span><button class="bt tinta" form="nova" disabled={!t || indo}>Conferir a nota</button>{/snippet}
</Pop>
