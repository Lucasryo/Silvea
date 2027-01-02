<script lang="ts">
  import { naFala, pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte } from '../dinheiro/fonte.svelte';
  import { mesDe, mesFalado } from '../dinheiro/mes';
  import type { Mes } from '../dinheiro/tipos';
  import { ehErro, le, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { guardaNoAparelho, pega, tamanho } from '../nucleo/envio';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista } from '../nucleo/texto';
  import { quemFechou, type CaixaDoMes } from '../caixa/mes';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { semRepasse } from '../repasses/sozinho';
  import { acertos, maiores, quantas, type Pasta } from './regra';

  /** A pasta aberta: cada folha que vai dentro, com o tamanho dela, e o que ainda dá para acertar antes de mandar. */
  const c: { mes: Mes; pronta: Pasta | null; de: Origem; onfecha: () => void } = $props();
  let mes = $state(untrack(() => c.mes));
  const f = new Fonte(() => le<Pasta>(`/contador?mes=${mes}`));
  untrack(() => (f.dado = c.pronta));
  onMount(() => void f.busca());
  const p = $derived(f.dado);
  const muda = $derived(p?.mes !== mes);
  let so = $state(false);
  onMount(() => void semRepasse().then((x) => (so = x)));
  const falta = $derived(p ? acertos(p, so) : []);
  let por = $state<'formas' | 'categorias' | 'documentos'>('formas');
  const separa = $derived([{ v: 'formas', t: 'Por forma' }, { v: 'categorias', t: 'Por categoria' }, ...(p?.documentos?.length ? [{ v: 'documentos', t: 'CPF e CNPJ' }] : [])] as { v: typeof por; t: string }[]);
  const lados = $derived(p ? (['entrou', 'saiu'] as const).map((l) => ({ l, v: maiores((p[por]?.length ? p[por] : p.formas) ?? [], l), todo: p[l] })).filter((x) => x.v.length) : []);
  const cheias = $derived(p?.arquivos.filter((a) => a.linhas) ?? []);
  const vazias = $derived(lista(p?.arquivos.filter((a) => !a.linhas).map((a) => a.nome.toLowerCase()) ?? []));
  let cheio = $state('');
  let fechando = $state.raw<Origem | null>(null);
  let saiu = $state.raw<{ nome: string; t: number } | null>(null);
  function troca(m: Mes): void {
    mes = m;
    saiu = null;
    cheio = '';
    void f.busca();
  }
  async function baixa(pin: string): Promise<void> {
    cheio = '';
    try {
      const { blob, nome } = await pega('/contador', { mes, pin });
      saiu = { nome: nome || `pasta-do-contador-${mes}.zip`, t: blob.size };
      guardaNoAparelho(blob, saiu.nome);
    } catch (e) {
      // Não é o PIN: é a vez. O recado fica calmo e diz que nada se perdeu.
      if (!ehErro(e, 'pasta_ocupada')) throw e;
      cheio = recado(e);
    }
  }
</script>

