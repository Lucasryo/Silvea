<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { emOrdem, emTexto, manchete, quanto, vale } from '../estoque/conta';
  import PopCadastro from '../estoque/PopCadastro.svelte';
  import PopItem from '../estoque/PopItem.svelte';
  import type { ItemEstoque, TipoMovimento } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { MESES, diaFalado, somaDias } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** Quando cada coisa acaba, numa régua só. Quem não alcança a linha da entrega vai faltar. */
  let v = $state.raw<ItemEstoque[] | null>(null);
  let erro = $state('');
  let texto = $state('');
  let mexido = $state<Record<Id, number>>({});
  type Aberto = { q: 'item'; id: Id; tipo?: TipoMovimento; de: Origem } | { q: 'cadastro'; id?: Id; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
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
  const vivos = $derived(emOrdem((v ?? []).filter((i) => i.ativo)));
  const vista = $derived(texto.trim() ? vivos.filter((i) => semAcento(i.nome).includes(semAcento(texto.trim()))) : vivos);
  /** A régua vai até onde os itens vão, com um teto para o que nunca acaba não esmagar o resto. */
  const JANELA = $derived(Math.min(90, Math.max(35, ...vivos.map((i) => i.falta_dias ?? 0)) + 3));
  const semanas = $derived(Array.from({ length: Math.floor(JANELA / 7) + 1 }, (_, i) => i * 7).filter((_, i, t) => t.length < 9 || i % 2 === 0));
  const entrega = $derived([...vivos.map((i) => i.entrega_dias)].sort((a, b) => a - b)[Math.floor(vivos.length / 2)] ?? 7);
  const dia = (d: string): string => `${Number(d.slice(8))} ${MESES[Number(d.slice(5, 7)) - 1]!.slice(0, 3)}`;
  const vaoVencer = $derived(vivos.filter((i) => i.vence_antes.length).length);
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

<div class="pagina">
  <header class="linha larga quebra">
    <div class="cresce"><h1>{v ? manchete(vivos) : 'Estoque'}</h1>
      {#if vivos.length}<p class="apoio">Conta feita pelo uso dos últimos 30 dias.{vaoVencer ? ` ${plural(vaoVencer, 'item tem', 'itens têm')} lote que vence antes do uso.` : ''}</p>{/if}</div>
    {#if cuida && v}<button class="bt" onclick={(e) => (pop = { q: 'cadastro', de: origemDe(e) })}><Icone nome="mais" t={18} />Item novo</button>{/if}
  </header>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if v && !vivos.length}
    <Vazio titulo="Nenhum item ainda" texto={cuida ? 'Comece pelos três que mais fazem falta. Em um mês a conta de quando acaba já é sua.' : 'A gerência cria os itens. Depois é só lançar o que usar.'}>{#if cuida}<button class="bt tinta" onclick={(e) => (pop = { q: 'cadastro', de: origemDe(e) })}>Criar o primeiro item</button>{/if}</Vazio>
  {:else if vivos.length}
    <div class="duas">
      <section class="regua" style:--j={JANELA} style:--e={entrega}>
        <div class="cab">
          <label class="acha"><Icone nome="busca" t={18} /><input type="search" placeholder="Achar item" aria-label="Achar item" bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && vista[0]) pop = { q: 'item', id: vista[0].id, de: origemDe(e) }; }} /></label>
          <div class="dias" aria-hidden="true">{#each semanas as s (s)}<span style:--x={s}>{s ? dia(somaDias(sessao.hoje, s)) : 'hoje'}</span>{/each}</div>
        </div>
        <ul>
          {#each vista as i, k (i.id)}
            <li class="sobe" style:--i={Math.min(k, 10)} animate:flip={{ duration: 320 }}>
              <button onclick={(e) => (pop = { q: 'item', id: i.id, de: origemDe(e) })}>
                <span class="nome"><b>{i.nome}</b><small>{plural(i.saldo, i.unidade, i.unidades)}</small></span>
                <span class="trilha"><i class={['agua', { pouco: i.pedir }]} style:--d={Math.min(JANELA, i.falta_dias ?? (i.saldo ? JANELA : 0))}></i>
                  {#each i.vence_antes as l (l.lote_id)}{const d = $derived((Date.parse(l.vence_em) - Date.parse(sessao.hoje)) / 86_400_000)}{#if d <= JANELA}<i class="vence" style:--x={Math.max(0, d)}></i>{/if}{/each}</span>
                <span class="fim"><b class={{ alerta: i.pedir }}>{i.acaba_em ? dia(i.acaba_em) : i.saldo ? 'parado' : 'acabou'}</b>
                  {#if i.pedir && i.falta_dias !== null}<small class="alerta">{i.falta_dias < 1 ? 'acaba hoje' : `faltam ${plural(i.falta_dias, 'dia', 'dias')}`}</small>{:else if i.vencido}<small class="ruim">{plural(i.vencido, 'vencido', 'vencidos')}</small>{:else if i.vence_antes.length}<small class="alerta">{i.vence_antes.reduce((s, l) => s + l.quantidade, 0)} vão vencer</small>{:else if !i.acaba_em && i.saldo}<small>sem uso no mês</small>{/if}</span>
              </button>
            </li>
          {:else}<li class="apoio nada">Nenhum item com esse nome.</li>{/each}
        </ul>
        <p class="legenda"><i></i>Pedindo hoje, chega {diaFalado(somaDias(sessao.hoje, entrega), sessao.hoje)}. O que acaba antes dessa linha vai faltar.</p>
      </section>
      <aside>
        {#each vencidos as i (i.id)}
          <section class="vencido cartao"><h2>{i.nome}: {i.vencido} {i.vencido === 1 ? 'venceu' : 'venceram'}</h2><p>Tire da prateleira antes que alguém use.</p><button class="bt tinta todo" onclick={(e) => (pop = { q: 'item', id: i.id, tipo: 'perda', de: origemDe(e) })}>Registrar a perda</button></section>
        {/each}
        {#if pedido.length}
          <section class="cartao carta vivo">
            <div class="linha larga"><h2>Pedido pronto</h2><small>para 45 dias</small></div>
            <ul>{#each pedido as { i, n } (i.id)}<li class={{ zero: !n }}><span class="cresce"><b>{i.nome}</b><small>{i.unidades}</small></span><Passo nome={i.nome} texto={String(n)} menos={n > 0} onmenos={() => (mexido[i.id] = Math.max(0, n - i.passo))} onmais={() => (mexido[i.id] = n + i.passo)} /></li>{/each}</ul>
            <button class="bt tinta todo" disabled={!pedido.some((x) => x.n)} onclick={copia}><Icone nome="copia" t={18} />Copiar o pedido</button>
          </section>
        {:else}<section class="cartao"><h2>Nada para pedir</h2><p class="apoio">O que há dura mais de duas entregas.</p></section>{/if}
      </aside>
    </div>
  {/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'item' && item(x.id)}<PopItem item={item(x.id)!} tipo={x.tipo} de={x.de} onfecha={() => void (pop === x && (pop = null))} onmudou={troca} onajusta={cuida ? () => (pop = { q: 'cadastro', id: x.id, de: x.de }) : undefined} />
    {:else if x.q === 'cadastro'}<PopCadastro item={item(x.id)} de={x.de} onfecha={() => void (pop === x && (pop = null))} onmudou={(n, novo) => { troca(n); if (novo) pop = { q: 'item', id: n.id, tipo: 'entrada', de: x.de }; }} />{/if}
  {/key}
{/if}

<style>
  header {
    align-items: flex-start;
    margin-bottom: 26px;
  }
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 296px;
    gap: 44px;
    align-items: start;
  }
  .regua {
    position: relative;
    container-type: inline-size;
    --nome: 190px;
    --fim: 104px;
  }
  .cab {
    display: grid;
    grid-template-columns: var(--nome) 1fr var(--fim);
    align-items: end;
    padding-bottom: 6px;
  }
  .acha {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-right: 16px;
    color: var(--tinta-2);
  }
  .acha input {
    width: 100%;
    height: var(--alvo);
    border: 0;
    outline-offset: 2px;
    background: none;
    color: var(--tinta);
  }
  .dias {
    position: relative;
    height: 24px;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .dias span {
    position: absolute;
    left: calc(var(--x) / var(--j) * 100%);
    white-space: nowrap;
    transform: translateX(-50%);
  }
  .dias span:first-child {
    transform: none;
  }
  .regua > ul::after,
  .legenda i {
    content: '';
    border-left: 2px dashed var(--tinta);
  }
  .regua > ul {
    position: relative;
  }
  .regua > ul::after {
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc(var(--nome) + (100% - var(--nome) - var(--fim)) * var(--e) / var(--j));
    pointer-events: none;
  }
  .regua li {
    border-top: 1px solid var(--linha);
    background: #fff;
  }
  .regua li:last-child {
    border-bottom: 1px solid var(--linha);
  }
  .regua li button {
    display: grid;
    grid-template-columns: var(--nome) 1fr var(--fim);
    align-items: center;
    width: 100%;
    min-height: 52px;
    text-align: left;
  }
  .nome {
    padding-right: 16px;
  }
  .regua li button:hover {
    background: var(--nevoa);
    box-shadow: -10px 0 0 var(--nevoa), 10px 0 0 var(--nevoa);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .alerta {
    color: var(--atencao);
  }
  .ruim {
    color: var(--critico);
  }
  .fim {
    text-align: right;
  }
  .trilha {
    position: relative;
    height: 16px;
    border-radius: 3px var(--r-p) var(--r-p) 3px;
    background: var(--nevoa);
  }
  .agua {
    position: absolute;
    inset: 0 auto 0 0;
    width: calc(var(--d) / var(--j) * 100%);
    min-width: 4px;
    border-radius: 3px var(--r-p) var(--r-p) 3px;
    background: color-mix(in srgb, var(--cor) 32%, #fff);
    transform-origin: left;
    animation: enche 800ms var(--curva) backwards;
    animation-delay: calc(var(--i) * 45ms);
    transition: width 600ms var(--curva);
  }
  .agua.pouco {
    background: var(--ambar);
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
  }
  .legenda {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 14px;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .legenda i {
    height: 20px;
  }
  .nada {
    padding: 20px 0;
  }
  aside {
    display: grid;
    gap: 16px;
  }
  aside section {
    padding: 18px;
  }
  aside h2 {
    font-size: 15px;
  }
  aside li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    border-bottom: 1px solid var(--linha);
    transition: opacity 200ms;
  }
  aside li.zero {
    opacity: 0.6;
  }
  aside ul {
    margin: 8px 0 16px;
  }
  .vencido {
    display: grid;
    gap: 8px;
    border-color: transparent;
    background: var(--critico-suave);
  }
  @media (max-width: 1180px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
      gap: 28px;
    }
  }
  @container (max-width: 560px) {
    .cab {
      grid-template-columns: 1fr;
    }
    .dias {
      display: none;
    }
    .regua > ul::after {
      display: none;
    }
    .trilha::after {
      content: '';
      position: absolute;
      top: -5px;
      bottom: -5px;
      left: calc(100% * var(--e) / var(--j));
      border-left: 2px dashed var(--tinta);
    }
    .regua li button {
      grid-template-columns: 1fr auto;
      gap: 8px 12px;
      padding: 10px 0 14px;
    }
    .trilha {
      grid-area: 2 / 1 / 3 / 3;
      height: 12px;
    }
  }
</style>
