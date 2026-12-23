<script lang="ts">
  import { onMount } from 'svelte';
  import { busca } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { diaCurto, partes } from '../nucleo/tempo';
  import type { Dia, Lista } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { FUSO } from './dados';
  import { mesAno, MOVIMENTOS, type Movimento, type TipoMovimento } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';

  /** Quem está por trás de um número da receita. A soma embaixo é a mesma da escada, para ninguém precisar acreditar. */
  interface Props { mes: Dia; tipo: TipoMovimento; total: number; de: Origem; onfecha: () => void; onclinica: (id: string) => void }
  const { mes, tipo, total, de, onfecha, onclinica }: Props = $props();
  const f = new Fonte<Lista<Movimento>>(() => `/plataforma/financeiro/movimentos${busca({ mes: mes.slice(0, 7), tipo })}`);
  onMount(() => void f.olha());
  const dif = (x: Movimento): number => Math.abs((x.para ?? 0) - (x.de ?? 0));
  const soma = $derived((f.v?.itens ?? []).reduce((t, x) => t + dif(x), 0));
</script>

<Pop titulo="{MOVIMENTOS[tipo].t} em {mesAno(mes).toLowerCase()}" sub={MOVIMENTOS[tipo].diz} {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <Espera {f} n={3} />
    {#if f.v}
      <ul>{#each f.v.itens as x, i (x.id ?? `${x.clinica.id}${x.quando}`)}<li class="sobe" style:--i={i}><button onclick={() => { fecha(); onclinica(x.clinica.id); }}><span class="cresce"><b>{x.clinica.nome}</b><small>{diaCurto(partes(x.quando, FUSO).dia)}{x.motivo ? `. ${x.motivo}` : ''}</small></span><span class="valor-m">{reais(dif(x))}{#if x.de && x.para}<small>de {reais(x.de)} para {reais(x.para)}</small>{/if}</span></button></li>{/each}</ul>
      {#if !f.v.itens.length}<p class="apoio">Nada foi anotado para este mês.</p>{:else}<p class="soma"><span class="cresce">{f.v.cursor ? 'As primeiras somam' : 'Somam'}</span><b>{reais(soma)}</b></p>{#if !f.v.cursor && soma !== total}<p class="apoio">A escada diz {reais(total)}. Olhe de novo em um minuto: alguém pode ter mudado um contrato agora.</p>{/if}{#if f.v.itens.some((x) => x.deduzido)}<p class="apoio">Parte deste mês foi contada pelo contrato e pelo histórico, porque ainda não se anotava na hora.</p>{/if}{/if}
    {/if}
  {/snippet}
</Pop>

<style>
  ul {
    margin: -8px -10px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 54px;
    padding: 8px 10px;
    border-radius: var(--r);
  }
  button:hover {
    background: var(--nevoa);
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
    font-size: 13px;
  }
  .valor-m {
    flex: none;
    font-weight: 600;
    text-align: right;
  }
  .valor-m small {
    font-weight: 400;
  }
  .soma {
    display: flex;
    padding-top: 12px;
    border-top: 1px solid var(--tinta);
  }
</style>
