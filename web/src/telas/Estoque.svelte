<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { COBRE, emOrdem, emTexto, manchete, quanto, vale } from '../estoque/conta';
  import PopCadastro from '../estoque/PopCadastro.svelte';
  import PopItem from '../estoque/PopItem.svelte';
  import type { ItemEstoque, TipoMovimento } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { MESES, diaFalado, somaDias } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Passo from '../pecas/Passo.svelte';

  /** Quando cada coisa acaba, numa régua só. Quem não alcança a linha da entrega vai faltar. */
  let v = $state.raw<ItemEstoque[] | null>(null);
  let erro = $state('');
  let texto = $state('');
  let mexido = $state<Record<Id, number>>({});
  function achou(e: KeyboardEvent): void {
    if (e.key !== 'Enter' || !vista[0]) return;
    // Sem isto, o mesmo Enter cai no formulário que acabou de abrir e lança um uso.
    e.preventDefault();
    pop = { q: 'item', id: vista[0].id, de: origemDe(e.target as Element) };
  }
  type Aberto = { q: 'item'; id: Id; tipo?: TipoMovimento; n?: number | undefined; de: Origem } | { q: 'cadastro'; id?: Id; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  let lado = $state<HTMLElement>();
  const cuida = $derived(sessao.pode('GerenciarEquipe'));
  async function busca(): Promise<void> {
    try {
      v = (await le<{ itens: ItemEstoque[] }>('/estoque')).itens;
      erro = '';
      const q = rota.parametros.get('item');
      if (q) {
        rota.vai('/estoque', true);
        if (v.some((i) => i.id === q)) pop = { q: 'item', id: q, de: origemDe(null) };
      }
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['estoque'], () => void busca());
  });
  // O pedido veio em palavras: o item abre com o número já posto.
  $effect(() => {
    const e = pedidos.estoque;
    if (!e || !v) return;
    untrack(() => {
      pedidos.estoque = null;
      pop = { q: 'item', id: e.id, n: e.n, de: origemDe(null) };
    });
  });
  const vivos = $derived(emOrdem((v ?? []).filter((i) => i.ativo)));
  type Parte = 'tudo' | 'falta' | 'vence' | 'parado';
  let parte = $state<Parte>('tudo');
  const CABE: Record<Parte, (i: ItemEstoque) => boolean> = { tudo: () => true, falta: (i) => i.pedir, vence: (i) => i.vencido > 0 || i.vence_antes.length > 0, parado: (i) => i.saldo > 0 && !i.acaba_em };
  const conta = (p: Parte): number => vivos.filter(CABE[p]).length;
  const PARTES = $derived([
    { v: 'tudo' as const, t: 'Tudo', n: vivos.length }, { v: 'falta' as const, t: 'Vai faltar', n: conta('falta') }, { v: 'vence' as const, t: 'Validade', n: conta('vence') },
    ...(conta('parado') ? [{ v: 'parado' as const, t: 'Parado', n: conta('parado') }] : []),
  ]);
  const vista = $derived(vivos.filter((i) => CABE[parte](i) && semAcento(i.nome).includes(semAcento(texto.trim()))));
  /** A régua vai até onde os itens vão, com um teto para o que nunca acaba não esmagar o resto. */
  const JANELA = $derived(Math.min(90, Math.max(35, ...vivos.map((i) => i.falta_dias ?? 0)) + 3));
  const semanas = $derived(Array.from({ length: Math.floor(JANELA / 7) + 1 }, (_, i) => i * 7).filter((_, i, t) => t.length < 6 || i % 2 === 0));
  const entrega = $derived([...vivos.map((i) => i.entrega_dias)].sort((a, b) => a - b)[Math.floor(vivos.length / 2)] ?? 7);
  const dia = (d: string): string => `${Number(d.slice(8))} ${MESES[Number(d.slice(5, 7)) - 1]!.slice(0, 3)}`;
  const vencidos = $derived(vivos.filter((i) => i.vencido));
  const pedido = $derived(vivos.filter((i) => vale(i) && (mexido[i.id] ?? quanto(i)) >= 0 && quanto(i) > 0).map((i) => ({ i, n: mexido[i.id] ?? quanto(i) })));
  async function copia(): Promise<void> {
    try {
      await navigator.clipboard.writeText(emTexto(sessao.eu!.clinica.nome, pedido));
      avisos.mostra('Pedido copiado. É só colar na mensagem ao fornecedor.');
    } catch {
      avisos.ruim('O navegador não deixou copiar.');
    }
  }
  const troca = (n: ItemEstoque): void => void (v = v!.some((i) => i.id === n.id) ? v!.map((i) => (i.id === n.id ? n : i)) : [...v!, n]);
  const item = (id: Id | undefined): ItemEstoque | null => v?.find((i) => i.id === id) ?? null;
