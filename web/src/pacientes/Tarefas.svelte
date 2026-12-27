<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { passos } from '../desfazer/passos.svelte';
  import type { Tarefa } from '../gestao/tipos';
  import { CARGOS, conclui, quandoVence } from '../interno/tarefas';
  import { le } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import type { Id, Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';

  /** O que a equipe ficou de fazer por esta pessoa. Cada um só vê as que já podia ver, e sem nada a fazer a parte some. */
  const { id }: { id: Id } = $props();
  let l = $state.raw<Tarefa[]>([]);
  let de = '';
  let indo = $state<Id | null>(null);
  async function busca(x: Id): Promise<void> {
    const r = await le<Lista<Tarefa>>(`/tarefas?paciente_id=${x}`).catch(() => null);
    // `de` e não `id`: a resposta pode chegar com a ficha já fechada.
    if (r && x === de) l = r.itens;
  }
  $effect(() => {
    const x = id;
    // Desfez o feito: a tarefa volta para a lista.
    void passos.vez;
    untrack(() => {
      if (x !== de) l = [];
      de = x;
      void busca(x);
    });
  });
  onMount(() => aoVivo.ouve('mudou', (d) => {
    if ((d as Mudou).tipo === 'tarefa') void busca(id);
  }));
  const cargo = (c: Tarefa['para_cargo']): string => CARGOS.find((k) => k.v === c)?.t ?? '';
  const diz = (t: Tarefa): string => [t.para ? (t.para.id === sessao.eu?.usuario.id ? 'Com você' : `Com ${t.para.nome}`) : cargo(t.para_cargo), t.prazo && quandoVence(t.prazo)].filter(Boolean).join(', ');
  async function faz(t: Tarefa): Promise<void> {
    indo = t.id;
    await conclui(t, () => (l = l.filter((x) => x.id !== t.id)));
    indo = null;
  }
</script>

{#if l.length}
  <section class="sobe" aria-label="A fazer">
    <h2>A fazer</h2>
    <ul>
      {#each l as t (t.id)}
        <li><button class="bt so" aria-label="Marcar como feita: {t.texto}" disabled={indo === t.id} onclick={() => faz(t)}><Icone nome="certo" /></button><p><b>{t.texto}</b><small class={{ passou: t.prazo && Date.parse(t.prazo) < sessao.agora }}>{diz(t)}</small></p></li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  h2 {
    margin-bottom: 8px;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 550;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
    line-height: 1.3;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .passou {
    color: var(--atencao);
  }
</style>
