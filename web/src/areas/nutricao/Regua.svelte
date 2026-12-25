<script lang="ts">
  import { origemDe, type Origem } from '../../pecas/lugar';
  import { escreve } from '../numero';
  import type { Mesa } from './mesa.svelte';
  import { MACROS, NOMES } from './regra';

  /**
   * O dia numa barra só, feita das refeições: cada pedaço é uma, do tamanho da caloria dela, e a marca é a meta.
   * Passar por cima de um pedaço acende a refeição na mesa, e o contrário também.
   */
  const { m, vez, onvez, onmeta }: { m: Mesa; vez: string; onvez: (id: string) => void; onmeta?: ((de: Origem) => void) | undefined } = $props();
  const kcal = $derived(m.dia.v['kcal'] ?? 0);
  const meta = $derived(m.meta?.kcal ?? null);
  const teto = $derived(Math.max(1, kcal, (meta ?? 0) * 1.08));
  const falta = $derived(meta === null ? null : Math.round(meta - kcal));
  const sem = $derived(Object.keys(m.dia.sem).filter((k) => ['kcal', 'proteina', 'carbo', 'gordura', 'fibra', 'sodio'].includes(k)));
  const dizSem = $derived(sem.map((k) => `${NOMES[k]![0]} em ${m.dia.sem[k]!.length === 1 ? m.dia.sem[k]![0]!.split(',')[0]!.toLowerCase() : `${m.dia.sem[k]!.length} alimentos`}`).join(', '));
  const come = $derived(m.refeicoes.some((r) => r.itens.length));
</script>

<section class="bandeja regua" aria-label="Soma do dia">
  <div class="miolo">
    <div class="kcal">
      <p class="valor">{escreve(kcal, 0)}<small>{meta ? `de ${escreve(meta, 0)} kcal` : 'kcal no dia'}</small></p>
      <p class="falta" aria-live="polite">{#if falta === null}{#if m.edita && onmeta}<button class="trecho" onclick={(e) => onmeta(origemDe(e))}>Escrever a meta</button>{/if}{:else if Math.abs(falta) <= Math.max(20, meta! * 0.02)}Na meta{:else}{falta > 0 ? `Faltam ${escreve(falta, 0)}` : `Passou ${escreve(-falta, 0)}`}{/if}</p>
    </div>
    <div class="barra" role="img" aria-label={m.refeicoes.map((r) => `${r.nome}: ${escreve(m.porRefeicao.get(r.id)?.['kcal'] ?? 0, 0)} kcal`).join(', ')}>
      {#each m.refeicoes as r, i (r.id)}{const k = $derived(m.porRefeicao.get(r.id)?.['kcal'] ?? 0)}<!-- svelte-ignore a11y_no_static_element_interactions --><span class={{ vez: vez === r.id, some: vez && vez !== r.id }} style:width="{(k / teto) * 100}%" style:--i={i} onpointerenter={() => onvez(r.id)} onpointerleave={() => onvez('')}>{#if k / teto > 0.09}<em>{r.nome}</em>{/if}</span>{/each}
      {#if meta}<i style:left="{(meta / teto) * 100}%"></i>{/if}
    </div>
    <dl>
      {#each MACROS as [k, nome] (k)}{const v = $derived(m.dia.v[k] ?? 0)}{const q = $derived(m.meta?.[k] ?? null)}
        <div><dt>{nome}</dt><dd><b>{escreve(v, 0)}</b><small>{q ? `de ${escreve(q, 0)} g` : 'g'}</small></dd><span class="fina" aria-hidden="true">{#if q}<u style:width="{Math.min(100, (v / q) * 100)}%"></u>{/if}</span></div>
      {/each}
      <div class="mais"><dt>Fibra</dt><dd><b>{m.dia.v['fibra'] === undefined && come ? '' : escreve(m.dia.v['fibra'] ?? 0, 0)}</b><small>{m.dia.v['fibra'] === undefined && come ? 'sem dado' : 'g'}</small></dd></div>
      <div class="mais"><dt>Sódio</dt><dd><b>{m.dia.v['sodio'] === undefined && come ? '' : escreve(m.dia.v['sodio'] ?? 0, 0)}</b><small>{m.dia.v['sodio'] === undefined && come ? 'sem dado' : 'mg'}</small></dd></div>
    </dl>
  </div>
  {#if sem.length || (m.edita && meta && onmeta)}<p class="rodape">{#if sem.length}<span>A fonte não mediu {dizSem}. A soma conta sem isso.</span>{/if}{#if m.edita && meta && onmeta}<button class="bt link" onclick={(e) => onmeta(origemDe(e))}>Mudar a meta</button>{/if}</p>{/if}
</section>

<style>
  .miolo {
    display: grid;
    grid-template-columns: 176px minmax(0, 1fr) auto;
    gap: 8px 24px;
    align-items: center;
    padding: 12px 18px;
  }
  .valor {
    font-size: 26px;
    line-height: 1.1;
  }
  .falta {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .barra {
    position: relative;
    display: flex;
    gap: 2px;
    height: 34px;
    border-radius: var(--r-p);
    background: var(--nevoa);
    box-shadow: inset 0 0 0 1px var(--linha);
  }
  .barra span {
    display: grid;
    align-items: center;
    min-width: 0;
    overflow: hidden;
    padding: 0 8px;
    border-radius: 5px;
    background: #ffd98a;
    color: var(--sobre-cor);
    font-size: 12px;
    transition: width 420ms var(--curva), background-color 180ms, opacity 180ms;
  }
  .barra span:first-child {
    padding-left: 10px;
  }
  .barra em {
    overflow: hidden;
    font-style: normal;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .barra .vez {
    background: var(--cor);
  }
  .barra .some {
    opacity: 0.75;
  }
  .barra i {
    position: absolute;
    inset: -5px auto;
    width: 2px;
    background: var(--tinta);
    transition: left 420ms var(--curva);
  }
  dl {
    display: flex;
    gap: 22px;
  }
  dl > div {
    min-width: 76px;
  }
  dl .mais {
    min-width: 52px;
  }
  dt {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  dd {
    white-space: nowrap;
  }
  dd b {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  small {
    margin-left: 4px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .fina {
    display: block;
    height: 4px;
    margin-top: 3px;
    border-radius: 2px;
    background: var(--linha);
  }
  .fina:empty {
    background: none;
  }
  .fina u {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--cor);
    transition: width 420ms var(--curva);
  }
  .rodape {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 2px 16px;
    padding: 4px 14px 0;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .rodape .bt {
    margin-left: auto;
  }
  @media (max-width: 1160px) {
    .miolo {
      grid-template-columns: 176px minmax(0, 1fr);
    }
    dl {
      grid-column: 1 / -1;
      justify-content: space-between;
    }
  }
  @media (max-width: 560px) {
    .miolo {
      grid-template-columns: minmax(0, 1fr) auto;
      padding: 12px 14px;
    }
    .kcal {
      display: contents;
    }
    .falta {
      align-self: end;
    }
    .barra {
      grid-column: 1 / -1;
    }
    .barra em {
      display: none;
    }
    dl {
      gap: 14px;
    }
    dl > div {
      min-width: 0;
      flex: 1;
    }
    dl .mais {
      display: none;
    }
  }
</style>
