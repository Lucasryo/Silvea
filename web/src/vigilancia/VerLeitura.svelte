<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { grau, type Leitura, TURNO } from './dados';
  import Regua from './Regua.svelte';
  /** Uma leitura por inteiro, com as que ela corrigiu. Nada aqui se apaga. */
  interface Props { l: Leitura; todas: Leitura[]; de: Origem; onfecha: () => void; oncorrige: (l: Leitura, de: Origem) => void }
  const { l, todas, de, onfecha, oncorrige }: Props = $props();
  const antes = $derived.by(() => {
    const s: Leitura[] = [];
    for (let c: Id | null = l.corrige; c && s.length < 20; ) {
      const v = todas.find((x) => x.id === c);
      if (!v) break;
      s.push(v);
      c = v.corrige;
    }
    return s;
  });
</script>

<Pop titulo="{grau(l.atual)} °C, {TURNO[l.turno]}" sub="{alta(diaFalado(l.dia, sessao.hoje))}, às {horaDe(l.quando, sessao.fuso)}, por {l.por.nome}" {de} {onfecha}>
  <div class="pilha">
    {#if l.fora}<p class="fora">Fora da faixa. Há uma ocorrência com o que foi feito.</p>{/if}
    {#if l.faixa}<Regua faixa={l.faixa} valor={l.atual} minima={l.minima} maxima={l.maxima} />{/if}
    {#if l.minima !== null || l.maxima !== null}<p>{[l.minima !== null && `Mínima ${grau(l.minima)} °C`, l.maxima !== null && `máxima ${grau(l.maxima)} °C`].filter(Boolean).join(', ')}</p>{/if}
    {#if l.nota}<p class="apoio">{l.nota}</p>{/if}
    <p class="apoio">Leitura não se apaga. A errada fica na folha, ao lado da certa e com o motivo.</p>
    {#each antes as v, i (v.id)}<p class="antes">Antes estava {grau(v.atual)} °C, escrito por {v.por.nome}. Motivo da correção: {i === 0 ? l.motivo : antes[i - 1]!.motivo}</p>{/each}
  </div>
  {#snippet pe()}<button class="bt" onclick={(e) => oncorrige(l, origemDe(e))}>Está errada, corrigir</button>{/snippet}
</Pop>

<style>
  .fora {
    color: var(--critico);
    font-weight: 600;
  }
  .antes {
    padding-top: 10px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
  }
</style>
