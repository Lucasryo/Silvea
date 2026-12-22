<script lang="ts">
  import { cabeca, chave, ehNumero, mostra, ordena, principal } from './leitura';
  import type { Celula, Tabela } from './tipos';
  /**
   * A tabela é o próprio gráfico: a coluna escolhida enche de água na proporção do valor, e o traço escuro é o período
   * de antes. Tocar no nome da coluna ordena por ela e leva a água para lá.
   */
  const { t, antes = null }: { t: Tabela; antes?: Tabela | null } = $props();
  let escolha = $state<{ i: number; desce: boolean } | null>(null);
  const i = $derived(escolha && escolha.i < t.colunas.length ? escolha.i : -1);
  const agua = $derived(i >= 0 && ehNumero(t.colunas[i]!) ? i : principal(t));
  const linhas = $derived(ordena(t, i, escolha?.desce ?? true));
  const num = (v: Celula | undefined): number => (typeof v === 'number' ? v : 0);
  const deAntes = $derived(new Map((antes?.linhas ?? []).map((l) => [chave(antes!, l), l])));
  const era = (l: Celula[]): number | null => {
    const v = agua < 0 ? null : deAntes.get(chave(t, l))?.[agua];
    return typeof v === 'number' ? v : null;
  };
  // Porcentagem tem fim conhecido: a régua é sempre cem. O resto mede contra o maior.
  const teto = $derived(agua < 0 ? 1 : t.colunas[agua]!.tipo === 'porcento' ? Math.max(10_000, ...t.linhas.map((l) => num(l[agua]))) : Math.max(1, ...t.linhas.map((l) => num(l[agua])), ...t.linhas.map((l) => era(l) ?? 0)));
  const pc = (v: number): string => `${Math.max(0, Math.min(100, (v / teto) * 100)).toFixed(2)}%`;
  function toca(c: number): void {
    escolha = i === c ? { i: c, desce: !escolha!.desce } : { i: c, desce: ehNumero(t.colunas[c]!) };
  }
</script>

<div class="rola caixa">
  <table>
    <thead><tr>
      {#each t.colunas as c, n (c.nome)}
        <th scope="col" class={{ num: ehNumero(c), vez: n === agua }} aria-sort={n === i ? (escolha!.desce ? 'descending' : 'ascending') : undefined}><button onclick={() => toca(n)}>{cabeca(c)}{#if n === i}<i aria-hidden="true">{escolha!.desce ? '\u2193' : '\u2191'}</i>{/if}</button></th>
      {/each}
    </tr></thead>
    <tbody>
      {#each linhas as l, k (k)}
        <tr class="sobe" style:--i={Math.min(k, 14)}>
          {#each t.colunas as c, n (c.nome)}
            {#if n === 0}<th scope="row">{mostra(c.tipo, l[n] ?? null)}</th>
            {:else if n === agua}
              {const e = $derived(era(l))}
              <td class="num agua"><span class="tubo" aria-hidden="true"><i style:width={pc(num(l[n]))}></i>{#if e !== null}<b style:left={pc(e)}></b>{/if}</span><span>{mostra(c.tipo, l[n] ?? null)}</span></td>
            {:else}<td class={{ num: ehNumero(c), zero: l[n] === 0 }}>{mostra(c.tipo, l[n] ?? null)}</td>{/if}
          {/each}
        </tr>
      {/each}
    </tbody>
    {#if t.total && t.linhas.length > 1}<tfoot><tr>{#each t.colunas as c, n (c.nome)}{#if n === 0}<th scope="row">{t.total[0] ?? 'Total'}</th>{:else}<td class={{ num: ehNumero(c) }}>{mostra(c.tipo, t.total[n] ?? null)}</td>{/if}{/each}</tr></tfoot>{/if}
  </table>
</div>

<style>
  .caixa {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    max-height: max(420px, calc(100dvh - 330px));
  }
  table {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    padding: 11px 14px;
    text-align: left;
    font-weight: 400;
    border-top: 1px solid var(--linha);
    max-width: 340px;
  }
  thead th {
    position: sticky;
    top: 0;
    z-index: 2;
    padding: 0;
    border: 0;
    border-bottom: 1px solid var(--linha-forte);
    background: #fff;
    vertical-align: bottom;
  }
  tbody tr:first-child > * {
    border-top: 0;
  }
  thead button {
    width: 100%;
    min-height: var(--alvo);
    padding: 8px 14px;
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.25;
    color: var(--tinta-2);
  }
  thead button:hover,
  .vez button {
    color: var(--tinta);
  }
  thead i {
    margin-left: 4px;
    font-style: normal;
  }
  .num,
  .num button {
    text-align: right;
    white-space: nowrap;
  }
  .num button {
    white-space: normal;
  }
  tbody th {
    position: sticky;
    left: 0;
    z-index: 1;
    min-width: 150px;
    background: #fff;
    font-weight: 600;
  }
  tbody tr:hover > * {
    background: var(--nevoa);
  }
  .zero {
    color: var(--tinta-3);
  }
  .agua {
    min-width: 230px;
    font-weight: 600;
  }
  .agua > span:last-child {
    display: inline-block;
    min-width: 92px;
  }
  .tubo {
    position: relative;
    display: inline-block;
    width: calc(100% - 104px);
    min-width: 90px;
    height: 10px;
    border-radius: 999px;
    background: var(--linha);
    vertical-align: 0;
  }
  .tubo i {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 999px;
    background: var(--cor);
    transform-origin: left;
    animation: enche 700ms var(--curva) calc(var(--i) * 30ms) backwards;
    transition: width 420ms var(--curva);
  }
  .tubo b {
    position: absolute;
    top: -3px;
    bottom: -3px;
    width: 4px;
    margin-left: -2px;
    border: 1px solid #fff;
    background: var(--tinta);
  }
  tfoot > tr > * {
    position: sticky;
    bottom: 0;
    z-index: 2;
    border-top: 1px solid var(--linha-forte);
    background: #fff;
    font-weight: 600;
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  @media (max-width: 760px) {
    th,
    td {
      padding: 10px;
    }
    thead button {
      padding: 8px 10px;
    }
    tbody th {
      min-width: 118px;
      max-width: 150px;
    }
    .agua {
      min-width: 170px;
    }
    .tubo {
      width: 60px;
      min-width: 0;
    }
  }
  @media print {
    .caixa {
      max-height: none;
      overflow: visible;
      border: 0;
    }
    thead th,
    tbody th,
    tfoot > tr > * {
      position: static;
    }
    th,
    td {
      padding: 5px 6px;
      font-size: 10.5px;
    }
    thead button {
      min-height: 0;
      padding: 5px 6px;
      font-size: 10px;
    }
    .tubo {
      display: none;
    }
    tr {
      break-inside: avoid;
    }
  }
</style>
