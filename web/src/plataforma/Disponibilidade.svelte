<script lang="ts">
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { milhar, porCento, quando } from './console';
  import { FUSO } from './dados';
  import Folga from './Folga.svelte';
  import { tamanho, tempoDe, type SaudeInteira } from './sistema';

  /** Noventa dias de promessa cumprida ou não. A altura é o que faltou, então o dia bom quase não aparece. */
  const { s }: { s: SaudeInteira } = $props();
  let em = $state<number | null>(null);
  const hoje = partes(Date.now(), FUSO).dia;
  const d = $derived(em === null ? null : s.dias[em]);
  const min = (n: number): string => (n < 1 ? 'menos de um minuto' : plural(Math.round(n), 'minuto', 'minutos'));
  const tom = (b: number): string => (b >= 0.999 ? '' : b >= 0.99 ? 'olhar' : 'mal');
  const inteiros = $derived(s.dias.filter((x) => x.bom >= 0.999).length);
  const anda = (e: KeyboardEvent): void => {
    const n = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!n) return;
    e.preventDefault();
    em = Math.max(0, Math.min(s.dias.length - 1, (em ?? s.dias.length) + n));
  };
</script>

<div class="tudo">
  <Folga f={s.meta} />
  <section><h3>Noventa dias</h3><p class="apoio" aria-live="polite">{d ? `${alta(diaFalado(d.dia, hoje))}: ${porCento(d.bom)} no ar e respondendo${d.perdidos >= 0.5 ? `, ${min(d.perdidos)} perdidos` : ''}. ${plural(d.pedidos, 'pedido', 'pedidos')}, ${plural(d.falhas, 'falha', 'falhas')}${d.recusas ? `, ${d.recusas} por lotação` : ''}${d.fora ? `, ${min(d.fora)} sem notícia do servidor` : ''}.` : `${inteiros} de ${s.dias.length} dias cumpriram a meta de ${porCento(s.meta.alvo, 1)}.`}</p>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="dias" role="img" tabindex="0" aria-label="Disponibilidade dia a dia. Setas andam pelos dias." onkeydown={anda} onblur={() => (em = null)} onpointermove={(e) => { const r = e.currentTarget.getBoundingClientRect(); em = Math.max(0, Math.min(s.dias.length - 1, Math.floor(((e.clientX - r.x) / r.width) * s.dias.length))); }} onpointerleave={() => (em = null)}>{#each s.dias as x, i (x.dia)}<i class={[tom(x.bom), { vez: i === em }]}></i>{/each}</div>
    <p class="legenda"><span><i></i>Cumpriu</span><span><i class="olhar"></i>Escorregou</span><span><i class="mal"></i>Parou ou falhou muito</span></p></section>
  <section><h3>Versões que passaram</h3>
    <Tabela nome="Versões">{#snippet alto()}<th>Versão</th><th>No ar desde</th><th class="num larga">Pedidos</th><th class="num">Falhas</th><th class="num larga">95 em 100</th><th class="num">Erros que nasceram nela</th>{/snippet}
      {#snippet linhas()}{#each s.versoes as v, i (v.versao)}<tr><td class="um"><b>{v.versao.slice(0, 12)}</b>{#if !i} <span class="etiqueta feito">No ar</span>{/if}</td><td class="tres">{quando(v.desde)}</td><td class="num larga">{milhar(v.pedidos)}</td><td class={['num dois', { ruim: v.falhas / Math.max(1, v.pedidos) > 0.001 }]}>{v.falhas ? `${v.falhas} (${porCento(v.falhas / Math.max(1, v.pedidos), 2)})` : 'Nenhuma'}</td><td class="num larga">{v.p95_ms === null ? '' : tempoDe(v.p95_ms)}</td><td class={['num quatro', { ruim: v.erros_novos }]}>{v.erros_novos || ''}</td></tr>{/each}{/snippet}</Tabela></section>
  {#if s.dias.at(-1)?.banco_mb}<p class="apoio">O banco ocupa {tamanho(s.dias.at(-1)!.banco_mb!)}{s.dias.at(-31)?.banco_mb && s.dias.at(-1)!.banco_mb! > s.dias.at(-31)!.banco_mb! ? `, e cresceu ${tamanho(s.dias.at(-1)!.banco_mb! - s.dias.at(-31)!.banco_mb!)} em 30 dias` : ''}.</p>{/if}
</div>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 28px;
  }
  h3 {
    margin-bottom: 6px;
    font-size: 14px;
    font-weight: 600;
  }
  td .etiqueta {
    margin-left: 10px;
  }
  .dias {
    display: flex;
    gap: 2px;
    height: 56px;
    margin-top: 12px;
  }
  .dias i {
    flex: 1;
    border-radius: 2px;
    background: #c9cacb;
    transition: scale 160ms var(--curva);
  }
  i.olhar {
    background: var(--atencao) !important;
  }
  i.mal {
    background: var(--critico) !important;
  }
  .dias .vez {
    scale: 1 1.16;
    background: var(--cor);
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    margin-top: 10px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .legenda span {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .legenda i {
    width: 9px;
    height: 9px;
    border-radius: 2px;
    background: #c9cacb;
  }
  .ruim {
    color: var(--critico);
    font-weight: 600;
  }
</style>
