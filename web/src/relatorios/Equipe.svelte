<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pasta } from '../agenda/pasta';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  /** De quem são os números: um botão na faixa que diz o nome escolhido. */
  const { quem, onmuda }: { quem: string; onmuda: (id: string) => void } = $props();
  const nome = $derived(agenda.profissionais.find((x) => x.id === quem)?.nome);
  let de = $state.raw<Origem | null>(null);
</script>

{#if agenda.profissionais.length > 1}<button class="bt" aria-label="De quem: {nome ?? 'toda a equipe'}. Mudar" onclick={(e) => (de = origemDe(e))}>{#if nome}<i style:background={pasta(quem)}></i>{/if}<span class="corta">{nome ?? 'Toda a equipe'}</span><Icone nome="baixo" t={14} /></button>{/if}
{#if de}
  <Pop titulo="De quem?" largura={300} {de} onfecha={() => (de = null)}>{#snippet children(fecha)}<div class="lista">{#each [{ id: '', nome: 'Toda a equipe' }, ...agenda.profissionais] as k (k.id)}<button aria-pressed={k.id === quem} onclick={() => { onmuda(k.id); fecha(); }}>{#if k.id}<i style:background={pasta(k.id)}></i>{/if}<span class="cresce">{k.nome}</span>{#if k.id === quem}<Icone nome="certo" t={18} />{/if}</button>{/each}</div>{/snippet}</Pop>
{/if}

<style>
  .bt {
    max-width: 210px;
  }
  i {
    flex: none;
    width: 4px;
    height: 16px;
    border-radius: 2px;
  }
  .lista {
    display: grid;
    gap: 2px;
    margin: 0 -10px;
  }
  .lista button {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    padding: 6px 10px;
    border-radius: var(--r);
    font-weight: 500;
    text-align: left;
  }
  .lista button:hover,
  .lista [aria-pressed='true'] {
    background: var(--nevoa);
  }
</style>
