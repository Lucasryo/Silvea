<script lang="ts">
  import { le, recado } from '../../nucleo/api';
  import type { Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { comprasEmTexto, pesoDe, quantoDe } from './regra';
  import type { Compras } from './tipos';

  const { id, nome, de, onfecha }: { id: string; nome: string; de?: Origem | undefined; onfecha: () => void } = $props();
  let dias = $state(7);
  let l = $state.raw<Compras | null>(null);
  let erro = $state('');
  let copiou = $state(false);
  $effect(() => {
    const d = dias;
    copiou = false;
    le<Compras>(`/planos-alimentares/${id}/compras?dias=${d}`).then((r) => d === dias && ((l = r), (erro = '')), (e: unknown) => (erro = recado(e)));
  });
</script>

<Pop capa="tarefa" titulo="Lista de compras" sub={nome} {de} tipo="gaveta" largura={480} {onfecha}>
  {#snippet children()}
    <div class="linha larga quebra topo"><div class="linha" role="group" aria-label="Para quantos dias">{#each [1, 7, 15, 30] as d (d)}<button class="pilula" aria-pressed={dias === d} data-foco={d === 7 || undefined} onclick={() => (dias = d)}>{d === 1 ? '1 dia' : `${d} dias`}</button>{/each}</div>
      <button class="bt" disabled={!l?.grupos.length} onclick={() => navigator.clipboard.writeText(comprasEmTexto(l!.grupos, dias)).then(() => (copiou = true), () => (erro = 'Não deu para copiar.'))}>{copiou ? 'Copiada' : 'Copiar a lista'}</button></div>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if !l}<Osso n={6} alto={34} />{:else}
      {#each l.grupos as g, i (g.nome)}<section class="sobe" style:--i={i}><h3>{g.nome}</h3>{#each g.itens as x (x.nome)}<p><span>{x.nome}</span><b>{pesoDe(x.gramas)}{#if x.medida && x.quantidade}<small>{quantoDe(x)}</small>{/if}</b></p>{/each}</section>{:else}<p class="apoio">O plano ainda não tem comida.</p>{/each}
      <p class="miudo">Conta só o alimento principal, sem as trocas. Receita vira ingrediente. O peso é o do prato: o que se cozinha pesa outro tanto no mercado.</p>
    {/if}
  {/snippet}
</Pop>

<style>
  .topo {
    margin-bottom: 14px;
  }
  h3 {
    margin-top: 14px;
    padding-bottom: 4px;
    border-bottom: 1px solid var(--linha-forte);
    color: var(--tinta-2);
    font-size: 13px;
  }
  section p {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
    padding: 7px 0;
    border-bottom: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
    text-align: right;
    white-space: nowrap;
  }
  small {
    margin-left: 8px;
    color: var(--tinta-2);
    font-weight: 400;
  }
  .miudo {
    margin-top: 12px;
  }
</style>
