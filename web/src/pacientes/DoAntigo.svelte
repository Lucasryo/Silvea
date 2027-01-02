<script lang="ts">
  import type { Trazido } from '../atendimento/linha';
  import { le } from '../nucleo/api';
  import type { Id } from '../nucleo/tipos';

  /** O que o sistema antigo sabia da pessoa e não tem campo aqui. Quem nunca mudou de sistema não vê nada. */
  const { id }: { id: Id } = $props();
  let v = $state.raw<{ itens: Trazido[]; codigos: { fonte: string; codigo: string }[] } | null>(null);
  $effect(() => {
    v = null;
    const qual = id;
    void le<NonNullable<typeof v>>(`/pacientes/${qual}/trazidos?tipo=cadastro`).then((r) => qual === id && (v = r), () => {});
  });
</script>

{#if v && (v.itens.length || v.codigos.length)}
  <section class="cartao surge">
    <h2>Trouxe do outro sistema</h2>
    <dl>{#each v.codigos as c (c.fonte + c.codigo)}<div><dt>{c.fonte === 'Sistema antigo' ? 'Código que tinha lá' : `Código em ${c.fonte}`}</dt><dd>{c.codigo}</dd></div>{/each}</dl>
    {#each v.itens as t (t.id)}<p>{t.texto}</p>{/each}
  </section>
{/if}

<style>
  section {
    min-width: 0;
    padding: 14px 18px;
  }
  h2 {
    margin-bottom: 8px;
  }
  dl div {
    display: flex;
    gap: 14px;
    padding: 4px 0;
  }
  dt {
    color: var(--tinta-2);
  }
  p {
    margin-top: 8px;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
