<script lang="ts">
  import type { Lancamento } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { formaDe, nomeCategoria } from './rio';
  /** Um lançamento. Seta e palavra dizem se entrou ou saiu, nunca só a cor. */
  const { l, i = 0, onver }: { l: Lancamento; i?: number; onver: (l: Lancamento, de: Origem) => void } = $props();
  const entra = $derived(l.tipo === 'entrada');
  const sub = $derived([l.paciente?.nome ?? l.convenio?.nome, l.parcelas && l.parcelas > 1 ? `parcela ${l.parcela} de ${l.parcelas}` : '', l.situacao === 'confirmado' ? formaDe(l.forma) : nomeCategoria(l.categoria)].filter(Boolean).join(', '));
</script>

<li class="sobe" style:--i={Math.min(i, 10)}>
  <button class={[l.situacao]} onclick={(e) => onver(l, origemDe(e))}>
    <span class={['seta', { entra }]}><Icone nome={entra ? 'baixo' : 'cima'} t={18} peso={2.2} /></span>
    <span class="cresce"><b class="corta">{l.descricao}</b><small class="corta">{sub}</small></span>
    <span class="fim"><b>{entra ? '' : '\u2212 '}{reais(l.valor)}</b><small>{l.situacao === 'cancelado' ? 'cancelado' : l.situacao === 'previsto' ? (l.atrasado ? 'atrasado' : 'previsto') : entra ? 'entrou' : 'saiu'}</small></span>
  </button>
</li>

<style>
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 50px;
    padding: 8px 10px;
    border-radius: var(--r);
  }
  button:hover {
    background: var(--nevoa);
  }
  .seta {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    flex: none;
    border-radius: 50%;
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .entra {
    background: var(--suave);
    color: var(--link);
  }
  .previsto .seta {
    background: #fff;
    border: 1.5px dashed currentColor;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .fim {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .cancelado b {
    color: var(--tinta-3);
    text-decoration: line-through;
  }
</style>
