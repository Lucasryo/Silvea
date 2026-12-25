<script lang="ts">
  import { semAcento } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Modelo } from './tipos';
  /** Todos os relatórios que a pessoa pode abrir, pela pergunta que respondem. */
  const { itens, atual, de, onescolhe, onfecha }: { itens: Modelo[]; atual: string; de: Origem; onescolhe: (id: string) => void; onfecha: () => void } = $props();
  let texto = $state('');
  const achados = $derived.by(() => {
    const p = semAcento(texto).split(/\s+/).filter(Boolean);
    return itens.filter((m) => p.every((x) => semAcento(`${m.grupo} ${m.nome} ${m.diz}`).includes(x)));
  });
  const grupos = $derived([...new Set(achados.map((m) => m.grupo))].map((g) => ({ g, v: achados.filter((m) => m.grupo === g) })));
</script>

<Pop capa="grafico" titulo="O que você quer saber?" tipo="centro" largura={860} {de} {onfecha}>
  {#snippet children(fecha)}
    <label class="so-leitor" for="qual-relatorio">Procurar relatório</label>
    <input id="qual-relatorio" class="entrada" data-foco placeholder="Faltas, Pix, convênio, quem não voltou" bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && achados[0]) { onescolhe(achados[0].id); fecha(); } }} />
    {#each grupos as x (x.g)}
      <h3>{x.g}</h3>
      <div class="grade">
        {#each x.v as m, i (m.id)}
          <button class={['sobe', { este: m.id === atual }]} style:--i={i} aria-current={m.id === atual ? 'true' : undefined} onclick={() => { onescolhe(m.id); fecha(); }}><span class="cresce"><b>{m.nome}</b><small>{m.diz}</small></span>{#if m.id === atual}<Icone nome="certo" />{/if}</button>
        {/each}
      </div>
    {:else}<p class="apoio nada">Nenhum relatório fala disso. Tente outra palavra.</p>{/each}
  {/snippet}
</Pop>

<style>
  h3 {
    margin: 20px 0 8px;
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 4px 12px;
    margin: 0 -12px;
  }
  button {
    display: flex;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--r);
    transition: background-color 180ms;
  }
  button:hover {
    background: var(--nevoa);
  }
  .este,
  .este:hover {
    background: var(--suave);
    color: var(--link);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    line-height: 1.4;
    color: var(--tinta-2);
  }
  .nada {
    margin-top: 18px;
  }
</style>
