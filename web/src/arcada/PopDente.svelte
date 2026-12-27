<script lang="ts">
  import { onMount } from 'svelte';
  import { reais } from '../nucleo/dinheiro';
  import type { FaceDente, TipoCaminho } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import Passo from '../pecas/Passo.svelte';
  import { alta, DIZ, faceNome, FACES, lugar, NOMES, nomeVisita, preco, TRAT, type Dente, type Marca } from './dados';
  import type { Arcada } from './estado.svelte';

  /** Um dente aberto: as faces, o que ele tem e os caminhos. O caminho aparece no dente antes de escolher. */
  interface Props { a: Arcada; n: number; dentro: boolean; preve: TipoCaminho | null; ondentro: () => void; onpreve: (k: TipoCaminho | null) => void; onface: (f: FaceDente) => void; onespiaface: (f: FaceDente | null) => void; onfecha: () => void }
  const { a, n, dentro, preve, ondentro, onpreve, onface, onespiaface, onfecha }: Props = $props();
  const id = $props.id();
  let caixa: HTMLDivElement;
  onMount(() => caixa.focus({ preventScroll: true }));

  const t = $derived<Dente>(a.dentes[n] ?? {});
  const passo = $derived(a.plano.find((p) => p.n === n));
  const lista = $derived.by(() => {
    const c = a.caminhos(n);
    // Escolha feita à mão continua na lista, mesmo sem regra que a sugira.
    return passo && !c.some((x) => x.k === passo.k) ? [...c, { k: passo.k, porque: 'Escolhido por você.' }] : c;
  });
  const marcas = $derived<Marca[]>(t.falta ? ['falta', 'impl', 'ponte'] : ['trinca', 'polpa', 'canal', 'coroa', 'falta']);
  let nota = $derived(t.nota ?? '');

  function marca(q: Marca): void {
    const x: Dente = { ...t };
    if (x[q]) delete x[q];
    else x[q] = 1;
    // Dente que falta não tem face, nervo nem quebra. A nota da pessoa fica.
    if (q === 'falta') a.marca(n, x.falta ? { falta: 1, ...(t.nota && { nota: t.nota }) } : { ...(t.nota && { nota: t.nota }) });
    else a.marca(n, x);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  bind:this={caixa}
  class="dente rola"
  role="dialog"
  aria-labelledby={id}
  tabindex="-1"
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      e.stopPropagation();
      onfecha();
    }
  }}
