<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { uuid7 } from '../../nucleo/id';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio } from '../../nucleo/tempo';
  import type { Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { escreve } from '../numero';
  import type { Plano, PlanoCurto } from './tipos';

  /** Por onde começar um plano: o último desta pessoa, um guardado da clínica ou a folha em branco. */
  const { paciente, nome, de, onfecha, onabre = (x) => rota.vai(`/plano/${x}`) }: { paciente: string; nome: string; de?: Origem | undefined; onfecha: () => void; onabre?: (id: string) => void } = $props();
  let dela = $state.raw<PlanoCurto[] | null>(null);
  let modelos = $state.raw<PlanoCurto[]>([]);
  let erro = $state('');
  let indo = $state(false);
  /** Quem já tem plano quase sempre ajusta o que tem: o rascunho aberto, o que está valendo ou o mais novo. */
  const provavel = $derived(dela?.find((x) => x.situacao === 'rascunho') ?? dela?.find((x) => x.situacao === 'valendo') ?? dela?.[0]);
  const id = uuid7();
  const edita = sessao.pode('EditarProntuario');
  onMount(() => {
    le<{ itens: PlanoCurto[] }>(`/pacientes/${paciente}/planos-alimentares`).then((r) => (dela = r.itens), (e: unknown) => ((dela = []), (erro = recado(e))));
    if (edita) le<{ itens: PlanoCurto[] }>('/modelos-alimentares').then((r) => (modelos = r.itens), () => {});
  });
  async function cria(x: PlanoCurto | null): Promise<void> {
    indo = true;
    try {
      const p = await pede<Plano>('POST', `/pacientes/${paciente}/planos-alimentares`, { id, nome: x?.nome ?? 'Plano alimentar', ...(x && { a_partir_de: x.id }) }, { repete: true });
      onabre(p.id);
      onfecha();
    } catch (e) {
      erro = recado(e);
      indo = false;
    }
  }
</script>

<Pop capa="prato" titulo="Plano alimentar" sub={nome} {de} largura={440} {onfecha}>
  {#snippet children()}
    {#if !dela}<Osso n={3} alto={48} />{:else}
      {#if edita}
        <div class="pilha">
          {#if provavel}{const x = $derived(provavel)}<button class="bt tinta todo" data-foco disabled={indo} onclick={() => (x.situacao === 'rascunho' ? (onabre(x.id), onfecha()) : void cria(x))}>{x.situacao === 'rascunho' ? 'Continuar o rascunho' : 'Partir do último'}</button>{/if}
          <button class={['bt todo', { tinta: !provavel }]} data-foco={provavel ? undefined : true} disabled={indo} onclick={() => cria(null)}>Começar em branco</button>
        </div>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if dela.length}<h3>De {nome.split(' ')[0]}</h3>{#each dela as x (x.id)}<div class="l"><button onclick={() => { onabre(x.id); onfecha(); }}><b>{x.nome}</b><small>{[{ valendo: 'Valendo', rascunho: 'Rascunho', encerrado: 'Encerrado', modelo: '' }[x.situacao], x.de && `desde ${diaCheio(x.de)}`, x.kcal && `${escreve(x.kcal, 0)} kcal`].filter(Boolean).join(', ')}</small></button>{#if edita}<button class="bt solto" disabled={indo} onclick={() => cria(x)}>Partir deste</button>{/if}</div>{/each}{/if}
      {#if modelos.length}<h3>Guardados pela clínica</h3>{#each modelos as x (x.id)}<div class="l"><span><b>{x.nome}</b>{#if x.kcal}<small>{escreve(x.kcal, 0)} kcal</small>{/if}</span><button class="bt solto" disabled={indo} onclick={() => cria(x)}>Partir deste</button></div>{/each}{/if}
      {#if !dela.length && !edita}<p class="apoio">Nenhum plano ainda. Quem atende monta.</p>{/if}
    {/if}
  {/snippet}
</Pop>

<style>
  h3 {
    margin: 16px 0 4px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .l {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 50px;
    border-top: 1px solid var(--linha);
  }
  .l > :first-child {
    flex: 1;
    min-height: 48px;
    align-content: center;
    text-align: left;
  }
  button:hover > b {
    color: var(--link);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
