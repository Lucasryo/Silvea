<script lang="ts">
  import type { Alergia, Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { bateDepois, type Bateu } from './depois';

  /** Alergia registrada depois de assinar: diz qual receita assinada bate com ela e leva a cancelar. */
  interface Props { paciente: Id; alergias: Alergia[]; assinadas: Id[]; onabre: (receita: Id) => void; acao?: string }
  const { paciente, alergias, assinadas, onabre, acao = 'Abrir para cancelar' }: Props = $props();
  let l = $state.raw<Bateu[]>([]);
  let falhou = $state(false);
  let vez = $state(0);
  // Só a troca de alergia ou de receita confere de novo: a consulta se relê por outros motivos.
  const quais = $derived(`${alergias.map((a) => a.id).join()} ${assinadas.join()}`);
  $effect(() => {
    void vez;
    const esta = quais;
    falhou = false;
    if (!alergias.length || !assinadas.length) return void (l = []);
    bateDepois(assinadas, paciente).then((x) => esta === quais && (l = x), () => esta === quais && (falhou = true));
  });
</script>

{#each l as x (x.receita + x.remedio)}
  <section class="bateu sobe" role="alert">
    <Icone nome="alerta" /><p class="cresce"><b>A receita assinada leva {x.remedio}.</b> {x.texto} Avise a pessoa e cancele a receita.</p>
    <button type="button" class="bt" onclick={() => onabre(x.receita)}>{acao}</button>
  </section>
{/each}
{#if falhou}<section class="bateu sobe" role="alert"><p class="cresce"><b>Não deu para conferir a receita assinada com a alergia.</b> Confira você.</p><button type="button" class="bt" onclick={() => vez++}>Tentar de novo</button></section>{/if}

<style>
  .bateu {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 14px;
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--critico-suave);
    color: var(--critico);
  }
  p {
    flex: 1 1 240px;
    min-width: 0;
  }
  b {
    font-weight: 600;
  }
</style>
