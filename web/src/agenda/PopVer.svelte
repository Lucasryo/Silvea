<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { agenda } from './estado.svelte';
  import { visao } from './visao.svelte';

  /** No celular, tudo que muda o que se vê mora num controle só, junto do que se usa menos. */
  interface Props { de: Origem; onfecha: () => void; acoes: { nome: string; faz: (de: Origem) => void }[] }
  const { de, onfecha, acoes }: Props = $props();
</script>

<Pop titulo={visao.estreita ? 'Ver a agenda' : 'Mais da agenda'} {de} largura={visao.estreita ? 360 : 260} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if visao.estreita}
      <Segmento cheio nome="Ver" opcoes={[{ v: 'dia', t: 'Dia' }, { v: 'semana', t: 'Semana' }]} valor={visao.modo} onmuda={(v) => { visao.modo = v; visao.coluna = 0; }} />
      {#if visao.modo === 'dia'}
        {#if visao.reparte}<Segmento cheio nome="Colunas" opcoes={[{ v: 'prof', t: 'Por profissional' }, { v: 'sala', t: 'Por sala' }]} valor={visao.por} onmuda={(v) => { visao.por = v; visao.coluna = 0; }} />{/if}
      {:else}
        <div role="radiogroup" aria-label="Profissional" class="quem">
          {#each agenda.profissionais as p (p.id)}
            <button role="radio" aria-checked={p.id === visao.profId} onclick={() => { visao.prof = p.id; fecha(); }}><Rosto nome={p.nome} t={32} /><span class="cresce">{p.nome}</span>{#if p.id === visao.profId}<Icone nome="certo" />{/if}</button>
          {/each}
        </div>
      {/if}
      {/if}
      {#if acoes.length}
        <div class={['mais', { so: !visao.estreita }]}>
          {#each acoes as a (a.nome)}<button onclick={() => { const daqui = de; fecha(); setTimeout(() => a.faz(daqui), 160); }}>{a.nome}</button>{/each}
        </div>
      {/if}
    </div>
  {/snippet}
</Pop>

<style>
  .quem,
  .mais {
    display: grid;
  }
  .mais {
    padding-top: 8px;
    border-top: 1px solid var(--linha);
  }
  .so {
    padding: 0;
    border: 0;
  }
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: var(--alvo-g);
    padding: 0 8px;
    border-radius: var(--r);
    font-weight: 600;
  }
  button:hover,
  [aria-checked='true'] {
    background: var(--suave);
  }
</style>
