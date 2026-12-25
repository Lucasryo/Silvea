<script lang="ts">
  import { conversas } from '../nucleo/conversas.svelte';
  import type { Cargo, Id } from '../nucleo/tipos';
  import Rosto from '../pecas/Rosto.svelte';
  import { CARGOS } from './tarefas';

  /** Para quem: uma pessoa, um cargo inteiro ou eu. */
  export type Alvo = { para?: Id; para_cargo?: Cargo };
  const { valor, onmuda, cargos = true, eu = true }: { valor: Alvo; onmuda: (a: Alvo) => void; cargos?: boolean; eu?: boolean } = $props();
  const nada = $derived(!valor.para && !valor.para_cargo);
</script>

<div role="radiogroup" aria-label="Para quem">
  {#if eu}<button type="button" class="pilula" role="radio" aria-checked={nada} onclick={() => onmuda({})}>Para mim</button>{/if}
  {#each conversas.gente as p (p.id)}<button type="button" class="pilula gente" role="radio" aria-checked={valor.para === p.id} onclick={() => onmuda({ para: p.id })}><Rosto nome={p.nome} t={26} />{p.nome}</button>{/each}
  {#if cargos && conversas.gente.length}{#each CARGOS as c (c.v)}<button type="button" class="pilula" role="radio" aria-checked={valor.para_cargo === c.v} onclick={() => onmuda({ para_cargo: c.v })}>Toda a {c.t === 'Quem atende' ? 'equipe que atende' : c.t.toLowerCase().replace('financeiro', 'equipe do financeiro')}</button>{/each}{/if}
</div>

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .gente {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 9px;
  }
</style>
