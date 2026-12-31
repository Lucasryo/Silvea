<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { leRegistro, type FichaBase } from './campos';
  import { grava } from './grava';

  /** O registro de quem está na tela, num campo só, no lugar em que ele faz falta. Guardou, o pedido some sozinho. */
  const { foco = false }: { foco?: boolean } = $props();
  let t = $state(''), erro = $state(''), indo = $state(false);
  const exemplo = $derived(pal.conselho && `${pal.conselho} 000000 SP`);
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo) return;
    const lido = leRegistro(t.trim());
    if (!lido.conselho || !lido.numero || !lido.uf) return void (erro = `Escreva o conselho, o número e o estado${exemplo ? `, como ${exemplo}` : ''}.`);
    indo = true;
    erro = '';
    try {
      const { id, profissional_id } = sessao.eu!.usuario, r = `/profissionais/${profissional_id}/ficha`;
      await grava(r, await le<FichaBase>(r), lido);
      await sessao.mudou(id);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="linha" onsubmit={guarda} novalidate>
  <!-- svelte-ignore a11y_autofocus -->
  <input class="entrada cresce" aria-label="O seu registro no conselho" aria-invalid={erro ? true : undefined} maxlength="40" autocomplete="off" autocapitalize="characters" placeholder={exemplo} autofocus={foco} bind:value={t} />
  <button class="bt" disabled={indo || !t.trim()}>{indo ? 'Guardando' : 'Guardar'}</button>
</form>
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

<style>
  .entrada {
    min-width: 0;
  }
  .erro {
    margin-top: 6px;
  }
</style>
