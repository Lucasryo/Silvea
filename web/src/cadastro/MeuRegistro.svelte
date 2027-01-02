<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { FichaBase } from './campos';
  import { grava } from './grava';
  import { leRegistro } from './registro';

  /** O registro de quem está na tela, num campo só, no lugar em que ele faz falta. Guardou, o pedido some sozinho. Quem foi
   *  convidado para atender e ainda não tem agenda ganha a dela aqui. */
  const { foco = false }: { foco?: boolean } = $props();
  let t = $state(''), erro = $state(''), indo = $state(false);
  const exemplo = $derived(pal.conselho && `${pal.conselho} 000000 SP`);
  /** O que vai sair no papel aparece antes de guardar: número lido errado se vê aqui. */
  const lido = $derived(leRegistro(t, pal.conselho));
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (lido.pede) return void (erro = lido.pede);
    indo = true;
    erro = '';
    try {
      const { id, profissional_id } = sessao.eu!.usuario, r = `/profissionais/${profissional_id}/ficha`, v = { conselho: lido.conselho, numero: lido.numero, uf: lido.uf };
      if (profissional_id) await grava(r, await le<FichaBase>(r), v, 'É o meu registro no conselho');
      else {
        await pede('POST', '/meu-registro', v);
        void agenda.recarrega();
      }
      await sessao.mudou(id);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="linha" onsubmit={guarda} novalidate>
  <!-- svelte-ignore a11y_autofocus -->
  <input class="entrada cresce" aria-label="O seu registro no conselho" aria-invalid={erro ? true : undefined} maxlength="40" autocomplete="off" autocapitalize="characters" placeholder={exemplo} autofocus={foco} bind:value={t} oninput={() => (erro = '')} />
  <button class="bt" disabled={indo || !t.trim()}>{indo ? 'Guardando' : 'Guardar'}</button>
</form>
{#if erro}<p class="erro" role="alert">{erro}</p>{:else if !lido.pede}<p class="sai" role="status">No papel sai <b>{lido.conselho} {lido.numero} {lido.uf}</b></p>{/if}

<style>
  .entrada {
    min-width: 0;
  }
  .erro,
  .sai {
    margin-top: 6px;
  }
  .sai {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
