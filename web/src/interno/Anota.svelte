<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { recado } from '../nucleo/api';
  import { copia } from '../nucleo/guarda';
  import { avisos } from '../nucleo/avisos.svelte';
  import type { Tarefa } from '../gestao/tipos';
  import { cria, lida, quandoVence } from './tarefas';

  /** Um campo só, sempre à mão: o telefone tocou, escreve, Enter. O prazo sai da própria frase. */
  const { oncriou, dica = ['CRM', 'CRO'].includes(pal.conselho) ? 'Anote: ligar para o laboratório às 15h' : 'Anote: mandar o recibo às 15h' }: { oncriou?: (t: Tarefa) => void; dica?: string } = $props();
  const rascunho = copia<string>('anota', () => 0);
  let texto = $state(rascunho.le() ?? '');
  let indo = $state(false);
  const l = $derived(lida(texto));

  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!l.texto || indo) return;
    indo = true;
    try {
      const t = await cria({ texto: l.texto, prazo: l.prazo });
      texto = '';
      rascunho.tira();
      avisos.mostra(`Anotado: ${t.texto}`);
      oncriou?.(t);
    } catch (x) {
      avisos.ruim(recado(x));
    }
    indo = false;
  }
</script>

<form onsubmit={guarda} class={{ cheio: texto }}>
  
  <input aria-label="Anotar uma tarefa para você" placeholder={dica} maxlength="300" bind:value={texto} oninput={() => rascunho.poe(texto)} />
  {#if l.prazo}<span class="etiqueta cor surge">{quandoVence(l.prazo)}</span>{/if}
  {#if texto}<button class="bt tinta surge" disabled={!l.texto || indo}>Anotar</button>{/if}
</form>

<style>
  form {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 3px 4px 3px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    color: var(--tinta-2);
    transition: border-color 180ms, box-shadow 180ms;
  }
  form:focus-within {
    border-color: var(--cor);
    box-shadow: 0 0 0 1px var(--cor);
  }
  input {
    flex: 1;
    min-width: 0;
    height: var(--alvo);
    border: 0;
    outline: 0;
    background: none;
    color: var(--tinta);
    text-overflow: ellipsis;
  }
  .etiqueta {
    white-space: nowrap;
  }
</style>
