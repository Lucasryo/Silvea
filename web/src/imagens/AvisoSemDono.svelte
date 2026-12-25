<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';

  /** Uma linha na lista de pacientes, só enquanto houver exame esperando dono. */
  let n = $state(0);
  let de = $state.raw<Origem | null>(null);
  const conta = (): Promise<void> => le<{ total: number }>('/imagens/sem-dono?so_total=true').then((r) => void (n = r.total), () => {});
  onMount(() => {
    void conta();
    return vigia(['imagem'], () => void conta());
  });
</script>

{#if n}<button class="sem sobe" onclick={(e) => (de = origemDe(e))}><b class="cresce">{plural(n, 'exame de imagem chegou', 'exames de imagem chegaram')} sem dono</b><span>Dizer de quem é</span></button>{/if}
{#if de}{#await import('./SemDono.svelte') then { default: SemDono }}{#if de}<SemDono {de} onfecha={() => (de = null)} onmudou={conta} />{/if}{/await}{/if}

<style>
  .sem {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: var(--alvo-g);
    margin-bottom: 14px;
    padding: 8px 14px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--suave);
    text-align: left;
  }
</style>
