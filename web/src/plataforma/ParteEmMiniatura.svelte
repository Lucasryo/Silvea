<script lang="ts">
  import type { ParteId } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';

  /** Uma parte da consulta em desenho pequeno, com exemplo inventado. Mostra a forma da tela, sem ser a tela. */
  const { parte, area, corpo = false }: { parte: ParteId; area: AreaId; corpo?: boolean } = $props();
  const ESCRITO: Record<AreaId, string> = {
    medica: 'Dor no joelho direito há 3 semanas, pior ao descer escada. Sem inchaço. Volta em 30 dias.',
    odonto: 'Dente 26 sensível ao frio. Restauração antiga, com a borda aberta. Combinado trocar na próxima.',
    nutricao: 'Pulou o café em quatro dias da semana. Janta tarde. Quer treinar cedo com mais energia.',
    veterinaria: 'Espirra há 3 dias e come bem. Sem febre. Volta antes se parar de comer.',
    psicologia: 'Contou da semana na casa da mãe. Dormiu melhor. Combinado anotar o que vem antes da insônia.',
    fisioterapia: 'Subiu a escada sem apoio. Dor 3 ao agachar. Aumentei a carga do exercício.',
    fono: 'Engasgou menos com líquido. Repetiu bem as palavras com R no começo.',
    terapia_ocupacional: 'Abotoou a camisa sem ajuda. Ainda precisa de apoio com o talher.',
    estetica: 'Pele menos vermelha que da última vez. Segue o protetor de manhã e à tarde.',
    podologia: 'Unha do dedão direito encravada no canto. Sem secreção. Trocar o calçado.',
  };
  /** Nome, valor escrito e quanto da barra ele enche. */
  const EXAME: Partial<Record<AreaId, [string, string, number][]>> = {
    veterinaria: [['Peso', '4,2 kg', 0.5], ['Temperatura', '38,4 °C', 0.45], ['Escore corporal', '5 de 9', 0.55]],
    fisioterapia: [['Dor', '3 de 10', 0.3], ['Amplitude', '110 graus', 0.75], ['Força', '4 de 5', 0.8]],
    fono: [['Articulação', '7 de 10', 0.7], ['Deglutição', '8 de 10', 0.8], ['Voz', '6 de 10', 0.6]],
    terapia_ocupacional: [['Vestir', 'sem ajuda', 1], ['Comer', 'com apoio', 0.6], ['Banho', 'com ajuda', 0.35]],
    estetica: [['Oleosidade', '4 de 10', 0.4], ['Manchas', '3 de 10', 0.3], ['Vermelhidão', '2 de 10', 0.2]],
    podologia: [['Unha', 'encravada', 0.7], ['Pele', 'seca', 0.4], ['Sensibilidade', 'normal', 1]],
  };
  const MEDIDAS: [string, string, string][] = [['Peso', '71,4 kg', '0,6 12,8 24,7 36,12 48,15 60,18'], ['Cintura', '84 cm', '0,5 12,5 24,9 36,11 48,16 60,17'], ['Dobras', '92 mm', '0,4 12,7 24,10 36,10 48,14 60,16']];
  const DENTES = Array.from({ length: 14 }, (_, i) => {
    const a = Math.PI * (1.04 - (i / 13) * 1.08);
    return { x: 110 + Math.cos(a) * 88, y: 14 + Math.sin(a) * 74, r: 6.5 + Math.abs(i - 6.5) * 0.45 };
  });
</script>

