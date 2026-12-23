<script lang="ts">
  import { onMount } from 'svelte';
  import { le, recado } from '../../nucleo/api';
  import type { Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { conhece, type Mesa } from './mesa.svelte';
  import { dizDiferenca, emGramas, quantoDe } from './regra';
  import type { Item, Porcao, Refeicao, Troca } from './tipos';

  /** As trocas nascem do alimento e já vêm na quantidade que iguala a caloria. Marcar deixa a pessoa escolher em casa; trocar muda o plano. */
  const { m, r, i, de, onfecha }: { m: Mesa; r: Refeicao; i: Item; de: Origem; onfecha: () => void } = $props();
  let l = $state.raw<Troca[] | null>(null);
  let erro = $state('');
  let mostra = $state(6);
  onMount(() => void le<{ itens: Troca[] }>(`/alimentos/${i.alimento_id}/trocas?gramas=${i.gramas}`).then((x) => { conhece(x.itens.map((t) => t.alimento)); l = x.itens; }, (e: unknown) => (erro = recado(e))));
  const agora = $derived(m.refeicoes.find((x) => x.id === r.id)?.itens.find((x) => x.id === i.id) ?? i);
  const porcao = (t: Troca): Porcao => ({ alimento_id: t.alimento.id, nome: t.alimento.nome, gramas: t.gramas, medida: t.medida, quantidade: t.quantidade });
  const tem = (t: Troca): boolean => agora.trocas.some((x) => x.alimento_id === t.alimento.id);
  // Marcada antes e fora da lista de agora: continua à vista, para dar para tirar.
  const soltas = $derived(l ? agora.trocas.filter((x) => !l!.some((t) => t.alimento.id === x.alimento_id)) : []);
  const vista = $derived([...(l ?? [])].slice(0, mostra));
  function marca(t: Troca): void {
    const sim = tem(t);
    m.mudaItem(r.id, i.id, (x) => ({ ...x, trocas: sim ? x.trocas.filter((q) => q.alimento_id !== t.alimento.id) : [...x.trocas, porcao(t)] }));
  }
  function troca(t: Troca, fecha: () => void): void {
    m.mudaItem(r.id, i.id, (x) => ({ ...x, ...porcao(t), trocas: x.trocas.filter((q) => q.alimento_id !== t.alimento.id) }));
    fecha();
  }
</script>

<Pop titulo="No lugar de {quantoDe(i)} de {i.nome.split(',')[0]!.toLowerCase()}" sub="Já na quantidade que iguala a caloria." {de} largura={500} {onfecha}>
  {#snippet children(fecha)}
    {#if erro}<p class="erro" role="alert">{erro}</p>{:else if !l}<Osso n={5} alto={46} />
    {:else if !l.length}<p class="apoio">Nenhum alimento do mesmo grupo para comparar. Dá para tirar este e procurar outro na mesa.</p>
    {:else}
      <ul>
        {#each soltas as x (x.alimento_id)}<li><label><input type="checkbox" checked onchange={() => m.mudaItem(r.id, i.id, (q) => ({ ...q, trocas: q.trocas.filter((t) => t.alimento_id !== x.alimento_id) }))} /><span><b>{quantoDe(x)}</b> de {x.nome.toLowerCase()}<small>escolhida antes</small></span></label></li>{/each}
        {#each vista as t, n (t.alimento.id)}<li class="sobe" style:--i={n}><label><input type="checkbox" checked={tem(t)} data-foco={n ? undefined : true} onchange={() => marca(t)} /><span><b>{quantoDe(porcao(t))}</b> de {t.alimento.nome.toLowerCase()}<small>{t.medida ? `${emGramas(t.gramas)}, ` : ''}{dizDiferenca(t.diferenca)}{#if t.alimento.receita?.alergenos.length}. Tem {t.alimento.receita.alergenos.join(', ').toLowerCase()}{/if}</small></span></label><button class="bt solto" onclick={() => troca(t, fecha)}>Trocar já</button></li>{/each}
      </ul>
      {#if l.length > mostra}<button class="bt solto" onclick={() => (mostra += 8)}>Mostrar mais {Math.min(8, l.length - mostra)}</button>{/if}
    {/if}
  {/snippet}
  {#snippet pe(fecha)}<div class="linha larga"><p class="miudo">{agora.trocas.length ? `${agora.trocas.length === 1 ? 'Uma troca liberada' : `${agora.trocas.length} trocas liberadas`} no papel e no celular` : 'Marque as que a pessoa pode fazer sozinha'}</p><button class="bt tinta" onclick={fecha}>Pronto</button></div>{/snippet}
</Pop>

<style>
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    border-top: 1px solid var(--linha);
  }
  li:first-child {
    border-top: 0;
  }
  label {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 12px;
    min-width: 0;
    min-height: 50px;
    padding: 5px 0;
    cursor: pointer;
  }
  input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
