<script lang="ts">
  import { slide } from 'svelte/transition';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { AvisoReceita, TipoMedicamento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { alta } from '../nucleo/tempo';
  import type { Linha } from './estado.svelte';
  import { seReescreve, tituloDe } from './avisa';
  import { ateQuando, comoTomar, completa, dicas, faltaDe, folhaDe, leInstrucao, quantoFalado, unidades, deTalonario } from './leitura';
  import { temDiasCertos } from './ritmo';
  import { semUnidade } from './unidade';

  /** Um remédio. Fechado é uma linha; aberto, a frase vira quanto, quando e até quando na frente da pessoa. */
  interface Props {
    x: Linha;
    n: number;
    aberto: boolean;
    leitura: boolean;
    avisos: AvisoReceita[];
    onabre: () => void;
    /** O pedaço que a Silvea não entendeu fica como está escrito. */
    onfica: () => void;
    onescreve: (t: string) => void;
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
  const { x, n, aberto, leitura, avisos, onabre, onfica, onescreve, onconta, onajusta, ontipo, onsepara, misturado, ontroca, ontira, animal = null }: Props = $props();
  const como = $derived(comoTomar(x));
  const l = $derived(leInstrucao(como));
  /** Em dias certos, "1x por dia" enganaria: a frase diz quais são. */
  const quando = $derived(l.quando && temDiasCertos(como) ? `${l.quando.replace(/ por dia$/, '')}, nos dias certos` : l.quando);
  const falta = $derived(faltaDe(x));
  const parte = $derived([x.dose, x.vezes || x.se_precisar, x.dias || x.continuo].filter(Boolean).length / 3);
  const total = $derived(x.quantidade ? `${x.quantidade} ${unidades(x.unidade, x.quantidade)}` : '');
  const FOLHA: Record<TipoMedicamento, string> = { simples: '', antibiotico: 'Antibiótico', controlado: 'Controlado, folha separada' };
  const UNIDADES = ['comprimido', 'cápsula', 'gota', 'ml', 'jato', 'aplicação', 'ampola', 'unidade', 'sachê'];
  const semUn = $derived(semUnidade(x));
  /** "10 à noite": a unidade entra na frase, ao lado do número, e vai assim para o papel. */
  const semMedida = $derived(/^(\D{0,14}?\d+(?:[.,]\d+)?)(?=\s*(?:$|,)|\s+(?:de|a|à|às|ao|pela|por|em|antes|depois|no|na|se)(?![\p{L}]))/iu.exec(como));
  const pilulas = $derived([...new Set([...(semUn || UNIDADES.includes(x.unidade) ? [] : [x.unidade]), ...UNIDADES])].filter((v) => v !== 'unidade' || semMedida));
  function onunidade(v: string): void {
    const m = semMedida;
    if (m) onescreve(`${m[0]} ${unidades(v, Number(/[\d.,]+$/.exec(m[0])![0].replace(',', '.')))}${como.slice(m[0].length)}`);
    onajusta({ unidade: v });
  }
  const calmo = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let campo = $state<HTMLInputElement>();
  $effect(() => {
    if (aberto && !leitura) campo?.focus({ preventScroll: true });
  });
</script>

<li class={['cartao sobe', { aberto, alerta: avisos.length }]} data-mao style:--i={n}>
  <div class="topo">
    <button class="abre" aria-expanded={aberto} disabled={leitura} onclick={onabre}>
      {#if !aberto}<span class="n">{n + 1}</span>{/if}
      <span class="cresce"><b>{x.nome}</b><small>{aberto ? [semUn ? '' : x.unidade, FOLHA[folhaDe(x)]].filter(Boolean).join('. ') : como || 'Falta dizer como tomar'}</small></span>
      {#if !aberto}<span class={['total', { falta }]}>{falta ? `Falta ${falta}` : total}</span>{/if}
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
      <label class="campo"><span>Como {animal ? 'dar' : 'tomar'}, do seu jeito</span><input bind:this={campo} data-mao-falta={falta ? '' : undefined} id="como-{x.chave}" class="entrada" value={como} maxlength="500" placeholder={semUn ? 'Quanto, quando e por quantos dias' : `1 ${x.unidade} de 8 em 8 horas por 5 dias`} oninput={(e) => onescreve(e.currentTarget.value)} /></label>
      {#if l.sobra.length}<p class="aviso nele sobe" role="status"><Icone nome="alerta" /><span class="cresce"><b>Não entendi “{l.sobra.join('”, “')}”.</b> Reescreva, ou confirme que sai assim no papel.</span><button class="bt" type="button" onclick={onfica}>Fica assim</button></p>{/if}
      {#if l.dois}
        {#await import('./Dois.svelte') then { default: Dois }}<Dois {como} dias={l.dois} onfica={(f) => { onescreve(f); campo?.focus(); }} />{/await}
      {:else}<div class="dicas" role="group" aria-label="Completar a frase">
        {#each dicas(l, semUn ? '' : x.unidade, animal !== null) as d, i (d.t)}<button class="sobe" style:--i={i} onclick={() => { onescreve(completa(como, d)); campo?.focus(); }}>{d.t}</button>{/each}
      </div>{/if}
      {#if animal}{#await import('../areas/animal/Dose.svelte') then { default: Dose }}{#key `${x.nome} ${x.unidade}`}<Dose paciente={animal} remedio={x.nome} unidade={x.unidade} onusa={(d) => { onescreve(x.dose ? como.replace(/^\S+\s+\S+/, d) : [d, como].filter(Boolean).join(' ')); campo?.focus(); }} />{/key}{/await}{/if}
      <div class="lido">
        <div class="tres">
          <i class="nivel"><b style:transform="scaleX({parte})"></b></i>
          <p><small>Quanto</small><b class={{ vazia: !x.dose }}>{x.dose ? quantoFalado(l, x.dose, x.unidade) : 'falta'}</b></p>
          <p><small>Quando</small><b class={{ vazia: !quando }}>{quando || 'falta'}</b></p>
          <p><small>Até</small><b class={{ vazia: !x.dias && !x.continuo }}>{x.continuo ? 'uso contínuo' : x.dias ? ateQuando(como, sessao.hoje, x.dias) : l.dois ? 'escolha' : 'falta'}</b></p>
        </div>
        <div class="conta" role="group" aria-label="Total">
          <button aria-label="Menos" disabled={!x.quantidade || x.quantidade < 2} onclick={() => onconta(x.quantidade! - 1)}><Icone nome="menos" /></button>
          <label><small>Total</small><input inputmode="numeric" aria-label="Quantidade total de {x.nome}" value={x.quantidade ?? ''} onchange={(e) => { const q = Math.round(Number(e.currentTarget.value)); onconta(q > 0 && q <= 2000 ? q : 0); }} /></label>
          <button aria-label="Mais" disabled={(x.quantidade ?? 0) >= 2000} onclick={() => onconta((x.quantidade ?? 0) + 1)}><Icone nome="mais" /></button>
        </div>
      </div>
      {#if deTalonario(x)}<label class="campo sobe"><span>Número da notificação, no talonário</span><input class="entrada" maxlength="40" autocomplete="off" value={x.talonario ?? ''} oninput={(e) => onajusta({ talonario: e.currentTarget.value.trim() || null })} /><small class="apoio">Lista {x.lista}: este remédio sai no talonário oficial, preenchido à mão. Aqui fica o registro.</small></label>{/if}
      {#if !x.medicamento_id}
        {#if x.falta_tipo || x.tipo_dito}
          <div class={['qual', { falta: x.falta_tipo }]} role="group" aria-label="Tipo de receita de {x.nome}">
            <p><b>{x.falta_tipo ? 'Qual é o tipo desta receita?' : 'O tipo, como você disse'}</b><span>Não conheço este nome. Antibiótico e controlado têm regra própria na farmácia, e não dá para supor.</span></p>
            <div class="linha quebra">{#each [{ v: 'simples', t: 'Simples' }, { v: 'antibiotico', t: 'Antibiótico' }, { v: 'controlado', t: 'Controlado' }] as const as o (o.v)}<button type="button" class="pilula" aria-pressed={Boolean(x.tipo_dito) && x.tipo === o.v} onclick={() => ontipo(o.v)}>{o.t}</button>{/each}</div>
          </div>
        {/if}
        {#if l.un}<p class="miudo">Fora do catálogo.</p>
        {:else}<div class={['qual', { falta: semUn }]} role="group" aria-label="Unidade de {x.nome}">
          <p><b>{semUn ? 'Em que unidade?' : 'A unidade'}</b><span>Fora do catálogo: quem diz é você.</span></p>
          <div class="linha quebra">{#each pilulas as v (v)}<button type="button" class="pilula" aria-pressed={!semUn && x.unidade === v} onclick={() => onunidade(v)}>{v}</button>{/each}</div>
        </div>{/if}
      {/if}
    </div>
  {/if}
</li>

<style>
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
  .lido {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 24px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .tres {
    flex: 1 1 320px;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .nivel {
    grid-column: 1 / -1;
    height: 10px;
    border-radius: var(--r-p);
    background: var(--linha-forte);
    overflow: hidden;
  }
  .nivel b {
    display: block;
    height: 100%;
    border-radius: var(--r-p);
    background: var(--cor);
    transform-origin: left;
    transition: transform 420ms var(--curva);
  }
  .tres p b {
    font-weight: 600;
  }
  .tres .vazia {
    color: var(--atencao);
  }
  .conta {
    display: flex;
    align-items: center;
  }
  .conta button {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo-g);
    border-radius: var(--r);
  }
  .conta button:hover:not(:disabled) {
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
