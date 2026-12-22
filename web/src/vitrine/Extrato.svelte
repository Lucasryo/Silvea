<script lang="ts">
  import { tick } from 'svelte';
  import { doBanco, leOfx, type LinhaBanco, type Par } from '../caixa/extrato';
  import { reais } from '../nucleo/dinheiro';
  import { diaCurto } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import { dia } from './dia.svelte';
  import { acha, CONTAS, OFX } from './regra';

  /** O extrato lido de verdade, com o mesmo leitor do sistema. Os fios mostram o que foi junto com o quê. */
  let casa: HTMLDivElement;
  let solto = $state(false);
  let escolha = $state<string | null>(null);
  let nome = $state('');
  let fios = $state.raw<{ k: string; d: string; jeito: Par['jeito'] }[]>([]);
  const contas = $derived(CONTAS.map((c) => ({ ...c, paga: c.id === 'nair' && dia.pago !== null })));
  // Pagou em dinheiro ou cartão, o Pix da Nair não existe no banco.
  const linhas = $derived(leOfx(OFX).filter((l) => dia.pago === null || dia.pago === 'pix' || l.valor !== 32_000).map((l) => ({ l, p: acha(l, contas) })));
  const contaDe = (x: { l: LinhaBanco; p: Par }): string | null => (x.p.jeito === 'duvida' ? escolha : (x.p.opcoes[0]?.id ?? null));
  const duvida = $derived(solto && !escolha ? (linhas.find((x) => x.p.jeito === 'duvida')?.p.opcoes ?? []) : []);
  const vao = $derived(linhas.filter((x) => x.p.jeito !== 'ja' && (contaDe(x) || (x.p.jeito === 'sem' && nome.trim().length > 1))));
  const abertas = $derived(linhas.filter((x) => x.p.jeito !== 'ja'));

  function traca(): void {
    if (!solto || !casa) return void (fios = []);
    const r: typeof fios = [];
    // Medida pela posição no papel, não na tela: a linha que ainda está caindo já conta no lugar final.
    const ate = (e: HTMLElement): [number, number] => {
      let [x, y] = [0, 0];
      for (let o: Element | null = e; o instanceof HTMLElement && o !== casa; o = o.offsetParent) [x, y] = [x + o.offsetLeft, y + o.offsetTop];
      return [x, y];
    };
    const acha = (q: string): HTMLElement | null => casa.querySelector<HTMLElement>(q);
    for (const x of linhas) {
      const c = contaDe(x);
      const a = acha(`[data-l="${CSS.escape(x.l.id)}"]`);
      const b = c && acha(`[data-c="${c}"]`);
      if (!a || !b) continue;
      const [pa, pb] = [ate(a), ate(b)];
      const [x1, y1, x2, y2] = [pa[0] + a.offsetWidth, pa[1] + a.offsetHeight / 2, pb[0], pb[1] + b.offsetHeight / 2];
      const m = (x1 + x2) / 2;
      r.push({ k: `${x.l.id}${c}`, jeito: x.p.jeito, d: `M${x1} ${y1}C${m} ${y1} ${m} ${y2} ${x2} ${y2}` });
    }
    fios = r;
  }
  $effect(() => {
    void [solto, escolha, linhas, dia.conferido];
    void tick().then(traca);
  });
  $effect(() => {
    const o = new ResizeObserver(traca);
    o.observe(casa);
    return () => o.disconnect();
  });
  function confere(): void {
    const n = vao.length;
    dia.faz('extrato', `Extrato conferido, ${plural(n, 'linha', 'linhas')}`, () => (dia.conferido = n), () => (dia.conferido = 0));
  }
</script>

