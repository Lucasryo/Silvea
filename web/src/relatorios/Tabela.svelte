<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pasta } from '../agenda/pasta';
  import { cabeca, chave, ehNumero, mostra, ordena, principal, SEM_DADO } from './leitura';
  import type { Celula, Tabela } from './tipos';
  /**
   * A tabela é o próprio gráfico: a coluna escolhida ganha a barra na proporção do valor, e o traço escuro é o período
   * de antes. Tocar no nome da coluna ordena por ela e leva a barra para lá.
   */
  const { t, antes = null, fora = [] }: { t: Tabela; antes?: Tabela | null; /** Colunas que não aparecem. */ fora?: number[] } = $props();
  const vistas = $derived(t.colunas.flatMap((c, n) => (fora.includes(n) ? [] : [{ c, n }])));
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
  /** Coluna de profissional leva a pasta da pessoa, como na agenda. */
  const cor = (n: number, v: Celula | undefined): string | null => {
    if (t.colunas[n]!.nome !== 'Profissional') return null;
    const p = agenda.profissionais.find((x) => x.nome === v || x.curto === v);
    return p ? pasta(p.id) : null;
  };
  function toca(c: number): void {
    escolha = i === c ? { i: c, desce: !escolha!.desce } : { i: c, desce: ehNumero(t.colunas[c]!) };
  }
</script>

