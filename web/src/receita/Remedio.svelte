<script lang="ts">
  import { slide } from 'svelte/transition';
  import type { AvisoReceita, ItemReceita, TipoMedicamento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { alta } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { pede } from '../nucleo/api';
  import type { Campos, Linha } from './estado.svelte';
  import { seReescreve, tituloDe } from './avisa';
  import { deTalonario, folhaDe } from './folhas';
  import { comForma, fraseDe, noPapel } from './frase';
  import { doseFalada, UNIDADES, unidades } from './palavras';
  import Toque from './Toque.svelte';

  /** Um remédio. A frase do papel é uma só: ou a que a pessoa escreveu, letra por letra, ou a que os toques dela montam. */
  interface Props {
    x: Linha;
    n: number;
    aberto: boolean;
    leitura: boolean;
    avisos: AvisoReceita[];
    onabre: () => void;
    /** O que o servidor ainda pede deste item. */
    falta: { oque: string; texto: string } | undefined;
    /** Nem o catálogo nem a lista de marcas conhece o nome. */
    desconhecido: boolean;
    onescreve: (t: string) => void;
    ontoca: (p: Campos) => void;
    onobserva: (t: string) => void;
    onconta: (n: number) => void;
    onajusta: (p: { unidade?: string; talonario?: string | null }) => void;
    /** O tipo de receita, quando a Silvea não conhece o nome. */
    ontipo: (t: TipoMedicamento) => void;
    /** O outro remédio que ficou no jeito de tomar deste. */
    misturado: { outro: string; noNome?: boolean } | undefined;
    onsepara: () => void;
    ontroca: (de: Origem) => void;
    ontira: () => void;
    /** Só para animal: abre a conta da dose pelo peso. */
    animal?: string | null;
  }
  const { x, n, aberto, leitura, avisos, falta, desconhecido, onabre, onescreve, ontoca, onobserva, onconta, onajusta, ontipo, onsepara, misturado, ontroca, ontira, animal = null }: Props = $props();
  const frase = $derived(fraseDe(x));
  const papel = $derived(noPapel(x));
  const doTexto = $derived(x.jeito !== 'campos' && Boolean(x.instrucao));
  const tocou = $derived(x.jeito === 'campos' && Boolean(x.dose || x.vezes || x.se_precisar || x.dias || x.continuo));
  const total = $derived(x.quantidade ? `${x.quantidade} ${unidades(x.unidade, x.quantidade)}` : '');
  const FOLHA: Record<TipoMedicamento, string> = { simples: '', antibiotico: 'Antibiótico', controlado: 'Controlado, folha separada' };
  /** O que o servidor entendeu da frase inteira. O que ele não leu vale como está escrito. */
  const leu = $derived([x.dose ? doseFalada(x.dose, x.unidade) : '', x.vezes ? `${x.vezes === 1 ? 'uma vez' : `${x.vezes} vezes`} por dia` : '', x.se_precisar ? 'se precisar' : '', x.continuo ? 'uso contínuo' : x.dias ? plural(x.dias, 'dia', 'dias') : ''].filter(Boolean).join(', '));
  /** Tocar num item que já tem frase não junta as duas: mostra a de cada jeito, e a pessoa fica com uma. */
  let outra = $state.raw<{ c: Campos; frase: string } | null>(null);
  let vez = 0;
  const campos = $derived({ dose: x.dose, vezes: x.vezes, se_precisar: x.se_precisar, dias: x.dias, continuo: x.continuo, unidade: x.unidade });
  async function experimenta(p: Campos): Promise<void> {
    const c = { ...(outra?.c ?? campos), ...p }, minha = ++vez;
    outra = { c, frase: outra?.frase ?? '' };
    const r = await pede<{ itens: ItemReceita[] }>('POST', '/receitas/como-sai', { itens: [{ medicamento_id: x.medicamento_id, nome: x.nome, ...(x.tipo && { tipo: x.tipo }), ...campos, ...c, jeito: 'campos', instrucao: '', quantidade: null }] }, { repete: true }).catch(() => null);
    if (minha === vez && outra) outra = { c, frase: r?.itens[0] ? fraseDe(r.itens[0]) : '' };
  }
  /** A dose da conta pelo peso. Frase que já diz quanto não ganha outra: a pessoa escolhe. */
  function usaDose(d: string): void {
    const dose = Number(/^[\d.,]+/.exec(d)?.[0].replace(',', '.')) || (/^mei[oa]/.test(d) ? 0.5 : null);
    if (!doTexto) ontoca({ dose });
    else if (x.dose) void experimenta({ dose });
    else onescreve(`${d} ${x.instrucao}`);
  }
  const MOMENTO = ['de manhã', 'à noite'], ENGOLE = /^(?:comprimido|cápsula|gota|ml|sachê)$/, COMIDA = /comer|comida|jejum/;
  /** O que oferecer para a linha de observação: só para o que se engole, e nada que ela já diga ou que brigue com o que diz. */
  const dicas = $derived(!ENGOLE.test(x.unidade) ? [] : [...(x.vezes === 1 ? MOMENTO : []), ...(animal ? ['junto com a comida', 'em jejum'] : ['depois de comer', 'em jejum', 'com um copo de água'])].filter((d) => !x.instrucao.includes(d) && !(MOMENTO.includes(d) && MOMENTO.some((m) => x.instrucao.includes(m))) && !(COMIDA.test(d) && COMIDA.test(x.instrucao))));
  const calmo = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let campo = $state<HTMLTextAreaElement>();
  $effect(() => {
    if (aberto && !leitura) campo?.focus({ preventScroll: true });
  });
  $effect(() => {
    if (!aberto || !doTexto) outra = null;
  });
</script>

<li class={['cartao sobe', { aberto, alerta: avisos.length }]} data-mao style:--i={n}>
  <div class="topo">
    <button class="abre" aria-expanded={aberto} disabled={leitura} onclick={onabre}>
      {#if !aberto}<span class="n">{n + 1}</span>{/if}
      <span class="cresce"><b>{aberto ? x.nome : comForma(x)}</b><small>{aberto ? [x.unidade, FOLHA[folhaDe(x)]].filter(Boolean).join('. ') : frase || (tocou ? 'Montando a frase' : 'Falta dizer como tomar')}</small></span>
      {#if !aberto}<span class={['total', { falta: falta }]}>{falta ? 'Falta completar' : total}</span>{/if}
    </button>
    {#if aberto}
      <button class="bt so solto" aria-label="Trocar {x.nome}" title="Trocar" onclick={(e) => ontroca(origemDe(e))}><Icone nome="troca" /></button>
      <button class="bt so solto" aria-label="Tirar {x.nome}" title="Tirar" onclick={ontira}><Icone nome="lixo" /></button>
    {/if}
    {#if !leitura}<button class="bt so solto" aria-label={aberto ? 'Fechar' : `Abrir ${x.nome}`} tabindex="-1" onclick={onabre}><Icone nome={aberto ? 'cima' : 'baixo'} /></button>{/if}
  </div>
  {#each avisos as a (a.id)}
    <p class={['aviso sobe', { trava: a.trava }]}><Icone nome="alerta" /><span class="cresce"><b>{tituloDe(a).replace(/([^?.])$/, '$1.')}</b> {a.texto}{#if a.justificativa}<em>Justificativa: {a.justificativa}</em>{/if}</span>{#if a.id.startsWith('dois_no_nome:') && !leitura}<button class="bt" onclick={onsepara}>Separar</button>{:else if a.trava && !seReescreve(a) && !leitura}<button class="bt" onclick={(e) => ontroca(origemDe(e))}>Trocar</button>{/if}</p>
  {/each}
  {#if misturado && !leitura}
    <p class="aviso trava sobe" role="alert"><Icone nome="alerta" /><span class="cresce"><b>{misturado.noNome ? `Há dois remédios neste nome. O outro é ${alta(misturado.outro)}.` : `${alta(misturado.outro)} está no jeito de tomar deste.`}</b> Cada remédio vai no seu item, senão a receita não assina.</span><button class="bt" onclick={onsepara}>Separar</button></p>
  {/if}
  {#if aberto && !leitura}
    <div class="dentro" transition:slide={{ duration: calmo ? 0 : 260 }}>
      {#if !tocou}
        <label class="campo"><span>Como {animal ? 'dar' : 'tomar'}, do seu jeito</span><textarea bind:this={campo} rows={1 + Math.floor(x.instrucao.length / 36)} data-mao-falta={falta ? '' : undefined} id="como-{x.chave}" class="entrada frase" value={x.instrucao} maxlength="500" placeholder="1 {x.unidade || 'comprimido'} de 8 em 8 horas por 5 dias" oninput={(e) => onescreve(e.currentTarget.value.replace(/\s*\n\s*/g, ' '))}></textarea></label>
        {#if doTexto}<p class="miudo">Sai no papel assim, letra por letra.{#if leu}{' '}Entendi: {leu}.{/if}</p>{/if}
      {/if}
      {#if animal}{#await import('../areas/animal/Dose.svelte') then { default: Dose }}{#key `${x.nome} ${x.unidade}`}<Dose paciente={animal} remedio={x.nome} unidade={x.unidade} onusa={usaDose} />{/key}{/await}{/if}
      {#if doTexto && !outra}<button type="button" class="bt solto tocar" onclick={() => (outra = { c: campos, frase: '' })}>Trocar por toques</button>
      {:else}<div class="caixa"><Toque x={outra ? { ...x, ...outra.c } : x} id={tocou ? `como-${x.chave}` : `toca-${x.chave}`} ontoca={(p) => (doTexto ? void experimenta(p) : ontoca(p))} /></div>{/if}
      {#if outra?.frase}
        <div class="qual falta sobe" role="alert">
          <p><b>Qual das duas vai no papel?</b></p>
          <div class="duas">
            <button type="button" onclick={() => (outra = null)}><small>O que está escrito</small>{x.instrucao}</button>
            <button type="button" onclick={() => { const c = outra!.c; outra = null; ontoca(c); }}><small>O que você tocou</small>{outra.frase}</button>
          </div>
        </div>
      {:else if outra}<button type="button" class="bt solto tocar" onclick={() => (outra = null)}>Ficar com o que está escrito</button>{/if}
      {#if tocou}
        <label class="campo"><span>Observação, em linha separada</span><input class="entrada" value={x.instrucao} maxlength="500" placeholder="Se quiser" oninput={(e) => onobserva(e.currentTarget.value)} /></label>
        {#if dicas.length}<div class="dicas" role="group" aria-label="Completar a observação">{#each dicas as d (d)}<button type="button" onclick={() => onobserva([x.instrucao.trim().replace(/[,.]$/, ''), d].filter(Boolean).join(', '))}>{d}</button>{/each}</div>{/if}
        <div class="papel" role="status"><small>No papel</small><b>{papel.frase || 'Montando a frase'}</b>{#if papel.nota}<span>{papel.nota}</span>{/if}<button type="button" class="bt solto" disabled={!papel.frase} onclick={() => { onescreve(frase); setTimeout(() => campo?.focus()); }}>Escrever do meu jeito</button></div>
      {/if}
      <div class={['conta', { falta: falta?.oque === 'total' }]} role="group" aria-label="Total">
        <span class="cresce">Entregar na farmácia{#if x.total}<button type="button" class="bt solto" onclick={() => onconta(0)}>Usar a conta</button>{/if}</span>
        <button type="button" aria-label="Menos" disabled={!x.quantidade || x.quantidade < 2} onclick={() => onconta(x.quantidade! - 1)}><Icone nome="menos" /></button>
        <label><input inputmode="numeric" aria-label="Quantidade total de {x.nome}" placeholder="Total" value={x.quantidade ?? ''} onchange={(e) => { const q = Math.round(Number(e.currentTarget.value)); onconta(q > 0 && q <= 2000 ? q : 0); }} /></label>
        <button type="button" aria-label="Mais" disabled={(x.quantidade ?? 0) >= 2000} onclick={() => onconta((x.quantidade ?? 0) + 1)}><Icone nome="mais" /></button>
      </div>
      {#if falta && falta.oque !== 'tipo' && falta.oque !== 'talonario' && (doTexto || tocou)}<p class="aviso nele" role="status"><Icone nome="alerta" /><span class="cresce">{alta(falta.texto)}</span></p>{/if}
      {#if deTalonario(x)}<label class="campo sobe"><span>Número da notificação, no talonário</span><input class="entrada" maxlength="40" autocomplete="off" value={x.talonario ?? ''} oninput={(e) => onajusta({ talonario: e.currentTarget.value.trim() || null })} /><small class="apoio">Lista {x.lista}: este remédio sai no talonário oficial, preenchido à mão. Aqui fica o registro.</small></label>{/if}
      {#if !x.medicamento_id}
        {#if x.falta_tipo || x.tipo_dito}
          <div class={['qual', { falta: x.falta_tipo }]} role="group" aria-label="Tipo de receita de {x.nome}">
            <p><b>{x.falta_tipo ? 'Qual é o tipo desta receita?' : 'O tipo, como você disse'}</b><span>Não conheço este nome. Antibiótico e controlado têm regra própria na farmácia, e não dá para supor.</span></p>
            <div class="linha quebra">{#each [{ v: 'simples', t: 'Simples' }, { v: 'antibiotico', t: 'Antibiótico' }, { v: 'controlado', t: 'Controlado' }] as const as o (o.v)}<button type="button" class="pilula" aria-pressed={Boolean(x.tipo_dito) && x.tipo === o.v} onclick={() => ontipo(o.v)}>{o.t}</button>{/each}</div>
          </div>
        {/if}
        {#if desconhecido}<p class="miudo">Não conheço este nome: a alergia e a dose, confira você.</p>{/if}
        {#if doTexto && !outra && falta?.oque === 'unidade'}<div class="qual falta" role="group" aria-label="Unidade de {x.nome}">
          <p><b>Em que unidade?</b></p>
          <div class="linha quebra">{#each UNIDADES as v (v)}<button type="button" class="pilula" aria-pressed={x.unidade === v} onclick={() => onajusta({ unidade: v })}>{v}</button>{/each}</div>
        </div>{/if}
      {/if}
    </div>
  {/if}
</li>

<style>
  /* A frase do papel aparece inteira, em quantas linhas precisar. */
  .frase {
    field-sizing: content;
    resize: none;
    padding-block: 9px;
    line-height: 1.5;
  }
  li {
    transition: border-color 180ms;
  }
  .aberto {
    border-color: var(--linha-forte);
  }
  .alerta {
    border-color: color-mix(in srgb, var(--atencao) 55%, var(--papel));
  }
  .topo {
    display: flex;
    align-items: center;
    padding-right: 8px;
  }
  .abre {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 54px;
    padding: 10px 8px 10px 18px;
    border-radius: var(--r-g);
  }
  .n {
    color: var(--tinta-2);
  }
  .abre b {
    display: block;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .total {
    font-size: 13.5px;
    font-weight: 600;
    text-align: right;
  }
  .total.falta {
    color: var(--atencao);
  }
  .aviso {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0 12px 12px;
    padding: 10px 10px 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .aviso b {
    font-weight: 600;
  }
  .aviso em {
    display: block;
    font-style: normal;
    font-size: 12.5px;
  }
  .trava {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .dentro {
    display: grid;
    gap: 12px;
    padding: 0 16px 16px;
  }
  .dentro .entrada {
    min-height: 44px;
    background: var(--papel);
  }
  .dicas {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .dicas button {
    min-height: var(--alvo);
    padding: 0 15px;
    border: 1px solid var(--linha-forte);
    border-radius: 6px;
    font-size: 13px;
    font-weight: 500;
  }
  .dicas button:hover {
    border-color: var(--cor);
    background: var(--suave);
  }
  .tocar {
    justify-self: start;
  }
  .caixa,
  .papel {
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .papel {
    display: grid;
    gap: 4px;
    overflow-wrap: anywhere;
  }
  .papel b {
    font-weight: 600;
  }
  .papel .bt {
    justify-self: start;
    margin-top: 6px;
  }
  .duas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    gap: 8px;
  }
  .duas button {
    padding: 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    text-align: left;
    overflow-wrap: anywhere;
  }
  .duas button:hover {
    border-color: var(--cor);
  }
  .conta {
    display: flex;
    align-items: center;
    padding: 4px 4px 4px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .conta.falta {
    background: var(--atencao-suave);
  }
  .conta > button {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo-g);
    border-radius: var(--r);
  }
  .conta > button:hover:not(:disabled) {
    background: var(--linha);
  }
  .conta label {
    text-align: center;
  }
  .conta input {
    width: 64px;
    height: 34px;
    border: 0;
    border-radius: var(--r-p);
    background: none;
    text-align: center;
    font-size: 18px;
    font-weight: 600;
  }
  .qual {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .qual.falta {
    background: var(--atencao-suave);
  }
  .qual b,
  .qual span {
    display: block;
  }
  .qual b {
    font-weight: 600;
  }
  .qual.falta b {
    color: var(--atencao);
  }
  .qual span {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .nele {
    margin: 0;
    flex-wrap: wrap;
  }
  .nele .cresce {
    flex-basis: 200px;
    overflow-wrap: anywhere;
  }
  @media (max-width: 560px) {
    .abre {
      flex-wrap: wrap;
      gap: 2px 12px;
    }
    .total {
      width: 100%;
      padding-left: 24px;
      text-align: left;
    }
    .aviso {
      flex-wrap: wrap;
    }
  }
</style>