<div class={['mesa', { pronta: dia.conferido }]}>
  <div class="lados" bind:this={casa}>
    <svg class="fios" aria-hidden="true">{#each fios as f, i (f.k)}<path pathLength="1" d={f.d} class={f.jeito} style:--i={i} />{/each}</svg>
    <section aria-label="Linhas do banco">
      <h3>Banco</h3>
      {#if solto}
        <ul>
          {#each linhas as x, i (x.l.id)}
            <li class="veio" data-l={x.l.id} style:--i={i}><b>{x.l.valor < 0 ? '\u2212 ' : ''}{reais(Math.abs(x.l.valor))}</b><small>{doBanco(x.l.texto)}</small></li>
          {/each}
        </ul>
      {:else}
        <button class="solta" onclick={() => (solto = true)}><Icone nome="baixa" t={24} /><b>Soltar o extrato</b><small>extrato-dezembro.ofx, {linhas.length} linhas de exemplo</small></button>
      {/if}
    </section>
    <section aria-label="Contas da clínica">
      <h3>Clínica</h3>
      <ul>
        {#each contas as c (c.id)}
          {const x = $derived(solto ? linhas.find((q) => contaDe(q) === c.id) : undefined)}
          {const talvez = $derived(duvida.some((o) => o.id === c.id))}
          <li class={['conta', { achou: x, talvez }]} data-c={c.id}>
            <span><b>{c.nome ?? c.descricao}</b><small>{c.nome ? `${c.descricao}, ` : ''}{diaCurto(c.vence_em)}</small></span>
            {#if talvez}<button class="bt" onclick={() => (escolha = c.id)}>É esta</button>
            {:else}<span class="quanto"><b>{c.valor < 0 ? '\u2212 ' : ''}{reais(Math.abs(c.valor))}</b>{#if x}<small class={x.p.jeito}>{x.p.jeito === 'duvida' ? 'Você escolheu' : x.p.porque}</small>{:else if c.paga}<small class="ja">Já no caixa</small>{/if}</span>{/if}
          </li>
        {/each}
        {#if solto}<li class="conta nova" data-c="nova"><label><span>Tarifa que ninguém esperava. Lançar como</span><input class="entrada" placeholder="Tarifa do banco" bind:value={nome} disabled={Boolean(dia.conferido)} /></label></li>{/if}
      </ul>
    </section>
  </div>
  <footer>
    {#if dia.conferido}<p class="certo surge"><Icone nome="certo" t={18} />Caixa igual ao banco</p>
    {:else if solto}<p class="apoio" role="status">{duvida.length ? 'Uma linha serve a duas contas. Escolha qual é.' : vao.length < abertas.length ? 'Diga o que é a tarifa, ou confirme sem ela.' : 'Tudo no lugar.'}</p>
    {:else}<p class="apoio">O arquivo é lido no próprio computador.</p>{/if}
    {#if solto && !dia.conferido}<button class="bt tinta" disabled={!vao.length} onclick={confere}>Confirmar {vao.length}</button>{:else if !solto}<button class="bt tinta" onclick={() => (solto = true)}>Soltar o extrato</button>{/if}
  </footer>
</div>

<style>
  .mesa {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    box-shadow: var(--sombra);
    overflow: hidden;
  }
  .lados {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.25fr);
    gap: 0 120px;
    padding: 16px 20px 20px;
  }
  h3 {
    margin-bottom: 8px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
  }
  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  li {
    min-height: 58px;
    padding: 8px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: #fff;
    transition: border-color 300ms, background-color 300ms;
  }
  small {
    display: block;
    overflow: hidden;
    color: var(--tinta-2);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: 600;
  }
  .veio {
    background: var(--nevoa);
    animation: cai 460ms calc(var(--i) * 70ms) var(--curva) backwards;
  }
  @keyframes cai {
    from {
      opacity: 0;
      transform: translateY(-26px);
    }
  }
  .conta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .conta > span:first-child {
    min-width: 0;
  }
  .quanto {
    flex: none;
    text-align: right;
  }
  .quanto small {
    color: var(--feito);
  }
  .achou {
    border-color: color-mix(in srgb, var(--cor) 45%, #fff);
    background: var(--suave);
    transition-delay: 700ms;
  }
  .talvez {
    border-color: var(--atencao);
    border-style: dashed;
    background: var(--atencao-suave);
  }
  .nova {
    border-style: dashed;
    animation: surge 300ms 500ms backwards;
  }
  .nova label {
    display: grid;
    gap: 5px;
    width: 100%;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .fios {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    fill: none;
    stroke: var(--cor);
    stroke-width: 1.8;
    pointer-events: none;
  }
  path {
    stroke-dasharray: 1;
    animation: traca 620ms calc(380ms + var(--i) * 110ms) var(--curva) backwards;
  }
  .ja {
    stroke: var(--tinta-3);
    opacity: 0.6;
  }
  .quanto .ja {
    color: var(--tinta-3);
    opacity: 1;
  }
  @keyframes traca {
    from {
      stroke-dashoffset: 1;
    }
  }
  .solta {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 6px;
    width: 100%;
    min-height: 314px;
    padding: 20px;
    border: 1.5px dashed var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--bandeja);
    text-align: center;
    transition: border-color 160ms, background-color 160ms;
  }
  .solta small {
    white-space: normal;
  }
  .solta:hover {
    border-color: var(--cor);
    background: var(--suave);
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 62px;
    padding: 10px 20px;
    border-top: 1px solid var(--linha);
  }
  .certo {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--feito);
    font-weight: 600;
  }
  @media (max-width: 760px) {
    .lados {
      grid-template-columns: minmax(0, 0.8fr) minmax(0, 1fr);
      gap: 0 34px;
      padding: 14px 10px 16px;
    }
    li {
      min-height: 66px;
      padding: 7px 9px;
    }
    .conta {
      flex-direction: column;
      align-items: stretch;
      justify-content: center;
      gap: 1px;
    }
    .conta small {
      font-size: 12px;
    }
    .quanto {
      display: flex;
      justify-content: space-between;
      gap: 6px;
      text-align: left;
    }
    .quanto small {
      display: none;
    }
    .solta {
      min-height: 360px;
      padding: 10px;
    }
    footer {
      padding-inline: 14px;
    }
    footer p {
      flex: 1 1 180px;
    }
  }
</style>