</script>

<h1 class="so-leitor">Estoque</h1>
<Faixa>
  {#if vivos.length}
    <Abas naFaixa nome="O que ver" opcoes={PARTES} valor={parte} onmuda={(p) => (parte = p)} />
    <span class="cresce"></span>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="acha" onkeydown={achou}><Acha nome="Achar item" dica="Achar item" bind:valor={texto} /></div>
  {:else}<span class="cresce"></span>{/if}
  {#if cuida && v}<button class={['bt', { tinta: !vivos.length }]} onclick={(e) => (pop = { q: 'cadastro', de: origemDe(e) })}>Item novo</button>{/if}
</Faixa>

<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if v && !vivos.length}
    {#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="estoque" titulo="O que falta avisa antes de faltar" texto={cuida ? 'Comece pelos três itens que mais fazem falta. Em um mês a conta de quando acaba já é sua.' : 'A gerência cria os itens. Depois é só lançar o que usar.'} botao={cuida ? 'Criar o primeiro item' : undefined} onfaz={(e) => (pop = { q: 'cadastro', de: origemDe(e) })} />{/await}
  {:else if vivos.length}
    <div class="duas" style:--j={JANELA} style:--e={entrega}>
      <div class="lista">
        <header><h2>{manchete(vivos)}</h2><p class="apoio">Conta feita pelo uso dos últimos 30 dias.</p>{#if pedido.length}<button class="bt atalho" onclick={() => lado?.scrollIntoView({ block: 'start', behavior: prefersReducedMotion.current ? 'auto' : 'smooth' })}>Pedido pronto, {plural(pedido.length, 'item', 'itens')}<Icone nome="baixo" /></button>{/if}</header>
        {#if vista.length}
          <Tabela nome="Itens do estoque" vez={vista}>
            {#snippet alto()}<th>Item</th><th class="num">Tem</th><th class="tempo"><span class="so-leitor">Até quando dura</span><span class="dias" aria-hidden="true">{#each semanas as s (s)}{#if s}<span style:--x={s}>{dia(somaDias(sessao.hoje, s))}</span>{/if}{/each}</span></th><th class="num">Acaba</th><th class="acao"><span class="so-leitor">Ação</span></th>{/snippet}
            {#snippet linhas()}
              {#each vista as i, k (i.id)}
                <tr data-id={i.id} class="toca" style:--i={Math.min(k, 10)} onclick={naLinha((e) => (pop = { q: 'item', id: i.id, de: origemDe(e.target as Element) }))}>
                  <td class="um"><button class="nome" onclick={(e) => (pop = { q: 'item', id: i.id, de: origemDe(e) })}>{i.nome}</button></td>
                  <td class="num tem tres"><b>{i.saldo}</b> {i.saldo === 1 ? i.unidade : i.unidades}</td>
                  <td class="tempo"><span class="trilha"><i class={['agua', { pouco: i.pedir }]} style:--d={Math.min(JANELA, i.falta_dias ?? (i.saldo ? JANELA : 0))}></i>
                    {#each i.vence_antes as l (l.lote_id)}{const d = $derived((Date.parse(l.vence_em) - Date.parse(sessao.hoje)) / 86_400_000)}{#if d <= JANELA}<i class="vence" style:--x={Math.max(0, d)}></i>{/if}{/each}</span></td>
                  <td class="num dois"><b class={{ alerta: i.pedir }}>{i.acaba_em ? dia(i.acaba_em) : i.saldo ? 'parado' : 'acabou'}</b>
                    {#if i.vencido}<small class="ruim">{plural(i.vencido, 'vencido', 'vencidos')}</small>{:else if i.pedir && i.falta_dias !== null}<small class="alerta">{i.falta_dias < 1 ? 'acaba hoje' : `${i.falta_dias === 1 ? 'falta' : 'faltam'} ${plural(i.falta_dias, 'dia', 'dias')}`}</small>{:else if i.vence_antes.length}<small class="alerta">{i.vence_antes.reduce((s, l) => s + l.quantidade, 0)} {i.vence_antes.reduce((s, l) => s + l.quantidade, 0) === 1 ? 'vai' : 'vão'} vencer</small>{:else if !i.acaba_em && i.saldo}<small>sem uso no mês</small>{/if}</td>
                  <td class="acao quatro">{#if i.saldo}<button class="bt" aria-label="Usar {i.nome}" onclick={(e) => (pop = { q: 'item', id: i.id, tipo: 'uso', de: origemDe(e) })}>Usar</button>{:else}<button class="bt" aria-label="Dar entrada em {i.nome}" onclick={(e) => (pop = { q: 'item', id: i.id, tipo: 'entrada', de: origemDe(e) })}>Entrada</button>{/if}</td>
                </tr>
              {/each}
            {/snippet}
          </Tabela>
          <p class="legenda miudo"><span><i></i>Pedindo hoje, chega {diaFalado(somaDias(sessao.hoje, entrega), sessao.hoje)}. O que acaba antes dessa linha vai faltar.</span>{#if conta('vence')}<span><i class="v"></i>Um lote vence antes de ser usado.</span>{/if}</p>
        {:else}<div class="nada"><p>{texto ? 'Nenhum item com esse nome aqui.' : parte === 'falta' ? 'Nada acaba antes da entrega.' : 'Nenhum lote vence antes de ser usado.'}</p><button class="bt" onclick={() => { texto = ''; parte = 'tudo'; }}>Ver todos os itens</button></div>{/if}
      </div>
      <aside bind:this={lado}>
        {#each vencidos as i (i.id)}
          <section class="vencido"><div class="cresce"><h2>{i.nome}: {i.vencido} {i.vencido === 1 ? 'venceu' : 'venceram'}</h2><p>Tire da prateleira antes que alguém use.</p><button class="bt" onclick={(e) => (pop = { q: 'item', id: i.id, tipo: 'perda', de: origemDe(e) })}>Registrar a perda</button></div></section>
        {/each}
        {#if pedido.length}
          <section class="bandeja" aria-label="Pedido pronto">
            <header><h2 class="cresce">Pedido pronto</h2><span>para {COBRE} dias</span></header>
            <div class="miolo">
              <ul>{#each pedido as { i, n } (i.id)}<li class={{ zero: !n }}><span class="cresce"><b class="corta">{i.nome}</b><small>{i.unidades}</small></span><Passo nome={i.nome} texto={String(n)} menos={n > 0} onmenos={() => (mexido[i.id] = Math.max(0, n - i.passo))} onmais={() => (mexido[i.id] = n + i.passo)} /></li>{/each}</ul>
              <button class="bt tinta todo" disabled={!pedido.some((x) => x.n)} onclick={copia}>Copiar o pedido</button>
            </div>
          </section>
        {:else}<section class="bandeja"><header><h2>Nada para pedir</h2></header><p class="miolo apoio">O que há dura mais de duas entregas.</p></section>{/if}
      </aside>
    </div>
  {:else if !erro}<Osso n={9} />{/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'item' && item(x.id)}<PopItem item={item(x.id)!} tipo={x.tipo} quantos={x.n} de={x.de} onfecha={() => void (pop === x && (pop = null))} onmudou={troca} onajusta={cuida ? () => (pop = { q: 'cadastro', id: x.id, de: x.de }) : undefined} />
    {:else if x.q === 'cadastro'}<PopCadastro item={item(x.id)} de={x.de} onfecha={() => void (pop === x && (pop = null))} onmudou={(n, novo) => { troca(n); if (novo) pop = { q: 'item', id: n.id, tipo: 'entrada', de: x.de }; }} />{/if}
  {/key}
{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 16px;
    align-items: start;
  }
  .lista {
    min-width: 0;
  }
  .atalho {
    display: none;
  }
  .lista header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0 16px;
    margin-bottom: 10px;
  }
  .lista h2 {
    font-size: 16px;
  }
  .dias {
    position: relative;
    display: block;
    height: 16px;
    font-weight: 500;
    line-height: 16px;
  }
  .dias span {
    position: absolute;
    left: calc(var(--x) / var(--j) * 100%);
    transform: translateX(-50%);
  }
  .dias span:first-child {
    transform: none;
  }
  .tempo {
    position: relative;
    width: 60%;
  }
  td.um.um {
    width: 22%;
    min-width: 148px;
  }
  /* A linha da entrega corta todas as linhas da tabela, sem falha entre elas. */
  td.tempo::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: -1px;
    left: calc(12px + (100% - 24px) * var(--e) / var(--j));
    border-left: 2px dashed color-mix(in srgb, var(--tinta) 70%, var(--papel));
    pointer-events: none;
  }
  .trilha {
    position: relative;
    display: block;
    height: 14px;
    border-radius: 3px var(--r-p) var(--r-p) 3px;
    background: var(--nevoa);
  }
  tr:hover .trilha {
    background: var(--linha);
  }
  .agua {
    position: absolute;
    inset: 0 auto 0 0;
    width: calc(var(--d) / var(--j) * 100%);
    min-width: 4px;
    border-radius: 3px 6px 6px 3px;
    background: color-mix(in srgb, var(--cor) 34%, var(--papel));
    transform-origin: left;
    animation: enche 700ms var(--curva) backwards;
    animation-delay: calc(var(--i) * 35ms);
    transition: width 600ms var(--curva);
  }
  .agua.pouco {
    background: var(--atencao);
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  .vence {
    position: absolute;
    top: -4px;
    bottom: -4px;
    left: calc(var(--x) / var(--j) * 100%);
    width: 3px;
    border-radius: 2px;
    background: var(--atencao);
    box-shadow: 0 0 0 1.5px var(--papel);
  }
  .tem {
    color: var(--tinta-2);
  }
  td.tem.num {
    font-weight: 400;
  }
  b {
    font-weight: 600;
  }
  .tem b {
    color: var(--tinta);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
    line-height: 1.25;
  }
  .alerta {
    color: var(--atencao);
  }
  .ruim {
    color: var(--critico);
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 18px;
    margin-top: 10px;
  }
  .legenda span {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .legenda i {
    height: 16px;
    border-left: 2px dashed var(--tinta);
  }
  .legenda .v {
    border: 0;
    width: 3px;
    border-radius: 2px;
    background: var(--atencao);
  }
  .nada {
    display: grid;
    justify-items: start;
    gap: 12px;
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
  aside {
    display: grid;
    gap: 14px;
  }
  aside h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  aside li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 0;
    border-bottom: 1px solid var(--linha);
    transition: opacity 200ms;
  }
  aside li b {
    display: block;
  }
  aside li.zero {
    opacity: 0.6;
  }
  aside ul {
    margin: -8px 0 14px;
  }
  .vencido {
    display: flex;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r-g);
    background: var(--critico-suave);
    color: var(--critico);
  }
  .vencido h2 {
    color: var(--critico);
  }
  .vencido p {
    margin: 2px 0 10px;
    color: var(--tinta);
    font-size: 13px;
  }
  @media (max-width: 1300px) {
    .dias span:nth-child(2n) {
      display: none;
    }
  }
  @media (max-width: 1180px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
    .atalho {
      display: inline-flex;
      margin-top: 8px;
    }
    aside {
      scroll-margin-top: 120px;
    }
  }
  @media (max-width: 760px) {
    td.tempo {
      display: block;
      grid-column: 1 / -1;
      width: auto;
      margin: 8px 0 2px 14px;
    }
    td.tempo::after {
      top: -5px;
      bottom: -5px;
      left: calc(100% * var(--e) / var(--j));
    }
    td.um.um {
      min-width: 0;
      width: auto;
    }
    td.tem.num {
      text-align: left;
    }
  }
</style>