<div class="desenho surge" aria-hidden="true">
  {#if parte === 'texto'}
    <div class="escrita"><p>{ESCRITO[area]}<i></i></p>
      {#if corpo}<svg viewBox="0 0 60 130" width="60"><path d="M30 4a9 9 0 0 1 5 16.5c8 2 13 4 14 12l4 28-5 1-6-22 1 24-3 31 1 30h-8l-3-38-3 38h-8l1-30-3-31 1-24-6 22-5-1 4-28c1-8 6-10 14-12A9 9 0 0 1 30 4Z" /><circle class="vez" cx="38" cy="94" r="4.5" /></svg>{/if}</div>
  {:else if parte === 'boca'}
    <svg viewBox="0 0 220 104" width="220" class="solta">{#each DENTES as d, i (i)}<circle cx={d.x} cy={d.y} r={d.r} class={{ vez: i === 2 }} />{/each}</svg>
    <p class="frase"><b>Dente 26</b>, três caminhos, cada um com o preço</p>
  {:else if parte === 'medidas'}
    <ul>{#each MEDIDAS as [n, v, p] (n)}<li><span>{n}</span><svg viewBox="-3 0 66 24" width="66"><polyline points={p} /><circle class="vez" cx="60" cy={p.split(',').at(-1)} r="3" /></svg><b>{v}</b></li>{/each}</ul>
  {:else if parte === 'plano'}
    <ul>{#each [['7:00', 'Café', 0.55], ['10:00', 'Lanche', 0.25], ['12:30', 'Almoço', 0.9], ['20:00', 'Jantar', 0.7]] as [h, n, q] (n)}<li><small>{h}</small><span>{n}</span><i class="barra" style:--q={q}></i></li>{/each}</ul>
  {:else if parte === 'entrega'}
    <div class="par"><div class="papel"><b></b><i></i><i></i><i></i><i></i></div><div class="celular"><b></b><i></i><i></i><i></i></div></div>
    <p class="frase">O plano sai na folha e abre no celular</p>
  {:else if parte === 'exame'}
    <ul>{#each EXAME[area] ?? [] as [n, v, q] (n)}<li><span>{n}</span><i class="barra" style:--q={q}></i><b>{v}</b></li>{/each}</ul>
  {:else if parte === 'vacinas'}
    <ul><li><span>Antirrábica</span><i class="doses"><i class="cheia"></i><i class="cheia"></i><i class="vez"></i></i><b>em 12 dias</b></li><li><span>Quádrupla</span><i class="doses"><i class="cheia"></i><i class="cheia"></i><i></i></i><b>em junho</b></li></ul>
  {:else if parte === 'remedios'}
    <p class="conta"><span>4,2 kg<small>o peso de hoje</small></span><em>vezes</em><span>10 mg<small>por quilo</small></span><em>dá</em><span class="da">42 mg<small>por dose</small></span></p>
  {:else if parte === 'internacao'}
    <div class="boxes"><span><b>Box 1</b><small class="tarde">soro atrasado</small></span><span><b>Box 2</b><small>comida às 11:00</small></span><span><b>Gatil 1</b><small>remédio às 14:00</small></span><span class="livre">Gatil 2, livre</span></div>
  {:else if parte === 'escalas'}
    <ul>{#each [['Pouco interesse', 1], ['Sono ruim', 2], ['Cansaço', 1]] as [n, q] (n)}<li><span>{n}</span><i class="doses">{#each [0, 1, 2, 3] as k (k)}<i class={{ vez: k === q }}></i>{/each}</i></li>{/each}</ul>
    <p class="frase"><b>Soma 4</b>, feita na hora</p>
  {:else if parte === 'sigilosa'}
    <div class="tapada"><i></i><i></i><i></i></div>
    <p class="frase"><b>Só quem escreveu abre.</b> Nem a gerência lê</p>
  {:else if parte === 'tratamento'}
    <div class="casas">{#each { length: 10 } as _, k (k)}<i class={{ cheia: k < 6, vez: k === 6 }}></i>{/each}</div>
    <p class="frase"><b>6 de 10</b>, a de hoje é a sétima</p>
  {:else if parte === 'mapa'}
    <svg viewBox="0 0 120 120" width="112" class="solta"><path d="M60 6c26 0 38 18 37 44-1 30-18 62-37 62S24 80 23 50C22 24 34 6 60 6Z" /><path class="traco" d="M39 50c4-4 11-4 15 0M66 50c4-4 11-4 15 0M60 54v18l-5 4M48 90c7 5 17 5 24 0" /><circle class="ponto" cx="46" cy="28" r="3.5" /><circle class="ponto" cx="60" cy="25" r="3.5" /><circle class="ponto" cx="74" cy="28" r="3.5" /><circle class="vez" cx="33" cy="54" r="4" /></svg>
    <p class="frase">Produto e lote guardados em cada ponto</p>
  {/if}
</div>

<style>
  .desenho {
    display: grid;
    align-content: start;
    gap: 14px;
    font-size: 13px;
  }
  .escrita {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
  }
  .escrita p {
    max-width: 34ch;
    line-height: 1.6;
  }
  .escrita p i {
    display: inline-block;
    width: 2px;
    height: 1.1em;
    margin-left: 2px;
    background: var(--cor);
    vertical-align: -2px;
    animation: pisca 1.1s steps(2, jump-none) infinite;
  }
  @keyframes pisca {
    to {
      opacity: 0;
    }
  }
  svg {
    flex: none;
    fill: var(--nevoa);
    stroke: var(--tinta-3);
    stroke-width: 1.4;
    overflow: visible;
  }
  .solta {
    justify-self: center;
  }
  svg .vez {
    fill: var(--cor);
    stroke: none;
  }
  .ponto {
    fill: var(--feito);
    stroke: none;
  }
  polyline,
  .traco {
    fill: none;
  }
  .frase {
    color: var(--tinta-2);
    text-align: center;
  }
  b {
    color: var(--tinta);
    font-weight: 600;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 36px;
    border-bottom: 1px solid var(--linha);
  }
  li:last-child {
    border: 0;
  }
  li span {
    flex: 1;
    min-width: 0;
  }
  li b {
    min-width: 66px;
    text-align: right;
  }
  small {
    color: var(--tinta-2);
    font-size: 12px;
  }
  li small {
    width: 34px;
  }
  .barra {
    width: 34%;
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(var(--feito), var(--feito)) no-repeat 0 / calc(var(--q) * 100%) 100% var(--linha);
  }
  .doses {
    display: flex;
    gap: 5px;
  }
  .doses i {
    width: 12px;
    height: 12px;
    border: 1.5px solid var(--linha-forte);
    border-radius: 50%;
  }
  .casas {
    display: flex;
    justify-content: center;
    gap: 4px;
  }
  .casas i {
    width: 15px;
    height: 26px;
    border: 1.5px solid var(--linha-forte);
    border-radius: 4px;
  }
  .casas .cheia,
  .doses .cheia {
    border-color: var(--feito);
    background: var(--feito);
  }
  .casas .vez,
  .doses .vez {
    border-color: var(--cor);
    background: var(--cor);
  }
  .par {
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: 14px;
  }
  .papel,
  .celular {
    display: grid;
    align-content: start;
    gap: 7px;
    width: 84px;
    height: 112px;
    padding: 12px 10px;
    border: 1px solid var(--linha-forte);
    border-radius: 3px;
    box-shadow: var(--sombra-p);
  }
  .celular {
    width: 56px;
    height: 100px;
    padding: 13px 8px;
    border: 2.5px solid var(--tinta);
    border-radius: 10px;
  }
  .par b,
  .par i,
  .tapada i {
    height: 5px;
    border-radius: 2px;
    background: var(--linha-forte);
  }
  .par b {
    width: 60%;
    background: var(--cor);
  }
  .par i:last-child,
  .tapada i:last-child {
    width: 55%;
  }
  .tapada {
    display: grid;
    gap: 9px;
  }
  .tapada i {
    height: 13px;
    background: var(--feito);
  }
  .conta {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: center;
    gap: 6px 12px;
    font-size: 17px;
    font-weight: 600;
  }
  .conta small,
  .boxes small,
  .boxes b {
    display: block;
    font-weight: 400;
  }
  .boxes b {
    font-weight: 600;
  }
  .conta em {
    color: var(--tinta-2);
    font-size: 13px;
    font-style: normal;
    font-weight: 400;
  }
  .da {
    padding: 4px 10px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .boxes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
  .boxes span {
    min-height: 54px;
    padding: 8px 11px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .boxes .livre {
    display: grid;
    align-items: center;
    border-style: dashed;
    color: var(--tinta-2);
  }
  @container tipo (max-width: 460px) {
    .barra {
      width: 22%;
    }
    li {
      gap: 8px;
    }
    li b {
      min-width: 0;
    }
  }
  .boxes .tarde {
    color: var(--atencao);
    font-weight: 600;
  }
</style>