<Pop capa="papel" titulo="Pasta do contador" sub="O dinheiro do mês num arquivo só, para mandar a quem faz a contabilidade" tipo="centro" largura={840} de={c.de} onfecha={c.onfecha}>
  {#snippet children(fecha)}
    <div class="corpo">
      <section class={['pasta', { muda }]} aria-label="O que vai na pasta" aria-busy={muda}>
        <div class="aba"><EscolheMes {mes} max={mesDe(sessao.hoje)} onmuda={troca} /></div>
        <div class="dentro">
          {#if p}
            {#key p.mes}
              <div class="folha resumo">
                <header><b class="cresce">Resumo do mês</b><span class="tipo">PDF</span></header>
                <dl>
                  <div><dt>Entrou</dt><dd>{reais(p.entrou)}</dd></div>
                  <div><dt>Saiu</dt><dd>{reais(p.saiu)}</dd></div>
                  <div><dt>{p.sobra < 0 ? 'Faltou' : 'Sobrou'}</dt><dd class={{ falta: p.sobra < 0 }}>{reais(Math.abs(p.sobra))}</dd></div>
                </dl>
                {#if lados.length}
                  <Segmento nome="Separar por" opcoes={separa} valor={p[por]?.length ? por : 'formas'} onmuda={(v) => (por = v)} />
                  <div class="lados">
                    {#each lados as x (x.l)}
                      <div><h4>{x.l === 'entrou' ? 'O que entrou' : 'O que saiu'}</h4><ul class={x.l}>
                        {#each x.v as q, i (q.nome)}<li style:--p={q.valor / x.todo} style:--i={i}><span>{q.nome}</span><b>{reais(q.valor)}</b></li>{/each}
                      </ul></div>
                    {/each}
                  </div>
                {/if}
                {#if p.taxas || p.a_entrar || p.a_sair}<p class="miudo">{[p.taxas && `Taxas de cartão ${reais(p.taxas)}`, p.a_entrar && `falta entrar ${reais(p.a_entrar)}`, p.a_sair && `falta pagar ${reais(p.a_sair)}`].filter(Boolean).join(', ')}.</p>{/if}
              </div>
              {#each cheias as a, i (a.id)}
                <div class="folha linha" style:--i={i + 1}>
                  <span class="cresce"><b>{a.nome}</b><small>{a.diz}</small></span>
                  <span class="quanto">{quantas(a.id, a.linhas)}</span>
                  <span class="tipo">{a.id === 'notas' ? 'CSV e XML' : 'CSV'}</span>
                </div>
              {/each}
              {#if vazias}<p class="vazias">Sem nada neste mês, e por isso fora da pasta: {vazias}.</p>{/if}
            {/key}
          {:else if f.erro}<p class="erro" role="alert">{f.erro} <button class="bt link" onclick={f.busca}>Tentar de novo</button></p>
          {:else}<Osso n={6} alto={44} />{/if}
        </div>
        {#if saiu}<div class="frente"><span><Icone nome="certo" /></span><b>{saiu.nome}</b><small>{tamanho(saiu.t)}, na pasta de downloads deste aparelho</small></div>{/if}
      </section>

      <section class="antes" aria-label="Antes de mandar">
        <h3>{p && !falta.length ? 'Tudo certo neste mês' : 'Antes de mandar'}</h3>
        {#if p}
          {#if p.fechado}<p class="apoio">{quemFechou(p.fechado, sessao.fuso)}. A pasta é a daquela hora, e não muda mais.</p>{/if}
          {#if p.corre}<p class="aviso"><span>O mês ainda não acabou. O que mudar depois não vai na pasta que você baixar agora.</span></p>{/if}
          {#if falta.length}
            <ul class="falta">
              {#each falta as x, i (x.t)}
                <li style:--i={i}><span><b>{x.t}</b><small>{naFala(x.diz, 'dono')}</small></span><button class="bt" aria-label="{x.acao}: {x.t}" onclick={() => { fecha(); rota.vai(x.href); }}>{x.acao}</button></li>
              {/each}
            </ul>
            <p class="miudo">Nada disso impede de baixar. A lista vai no resumo, e o contador fica sabendo.</p>
          {:else if !p.corre && !p.fechado}<p class="apoio">Nenhuma conta sem confirmar, nenhuma nota recusada e nenhum repasse aberto.</p>{/if}
          {#if !p.corre && !p.fechado && !muda && sessao.pode('EditarFinanceiro')}<div class="fecha"><span>Com o mês fechado, o que o contador levou não muda mais.</span><button class="bt" onclick={(e) => (fechando = origemDe(e))}>Fechar {mesFalado(mes, sessao.hoje)}</button></div>{/if}
        {/if}
        <div class="baixar">
          {#if saiu}
            <p class="pronto surge" role="status"><b>Pasta de {mesFalado(mes, sessao.hoje)} baixada.</b> Tem nome e CPF de {pal.dono}: mande por um caminho seguro.</p>
            <button class="bt todo" onclick={() => (saiu = null)}>Baixar de novo</button>
          {:else}
            {#if cheio}<p class="aviso surge" role="status"><span><b>O PIN está certo.</b> {cheio}</span></p>{/if}
            <Pin acao={cheio ? 'Tentar de novo' : `Baixar a pasta de ${mesFalado(mes, sessao.hoje)}`} pronto={Boolean(p) && !muda} onassina={baixa} />
            <p class="miudo">O download fica no histórico com o seu nome.</p>
          {/if}
        </div>
      </section>
    </div>
  {/snippet}
</Pop>
{#if fechando && p}{const de = $derived(fechando)}{#await import('../caixa/PopMes.svelte') then { default: PopMes }}<PopMes d={{ ...p, fechado: null, reabertos: [] } as CaixaDoMes} {de} onfecha={() => (fechando = null)} onmudou={() => f.busca()} />{/await}{/if}

<style>
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .corpo {
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(0, 1fr);
    gap: 22px;
    align-items: start;
  }
  /* A pasta: a aba leva o mês, e as folhas entram nela uma a uma. */
  .pasta {
    position: relative;
  }
  .aba {
    display: inline-block;
    padding: 6px 6px 8px;
    border-radius: 12px 14px 0 0;
    background: color-mix(in srgb, var(--cor) 17%, var(--papel));
  }
  .aba > :global(*) {
    border-color: transparent;
    background: var(--papel);
  }
  .dentro {
    display: grid;
    gap: 6px;
    padding: 8px;
    border-radius: 0 var(--r-g) var(--r-g);
    background: color-mix(in srgb, var(--cor) 17%, var(--papel));
    transition: opacity 160ms;
  }
  .muda .dentro {
    opacity: 0.55;
  }
  .folha {
    border-radius: var(--r);
    background: var(--papel);
    box-shadow: var(--sombra-p);
    animation: entra 420ms var(--curva) calc(var(--i, 0) * 45ms) backwards;
  }
  @keyframes entra {
    from {
      opacity: 0;
      transform: translateY(-16px) rotate(-0.6deg);
    }
  }
  .resumo {
    display: grid;
    gap: 12px;
    padding: 11px 13px 12px;
  }
  .resumo header {
    display: flex;
    align-items: center;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  dt {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  dd {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.02em;
    white-space: nowrap;
  }
  dd.falta {
    color: var(--critico);
  }
  .lados {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px 18px;
  }
  h4 {
    margin: 0;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 500;
  }
  .lados li {
    position: relative;
    display: flex;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 0 8px;
    font-size: 12.5px;
  }
  .lados span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lados li::before,
  .lados li::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 3px;
    height: 3px;
    border-radius: 2px;
    background: var(--bandeja);
  }
  .lados li::after {
    background: var(--cor);
    transform: scaleX(var(--p));
    transform-origin: left;
    animation: cresce 420ms var(--curva) calc(var(--i) * 40ms) backwards;
  }
  .lados .saiu li::after {
    background: var(--tinta-3);
  }
  @keyframes cresce {
    from {
      transform: scaleX(0);
    }
  }
  .linha {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 72px;
    align-items: center;
    gap: 10px;
    min-height: 46px;
    padding: 5px 13px;
  }
  .vazias {
    padding: 4px 13px 6px;
    font-size: 12.5px;
  }
  .quanto {
    font-size: 13px;
    white-space: nowrap;
  }
  .tipo {
    color: var(--tinta-3);
    font-size: 11.5px;
    font-weight: 550;
    text-align: right;
    white-space: nowrap;
  }
  /* Baixou: a frente da pasta fecha por cima das folhas. */
  .frente {
    position: absolute;
    inset: 52px 0 0;
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 4px;
    padding: 20px;
    border-radius: 0 var(--r-g) var(--r-g);
    background: var(--cor);
    color: var(--sobre-cor);
    text-align: center;
    transform-origin: bottom;
    animation: fecha 460ms var(--curva);
  }
  .frente small {
    color: color-mix(in srgb, var(--papel) 86%, transparent);
  }
  .frente b {
    overflow-wrap: anywhere;
  }
  .frente span {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    margin-bottom: 8px;
    border-radius: 50%;
    background: var(--papel);
    color: var(--feito);
    animation: pula 480ms var(--curva) 260ms backwards;
  }
  @keyframes fecha {
    from {
      transform: perspective(900px) rotateX(-88deg);
    }
  }
  @keyframes pula {
    from {
      opacity: 0;
      transform: scale(0.3);
    }
  }
  .antes {
    display: grid;
    gap: 12px;
    padding-top: 8px;
  }
  .falta {
    border-block: 1px solid var(--linha);
  }
  .falta li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 0;
    animation: surge 260ms calc(120ms + var(--i) * 50ms) backwards;
  }
  .falta li + li {
    border-top: 1px solid var(--linha);
  }
  .falta .bt {
    flex: none;
  }
  .aviso {
    display: flex;
    gap: 9px;
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13px;
  }
  .aviso :global(svg) {
    margin-top: 1px;
    color: var(--atencao);
  }
  .baixar {
    display: grid;
    gap: 10px;
    padding-top: 4px;
  }
  .pronto {
    padding: 11px 13px;
    border-radius: var(--r);
    background: var(--feito-suave);
    font-size: 13px;
  }
  .fecha {
    display: grid;
    gap: 8px;
    padding: 10px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    font-size: 13px;
  }
  @media (max-width: 760px) {
    .corpo {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 440px) {
    dd {
      font-size: 15.5px;
    }
    .lados {
      grid-template-columns: minmax(0, 1fr);
    }
    .linha {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .linha .tipo {
      display: none;
    }
  }
</style>
