<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import Grupo from '../config/Grupo.svelte';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';

  /** Trazer de outro lugar, sem sair do Primeiro dia: o arquivo do sistema antigo ou uma planilha, com a conferência ali mesmo. */
  interface Props { titulo: string; planilha: Id | null; temGente: boolean; /** É o passo inteiro, e não a saída de quem está marcando. */ passo?: boolean; onmudou: () => void }
  let { titulo, planilha = $bindable(), temGente, passo = false, onmudou }: Props = $props();
  let excel = $state(false);
</script>

{#if planilha}
  <div><button class="bt solto volta" onclick={() => (planilha = null)}><Icone nome="esq" />{temGente && !passo ? 'Voltar às vagas' : 'Outra planilha'}</button>
  {#await import('../importar/Uma.svelte')}<Osso n={5} />{:then { default: Uma }}<Uma id={planilha} {onmudou} />{/await}</div>
{:else}
  <Grupo {titulo} sub="Você confere antes, e tudo que entra se desfaz">
    {#if passo}{@render daPlanilha()}{/if}
    <a class="de" href="/importar/mudanca?volta=comecar" {@attach liga}><b class="cresce">O arquivo do outro sistema</b><small>O ZIP inteiro</small></a>
    {#if !passo}{@render daPlanilha()}{/if}
    {#if passo}<button type="button" class="de" onclick={(e) => ajuda.abre({ assunto: `Trazer os ${pal.uns} de outro sistema`, texto: 'Estou no Primeiro dia e ainda não tenho o arquivo. O sistema que eu uso hoje é o ', de: origemDe(e) })}><b class="cresce">Ainda não tenho o arquivo</b><small>A Silvea diz como pedir</small></button>{/if}
  </Grupo>
{/if}

{#snippet daPlanilha()}
  <button type="button" class="de" aria-expanded={excel || passo} disabled={passo} onclick={() => (excel = !excel)}><b class="cresce">Uma planilha</b><small>Excel ou CSV</small></button>
  {#if excel || passo}<div class="excel surge">{#await import('../importar/Traz.svelte') then { default: Traz }}<Traz tipos={['pacientes', 'agenda']} onpronto={(id) => void (planilha = id)} />{/await}</div>{/if}
{/snippet}

<style>
  .volta {
    margin-bottom: 12px;
  }
  .de {
    display: flex;
    width: 100%;
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 9px 14px;
    color: inherit;
    text-align: left;
    text-decoration: none;
  }
  .de:not(:first-child) {
    border-top: 1px solid var(--linha);
  }
  .de:not(:disabled):hover {
    background: var(--nevoa);
  }
  .de:disabled {
    opacity: 1;
    cursor: default;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .excel {
    border-top: 1px solid var(--linha);
  }
</style>
