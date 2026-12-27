<script lang="ts">
  import { pasta } from '../agenda/pasta';
  import type { Repasse } from '../dinheiro/tipos';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import type { Qual } from './conta';
  /** Uma linha por pessoa. Cada valor abre as linhas que o somam; a linha mostra o caminho inteiro. */
  interface Props { itens: Repasse[]; total: number; vez: string; onpessoa: (r: Repasse, de: Origem) => void; onver: (r: Repasse, q: Qual | 'ajuste', de: Origem) => void }
  const { itens, total, vez, onpessoa, onver }: Props = $props();
  const soma = (f: (r: Repasse) => number): number => itens.reduce((s, r) => s + f(r), 0);
  const menos = (v: number): string => (v ? comSinal(-v) : reais(0));
  type Coluna = { q: Qual | 'ajuste'; t: string; v: (r: Repasse) => number; diz: (v: number) => string; larga?: boolean; folga?: boolean };
  const COLUNAS: Coluna[] = [
    { q: 'produzido', t: 'Produzido', v: (r) => r.produzido, diz: reais },
    { q: 'nao_entrou', t: 'Não entrou', v: (r) => r.nao_entrou, diz: menos },
    { q: 'descontos', t: 'Descontos', v: (r) => r.descontos, diz: menos, larga: true },
    { q: 'fica', t: 'Fica na clínica', v: (r) => r.fica, diz: menos, larga: true },
    { q: 'ajuste', t: 'Ajuste', v: (r) => r.ajuste, diz: (v) => (v ? comSinal(v) : reais(0)), larga: true, folga: true },
  ];
</script>

<Tabela nome="Repasse de cada pessoa" vez={itens}>
  {#snippet alto()}<th>Quem recebe</th>{#each COLUNAS as c (c.q)}<th class={['num', { larga: c.larga, folga: c.folga }]}>{c.t}</th>{/each}<th class="num">A receber</th>{/snippet}
  {#snippet linhas()}
    {#each itens as r (r.profissional.id)}
      <tr data-id={r.profissional.id} class={['toca', { sim: vez === r.profissional.id }]} style:--pasta={pasta(r.profissional.id)} onclick={naLinha((e) => onpessoa(r, origemDe(e.target as Element)))}>
        <td class="um"><button class="nome" aria-pressed={vez ? vez === r.profissional.id : undefined} onclick={(e) => onpessoa(r, origemDe(e))}>{r.profissional.nome}<span>{plural(r.linhas, 'atendimento', 'atendimentos')}</span></button></td>
        {#each COLUNAS as c (c.q)}<td class={['num parte', { larga: c.larga, folga: c.folga, falta: c.q === 'nao_entrou' && r.nao_entrou, zero: !c.v(r) }]}><button aria-label="{c.t}: {c.diz(c.v(r))}. Ver de onde" onclick={(e) => onver(r, c.q, origemDe(e))}>{c.diz(c.v(r))}</button></td>{/each}
        <td class="num dois recebe"><button aria-label="{r.a_receber < 0 ? 'Fica devendo' : 'A receber'}: {reais(Math.abs(r.a_receber))}. Ver linha a linha" onclick={(e) => onver(r, 'a_receber', origemDe(e))}>{r.a_receber < 0 ? '\u2212 ' : ''}{reais(Math.abs(r.a_receber))}</button></td>
        <td class="tres apagado celular">Produziu {reais(r.produzido)}{r.nao_entrou ? `, ${reais(r.nao_entrou)} não entrou` : ''}</td>
      </tr>
    {/each}
    {#if itens.length > 1}<tr class="soma"><td class="um">Total</td>{#each COLUNAS as c (c.q)}<td class={['num parte', { larga: c.larga, folga: c.folga }]}>{c.diz(soma(c.v))}</td>{/each}<td class="num dois">{reais(total)}</td></tr>{/if}
  {/snippet}
</Tabela>

<style>
  tr {
    box-shadow: inset 3px 0 var(--pasta, transparent);
  }
  tr:not(.soma) td.parte.num {
    font-weight: 400;
  }
  td button:not(.nome) {
    border-radius: 6px;
    font-variant-numeric: tabular-nums;
    text-decoration: underline dotted var(--linha-forte) 1px;
    text-underline-offset: 5px;
  }
  td button:not(.nome):hover {
    color: var(--link);
    text-decoration-color: currentColor;
  }
  .falta {
    color: var(--atencao);
  }
  .zero {
    color: var(--tinta-3);
  }
  .recebe {
    color: var(--link);
    font-size: 15px;
  }
  .soma {
    background: var(--nevoa);
  }
  .soma .num,
  .soma td {
    font-weight: 600;
  }
  /* No notebook, o nome inteiro vale mais que o ajuste, que o caminho ao lado já mostra. */
  @media (max-width: 1400px) {
    .folga {
      display: none;
    }
    th.num,
    td.num {
      padding-inline: 7px;
    }
  }
  @media (max-width: 1260px) {
    .larga {
      display: none;
    }
  }
  @media (min-width: 761px) {
    .celular {
      display: none;
    }
    .um.um .nome {
      line-height: 1.3;
    }
    .um.um .nome span {
      display: block;
      margin: 0;
      font-size: 12.5px;
    }
  }
  @media (pointer: coarse) {
    .recebe button {
      margin-block: -12px;
      padding-block: 12px;
    }
  }
</style>
