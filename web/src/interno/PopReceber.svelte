<script lang="ts">
  import { onMount } from 'svelte';
  import type { Passagem } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Receber o dia de quem saiu: ler, e assinar que leu. As tarefas abertas passam a ser de quem recebe. */
  const { id, p: veio, de, onfecha, onpronto }: { id: Id; p?: Passagem | undefined; de: Origem; onfecha: () => void; onpronto: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let p = $state.raw<Passagem | undefined>(veio);
  let erro = $state('');
  onMount(async () => {
    if (p) return;
    try {
      p = (await le<{ itens: Passagem[] }>('/passagem')).itens.find((x) => x.id === id);
      if (!p) erro = 'Esta passagem não está mais aqui.';
    } catch (e) {
      erro = recado(e);
    }
  });
  const abertas = $derived(p?.tarefas.filter((t) => !t.feita_em) ?? []);
</script>

<Pop titulo={p ? `${p.de.nome} passou o dia` : 'Passagem do dia'} sub={p ? diaFalado(p.dia, sessao.hoje) : ''} {de} tipo="centro" largura={460} {onfecha}>
  {#snippet children(fecha)}
    {#if p}
      <div class="pilha">
        <p class="texto">{p.texto}</p>
        {#if p.tarefas.length}
          <section><h3>{abertas.length ? `${plural(abertas.length, 'tarefa passa', 'tarefas passam')} para você` : 'As tarefas já foram feitas'}</h3>
            <ul>{#each p.tarefas as t, i (t.id)}<li class={['sobe', { feita: t.feita_em }]} style:--i={i}><Icone nome={t.feita_em ? 'certo' : 'lista'} t={18} />{t.texto}</li>{/each}</ul></section>
        {/if}
        <Pin acao="Li e recebi" foco onassina={async (pin) => { await pede('POST', `/passagem/${id}/lida`, { pin }); fecha(); onpronto(); festa.mostra('Dia recebido', abertas.length ? 'As tarefas já estão com você.' : 'Bom trabalho.'); }} />
      </div>
    {:else if erro}<p class="erro" role="alert">{erro}</p>{:else}<p class="apoio">Abrindo a passagem</p>{/if}
  {/snippet}
</Pop>

<style>
  .texto {
    padding: 16px 18px;
    border-radius: var(--r-g);
    background: var(--nevoa);
    font-size: 14px;
    white-space: pre-line;
  }
  ul {
    display: grid;
    gap: 8px;
    margin-top: 10px;
  }
  li {
    display: flex;
    gap: 10px;
  }
  .feita {
    color: var(--tinta-3);
    text-decoration: line-through;
  }
</style>
