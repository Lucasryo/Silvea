<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { desenhoQr, qr } from '../nucleo/qr';
  import type { Centavos } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { troco } from '../pix/chave';
  import { dia } from './dia.svelte';

  const VALOR = 32_000;
  const FORMAS = [{ v: 'pix', t: 'Pix' }, { v: 'credito', t: 'Crédito' }, { v: 'debito', t: 'Débito' }, { v: 'dinheiro', t: 'Dinheiro' }] as const;
  type Forma = (typeof FORMAS)[number]['v'];
  /** Quem apontar a câmera lê esta frase. Não é um Pix. */
  const desenho = qr('Silvea: este é um QR de exemplo e não cobra nada.');
  let forma = $state<Forma>('pix');
  let veio = $state<Centavos | null>(null);
  const volta = $derived(forma === 'dinheiro' ? troco(VALOR, veio) : null);
  const vale = $derived(forma !== 'dinheiro' || veio === null || veio >= VALOR);
  const nome = (f: Forma): string => FORMAS.find((x) => x.v === f)!.t;
  function recebe(): void {
    const f = forma;
    dia.faz('pago', `${reais(VALOR)} da Nair, ${nome(f).toLowerCase()}`, () => (dia.pago = f), () => (dia.pago = null));
  }
  const JA = [{ q: 'Joana Tavares', d: 'Consulta', f: 'Débito', v: 32_000 }, { q: 'Rosa Amaral', d: 'Retorno', f: 'Convênio', v: 0 }, { q: 'Pedro Vidal', d: 'Procedimento', f: 'Crédito', v: 54_000 }];
  const soma = $derived(JA.reduce((s, x) => s + x.v, 0) + (dia.pago ? VALOR : 0));
</script>

<div class="duas">
  <form onsubmit={(e) => { e.preventDefault(); if (vale) recebe(); }}>
    <header><h3>Receber de Nair</h3><p class="apoio">Consulta com {dia.medico.nome}</p></header>
    {#if dia.pago}
      <div class="pronto surge">
        <svg width="52" height="52" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="11" /><path pathLength="1" d="M7 12.4l3.4 3.4L17 9" /></svg>
        <p class="valor">{reais(VALOR)}</p>
        <p class="apoio">{nome(dia.pago)}{volta ? `, troco de ${reais(volta)}` : ''}. Já está no caixa.</p>
      </div>
    {:else}
      <p class="conta"><span><b>Consulta</b><small>Feita hoje</small></span><b>{reais(VALOR)}</b></p>
      <Chips nome="Como vai pagar" opcoes={[...FORMAS]} valor={forma} onmuda={(f) => (forma = f)} />
      {#if forma === 'pix'}
        <div class="pix sobe">
          <svg viewBox="-2 -2 {desenho.length + 4} {desenho.length + 4}" role="img" aria-label="QR de exemplo, não cobra nada" shape-rendering="crispEdges"><path d={desenhoQr(desenho)} /></svg>
          <p class="apoio">A pessoa aponta a câmera do banco e o dinheiro cai direto na conta da clínica. <span class="miudo">Este código é de exemplo.</span></p>
        </div>
      {:else if forma === 'dinheiro'}
        <div class="troco sobe"><CampoReais rotulo="Entregou" valor={veio} onmuda={(v) => (veio = v)} /><div class="notas">{#each [35_000, 40_000, 50_000] as n (n)}<button type="button" class="bt" onclick={() => (veio = n)}>{reais(n)}</button>{/each}</div><p role="status">{#if volta}<small>Troco</small><b>{reais(volta)}</b>{:else if veio !== null && veio < VALOR}<small>Ainda falta</small><b class="falta">{reais(VALOR - veio)}</b>{/if}</p></div>
      {/if}
      <button class="bt tinta todo" disabled={!vale}>{forma === 'pix' ? 'Vi o Pix cair, receber' : `Receber ${reais(VALOR)}`}</button>
    {/if}
  </form>
  <div class="bandeja">
    <header><h3>Caixa de hoje</h3><b class="total">{#key soma}<span class="sobe">{reais(soma)}</span>{/key}</b></header>
    <ul class="miolo">
      {#if dia.pago}<li class="novo"><span><b>Nair Coelho</b><small>Consulta, {nome(dia.pago).toLowerCase()}</small></span><b>{reais(VALOR)}</b></li>{/if}
      {#each JA as x (x.q)}<li><span><b>{x.q}</b><small>{x.d}, {x.f.toLowerCase()}</small></span><b>{x.v ? reais(x.v) : 'Guia'}</b></li>{/each}
    </ul>
    {#if dia.pago === 'pix'}<p class="vai"><Icone nome="certo" t={15} />Volta a aparecer às 17:30, no extrato.</p>{/if}
  </div>
</div>

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: 20px;
    align-items: start;
  }
  form {
    display: grid;
    gap: 16px;
    padding: 18px 20px 20px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    box-shadow: var(--sombra);
  }
  .conta,
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .conta {
    padding: 11px 14px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--suave);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .pix {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  .pix svg {
    width: 148px;
    height: 148px;
    border-radius: var(--r);
    background: #fff;
    animation: abre 420ms var(--curva) backwards;
  }
  @keyframes abre {
    from {
      clip-path: circle(0 at 50% 50%);
    }
    to {
      clip-path: circle(75% at 50% 50%);
    }
  }
  .pix .miudo {
    display: block;
    margin-top: 6px;
  }
  .troco {
    display: grid;
    gap: 8px;
    min-height: 150px;
    align-content: start;
  }
  .notas {
    display: flex;
    gap: 6px;
  }
  .troco p b {
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  .falta {
    color: var(--atencao);
  }
  .pronto {
    display: grid;
    justify-items: center;
    align-content: center;
    gap: 6px;
    min-height: 286px;
  }
  .pronto svg {
    fill: none;
    stroke: #fff;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .pronto circle {
    fill: var(--feito);
    stroke: none;
    transform-origin: center;
    animation: cresce 460ms var(--curva) backwards;
  }
  .pronto path {
    stroke-dasharray: 1;
    animation: traca 420ms 260ms var(--curva) backwards;
  }
  @keyframes cresce {
    from {
      transform: scale(0);
    }
  }
  @keyframes traca {
    from {
      stroke-dashoffset: 1;
    }
  }
  .valor {
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  .bandeja > header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 11px 12px;
  }
  .total {
    font-size: 17px;
    font-weight: 600;
  }
  .total span {
    display: block;
  }
  .miolo {
    display: block;
    padding: 4px 14px;
    border-radius: 10px;
    background: #fff;
  }
  li {
    min-height: 56px;
    border-bottom: 1px solid var(--linha);
    font-weight: 500;
  }
  li:last-child {
    border: 0;
  }
  .novo {
    animation: entra 620ms var(--curva) backwards;
  }
  @keyframes entra {
    from {
      min-height: 0;
      height: 0;
      opacity: 0;
      transform: translateX(-60px);
      background: var(--suave);
    }
    to {
      height: 56px;
    }
  }
  .vai {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 10px 6px;
    color: var(--feito);
    font-size: 13px;
  }
  @media (max-width: 760px) {
    .duas {
      grid-template-columns: 1fr;
    }
    form {
      padding: 16px;
    }
  }
  @media (max-width: 420px) {
    .pix {
      flex-direction: column;
      text-align: center;
    }
    .pix svg {
      width: 180px;
      height: 180px;
    }
  }
</style>