{#snippet celula(n: number, v: Celula | undefined)}
  {const k = $derived(cor(n, v))}
  {#if k}<span class="pasta" style:--pasta={k}>{mostra(t.colunas[n]!.tipo, v ?? null)}</span>{:else if typeof v === 'string' && /^\(\d\d\) [\d-]+$/.test(v)}<a href="tel:{v.replace(/\D/g, '')}">{v}</a>{:else}{mostra(t.colunas[n]!.tipo, v ?? null)}{/if}
{/snippet}

<div class="rola caixa">
  <table>
    <thead><tr>
      {#each vistas as { c, n } (c.nome)}
        <th scope="col" class={{ num: ehNumero(c), vez: n === agua }} aria-sort={n === i ? (escolha!.desce ? 'descending' : 'ascending') : undefined}><button class={{ aqui: n === i, sobe: n === i && !escolha!.desce }} onclick={() => toca(n)}>{cabeca(c)}<svg width="9" height="9" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 3.5 5 7l3-3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg></button><span class="no-papel">{cabeca(c)}</span></th>
      {/each}
    </tr></thead>
    <tbody>
      {#each linhas as l, k (k)}
        <tr>
          {#each vistas as { c, n } (c.nome)}
            {#if n === 0}<th scope="row">{@render celula(0, l[0])}</th>
            {:else if n === agua}
              {const e = $derived(era(l))}
              <td class="num agua"><span class="tubo" aria-hidden="true"><i style:width={pc(num(l[n]))} style:--i={Math.min(k, 14)}></i>{#if e !== null}<b style:left={pc(e)}></b>{/if}</span><span>{mostra(c.tipo, l[n] ?? null)}</span></td>
            {:else}<td class={{ num: ehNumero(c), zero: l[n] === 0 || l[n] === SEM_DADO }}>{@render celula(n, l[n])}</td>{/if}
          {/each}
        </tr>
      {/each}
    </tbody>
    {#if t.total && t.linhas.length > 1}<tfoot><tr>{#each vistas as { c, n } (c.nome)}{#if n === 0}<th scope="row">{t.total[0] ?? 'Total'}</th>{:else}<td class={{ num: ehNumero(c) }}>{mostra(c.tipo, t.total[n] ?? null)}</td>{/if}{/each}</tr></tfoot>{/if}
  </table>
</div>

<style>
  .caixa {
    position: relative;
    max-height: max(420px, calc(100dvh - 236px));
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  table {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    max-width: 320px;
    height: 44px;
    padding: 6px 12px;
    border-top: 1px solid var(--linha);
    font-weight: 400;
    text-align: left;
  }
  thead th {
    position: sticky;
    top: 0;
    z-index: 2;
    height: 38px;
    padding: 0;
    border: 0;
    border-bottom: 1px solid var(--linha);
    background: var(--nevoa);
  }
  thead th:first-child {
    left: 0;
    z-index: 3;
  }
  tbody tr:first-child > * {
    border-top: 0;
  }
  /* O navegador não repete botão no alto de cada página: no papel vai o nome puro. */
  .no-papel {
    display: none;
  }
  thead button {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: max(38px, var(--alvo));
    padding: 4px 12px;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 550;
    line-height: 1.25;
    white-space: nowrap;
  }
  thead button:hover,
  .vez button,
  .aqui {
    color: var(--tinta);
  }
  thead svg {
    margin-left: 5px;
    opacity: 0;
    transition: transform 200ms var(--curva), opacity 140ms;
  }
  thead button:hover svg {
    opacity: 0.6;
  }
  .aqui svg {
    opacity: 1;
  }
  .sobe svg {
    transform: rotate(180deg);
  }
  .num button {
    justify-content: flex-end;
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  tbody th {
    position: sticky;
    left: 0;
    z-index: 1;
    background: var(--papel);
    font-weight: 600;
    white-space: nowrap;
  }
  tbody tr:hover > * {
    background: var(--nevoa);
  }
  .pasta {
    padding-left: 10px;
    box-shadow: inset 3px 0 var(--pasta);
  }
  td a {
    color: var(--link);
    white-space: nowrap;
  }
  td a:hover {
    text-decoration: underline;
  }
  .zero {
    color: var(--tinta-3);
  }
  .agua {
    min-width: 210px;
    font-weight: 600;
  }
  .agua > span:last-child {
    display: inline-block;
    min-width: 88px;
  }
  .tubo {
    position: relative;
    display: inline-block;
    width: calc(100% - 100px);
    min-width: 80px;
    height: 8px;
    border-radius: 3px;
    background: var(--bandeja);
  }
  .tubo i {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 3px;
    background: var(--cor);
    transform-origin: left;
    animation: enche 620ms var(--curva) calc(var(--i) * 26ms) backwards;
    transition: width 420ms var(--curva);
  }
  .tubo b {
    position: absolute;
    top: -4px;
    bottom: -4px;
    width: 2px;
    margin-left: -1px;
    border-radius: 2px;
    background: var(--tinta);
    box-shadow: 0 0 0 1.5px var(--papel);
  }
  tfoot > tr > * {
    position: sticky;
    bottom: 0;
    z-index: 2;
    border-top: 1px solid var(--linha-forte);
    background: var(--papel);
    font-weight: 600;
  }
  tfoot th {
    left: 0;
    z-index: 3;
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  @media (max-width: 760px) {
    th,
    td {
      padding: 6px 10px;
    }
    thead button {
      min-height: var(--alvo);
      padding: 4px 10px;
    }
    tbody th {
      max-width: 148px;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .agua {
      min-width: 160px;
    }
    .tubo {
      width: 56px;
      min-width: 0;
    }
  }
  @media print {
    .caixa {
      max-height: none;
      overflow: visible;
      border: 0;
      border-radius: 0;
    }
    thead th,
    tbody th,
    tfoot > tr > * {
      position: static;
      background: none;
    }
    thead {
      display: table-header-group;
    }
    /* A soma sai uma vez, no fim, e não no pé de cada página. */
    tfoot {
      display: table-row-group;
    }
    th,
    td {
      height: auto;
      padding: 3.5pt 5pt;
      border-top: 0.5pt solid var(--linha-forte);
      font-size: 8.5pt;
      line-height: 1.25;
    }
    tbody th {
      white-space: normal;
    }
    thead th {
      padding: 0;
      border-bottom: 1pt solid var(--tinta);
      vertical-align: bottom;
    }
    .no-papel {
      display: block;
      padding: 4pt 5pt;
      font-size: 8pt;
      font-weight: 550;
      line-height: 1.2;
    }
    thead button,
    .tubo {
      display: none;
    }
    .agua,
    .agua > span:last-child {
      min-width: 0;
    }
    .zero,
    td a {
      color: inherit;
    }
    tfoot > tr > * {
      border-top: 1pt solid var(--tinta);
    }
    tr {
      break-inside: avoid;
    }
  }
</style>
