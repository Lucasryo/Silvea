<script lang="ts">
  import type { Regua } from './tipos';
  /** As faixas que a fonte publica, lado a lado, e a gota onde o número caiu. A cor não diz bom nem ruim: só qual. */
  const { r, valor, pequena = false }: { r: Regua; valor: number; pequena?: boolean } = $props();
  const de = $derived(r.itens[0]!.de), ate = $derived(r.itens.at(-1)!.ate);
  const x = (v: number): number => Math.max(1.5, Math.min(98.5, ((v - de) / (ate - de)) * 100));
  const n = (v: number): string => v.toLocaleString('pt-BR');
  const f = $derived(r.em === null ? null : r.itens[r.em]!);
</script>

<div class={['regua', { pequena }]}>
  <div class="trilho" role="img" aria-label={f ? `Faixa: ${f.nome}, ${f.diz}` : 'Faixas publicadas'}>
    {#each r.itens as q, i (q.nome)}<i class={{ em: i === r.em }} style:flex-grow={q.ate - q.de}></i>{/each}
    <span class="gota" style:left="{x(valor)}%"></span>
  </div>
  {#if !pequena}
    <div class="marcas" aria-hidden="true">{#each r.itens.slice(1) as q (q.nome)}<span style:left="{x(q.de)}%">{n(q.de)}</span>{/each}</div>
    {#if f}<p><b>{f.nome}</b>, {f.diz}. <a href={r.fonte.url} target="_blank" rel="noreferrer">{r.fonte.texto}</a></p>{/if}
  {/if}
</div>

<style>
  .regua {
    display: grid;
    gap: 6px;
  }
  .trilho {
    position: relative;
    display: flex;
    gap: 2px;
    height: 10px;
    margin-top: 20px;
  }
  .pequena .trilho {
    height: 6px;
    margin-top: 14px;
  }
  i {
    flex-basis: 0;
    background: var(--linha);
    transition: background-color 280ms var(--curva);
  }
  i:first-child {
    border-radius: 5px 0 0 5px;
  }
  i:last-of-type {
    border-radius: 0 5px 5px 0;
  }
  i.em {
    background: var(--tinta-3);
  }
  .gota {
    position: absolute;
    bottom: calc(100% + 1px);
    width: 14px;
    height: 14px;
    margin-left: -7px;
    border-radius: 50% 50% 4px 50%;
    background: var(--cor);
    rotate: 45deg;
    transition: left 460ms var(--curva);
  }
  .pequena .gota {
    width: 10px;
    height: 10px;
    margin-left: -5px;
  }
  .marcas {
    position: relative;
    height: 15px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .marcas span {
    position: absolute;
    translate: -50% 0;
  }
  p {
    color: var(--tinta-2);
    font-size: 13px;
  }
  b {
    color: var(--tinta);
    font-weight: 600;
  }
  a {
    text-decoration: underline;
    text-decoration-color: var(--linha-forte);
    text-underline-offset: 3px;
  }
  @media (prefers-reduced-motion: reduce) {
    .gota,
    i {
      transition: none;
    }
  }
</style>