>
  <header class="linha">
    <div class="cresce"><h2 {id}><span>{n}</span> {alta(NOMES[n % 10]!)}</h2><p class="apoio">{alta(lugar(n))}</p></div>
    {#if !t.falta}<button class={['bt', { ligado: dentro }]} aria-pressed={dentro} onclick={ondentro}>{dentro ? 'Ver por fora' : 'Ver por dentro'}</button>{/if}
    <button class="bt solto so" aria-label="Fechar" onclick={onfecha}><Icone nome="x" /></button>
  </header>

  {#if !t.falta}
    <div class="faces" role="group" aria-label="Faces. Tocar muda de sem alteração para cárie e restaurado">
      {#each FACES as f (f)}
        {const v = $derived(t.f?.[f])}
        <button class={v} disabled={!a.podeMarcar} aria-label="Face {faceNome(f, n)}: {v ? DIZ[v] : 'sem alteração'}" onclick={() => onface(f)} onpointerenter={() => onespiaface(f)} onpointerleave={() => onespiaface(null)} onfocus={() => onespiaface(f)} onblur={() => onespiaface(null)}
          ><b>{alta(faceNome(f, n))}</b><small>{v ? DIZ[v] : 'sã'}</small></button
        >
      {/each}
    </div>
  {/if}
  <div class="marcas" role="group" aria-label="O dente inteiro">
    {#each marcas as q (q)}<button aria-pressed={Boolean(t[q])} disabled={!a.podeMarcar} onclick={() => marca(q)}>{#if t[q]}<Icone nome="certo" />{/if}{alta(DIZ[q]!)}</button>{/each}
  </div>

  {#if lista.length}
    <h3>Caminhos</h3>
    <div class="caminhos" role="group" aria-label="Caminhos. Parar em cima mostra no dente">
      {#each lista as c, i (c.k)}
        {const T = $derived(TRAT[c.k])}
        {const p = $derived(preco({ k: c.k, ...(passo?.k === c.k && passo.procedimento_id && { procedimento_id: passo.procedimento_id }) }, a.tabela).total)}
        {const on = $derived(passo?.k === c.k)}
        <button
          class={['caminho sobe', { on, ve: preve === c.k }]}
          style:--i={i}
          aria-pressed={on}
          disabled={!a.podeMarcar}
          onclick={() => a.escolhe(n, c.k)}
          onpointerenter={(e) => e.pointerType === 'mouse' && onpreve(c.k)}
          onpointerleave={() => onpreve(null)}
          onfocus={() => onpreve(c.k)}
          onblur={() => onpreve(null)}
        >
          <i>{#if on}<Icone nome="certo" />{/if}</i>
          <span class="cresce">
            <span class="linha larga"><b>{T.nome}</b><b class="val">{c.k === 'espera' ? 'Sem custo' : p === null ? (a.vePreco ? 'Sem preço' : '') : reais(p)}</b></span>
            <small>{c.porque} {T.dura}.</small>
            {#if 'certeza' in c && c.certeza && !on}<small class="sug"><Gota t={14} />Sugestão, certeza {c.certeza}</small>{/if}
          </span>
        </button>
      {/each}
    </div>
  {/if}
  {#if passo && passo.k !== 'espera'}
    <div class="visita sobe"><span class="rotulo">Começa na</span><Passo nome="Visita em que começa" texto={nomeVisita(passo.visita ?? 1).toLowerCase()} menos={a.podeMarcar && (passo.visita ?? 1) > 1} mais={a.podeMarcar && (passo.visita ?? 1) < 24} onmenos={() => a.muda(n, { visita: (passo.visita ?? 1) - 1 })} onmais={() => a.muda(n, { visita: (passo.visita ?? 1) + 1 })} /></div>
  {/if}
  {#if !t.falta && a.podeMarcar && !lista.some((c) => c.k === 'extr')}<button class="bt link" onclick={() => a.escolhe(n, 'extr')}>Precisa tirar este dente</button>{/if}
  <label class="campo"><span>Nota</span><input class="entrada" maxlength="500" placeholder="Extraído em 2023, por exemplo" readonly={!a.podeMarcar} bind:value={nota} onchange={() => a.marca(n, { ...t, nota })} /></label>
</div>

<style>
  .dente {
    display: grid;
    gap: 12px;
    max-height: max(400px, calc(100dvh - 440px));
    padding: 16px 18px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra-alta);
    outline: none;
    transform-origin: 0 var(--oy, 40%);
    animation: abre 460ms var(--curva);
  }
  @keyframes abre {
    from {
      opacity: 0;
      border-radius: 50% var(--r-p) 50% 50%;
      background: var(--ambar);
      transform: scale(0.16);
    }
    45% {
      opacity: 1;
    }
  }
  header {
    align-items: flex-start;
    gap: 6px;
  }
  header .bt:not(.so) {
    padding-inline: 12px;
    font-size: 13px;
  }
  h2 {
    font-size: 15px;
  }
  h2 span {
    font-size: 19px;
  }
  .ligado {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  /* Cada face tem a largura da própria palavra: Vestibular é a mais comprida. */
  .faces {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .faces button {
    display: grid;
    flex: 1 1 auto;
    align-content: center;
    min-height: 44px;
    padding: 4px 6px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    text-align: center;
    transition: border-color 180ms, background-color 180ms;
  }
  .faces button:hover:not(:disabled) {
    border-color: var(--ambar);
    box-shadow: 0 0 0 1px var(--ambar);
  }
  .faces b {
    font-size: 12px;
    font-weight: 600;
  }
  .faces small {
    font-size: 11px;
    color: var(--tinta-3);
  }
  .faces .carie {
    border-color: var(--critico);
    background: var(--critico-suave);
  }
  .faces .carie * {
    color: var(--critico);
  }
  .faces .rest {
    border-color: var(--tinta-2);
    background: var(--nevoa);
  }
  .marcas {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .marcas button {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-height: 36px;
    padding: 0 12px;
    border: 1px solid var(--linha-forte);
    border-radius: 999px;
    font-size: 13px;
    font-weight: 600;
  }
  .marcas button::after {
    content: '';
    position: absolute;
    inset: -5px -3px;
  }
  .marcas [aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .caminhos {
    display: grid;
    gap: 8px;
  }
  .caminho {
    display: flex;
    gap: 10px;
    padding: 11px 13px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    transition: border-color 180ms, transform 220ms var(--curva), background-color 180ms;
  }
  .caminho:hover:not(:disabled) {
    transform: translateY(-2px);
  }
  .ve {
    border-color: var(--ambar);
    box-shadow: 0 0 0 1px var(--ambar);
  }
  .on {
    border-color: var(--cor);
    background: var(--suave);
  }
  .caminho i {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    flex: none;
    border: 1.5px solid var(--fio-3, #9b9da1);
    border-radius: 50%;
    color: var(--papel);
  }
  .on i {
    border-color: var(--cor);
    background: var(--cor);
  }
  .caminho b {
    font-size: 13.5px;
    font-weight: 600;
  }
  .val {
    white-space: nowrap;
  }
  .caminho small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .caminho .sug {
    display: flex;
    align-items: center;
    gap: 5px;
    margin-top: 4px;
    color: var(--sobre-suave, #7a4100);
    font-weight: 600;
  }
  .visita {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    gap: 12px;
  }
  .link {
    justify-self: start;
    margin-left: -10px;
  }
  @media (max-width: 900px) {
    .dente {
      max-height: none;
    }
  }
</style>
