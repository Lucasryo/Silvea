<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import type { Centavos, Procedimento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Incluido, Plano } from './regra';

  /** Montar um plano vendo, ao lado do preço, quanto custaria na tabela para quem usar tudo. */
  interface Props { p: Plano | null; de: Origem; onfecha: () => void; onpronto: () => void }
  const { p, de, onfecha, onpronto }: Props = $props();
  // svelte-ignore state_referenced_locally
  const ini = p;
  const id = ini?.id ?? uuid7();
  let nome = $state(ini?.nome ?? '');
  let texto = $state(ini?.texto ?? '');
  let preco = $state<Centavos | null>(ini?.preco ?? null);
  let inclui = $state<Incluido[]>(ini ? ini.inclui.map((i) => ({ ...i })) : []);
  let desconto = $state(ini?.desconto ?? 0);
  let carencia = $state(ini?.carencia_dias ?? 0);
  let dependentes = $state(ini?.dependentes ?? 0);
  let tabela = $state.raw<Procedimento[]>([]);
  let erro = $state('');
  let indo = $state(false);
  onMount(() => void le<{ itens: Procedimento[] }>('/procedimentos').then((r) => (tabela = r.itens.filter((x) => x.ativo !== false)), (e) => (erro = recado(e))));
  const naTabela = $derived(inclui.reduce((t, i) => t + Math.round(((tabela.find((x) => x.id === i.procedimento_id)?.preco ?? 0) * (i.vezes ?? 0)) / (i.cada === 'ano' ? 12 : 1)), 0));
  const soltos = $derived(tabela.filter((x) => !inclui.some((i) => i.procedimento_id === x.id)));
  const vale = $derived(nome.trim().length > 1 && Boolean(preco) && (inclui.length > 0 || desconto > 0) && !indo);
  async function grava(fecha: () => void, ativo?: boolean): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('PUT', `/clube/planos/${id}`, { versao: ini?.versao, nome: nome.trim(), texto: texto.trim() || null, preco, carencia_dias: carencia, dependentes, desconto, ativo: ativo ?? ini?.ativo ?? true, inclui: inclui.map(({ procedimento_id, vezes, cada }) => ({ procedimento_id, vezes, cada })) });
      fecha();
      avisos.mostra(ativo === false ? `${nome} saiu da venda. Quem está dentro continua.` : `${nome} guardado`);
      onpronto();
    } catch (e) {
      erro = recado(e);
      indo = false;
    }
  }
</script>

{#snippet passo(rotulo: string, valor: string, menos: () => void, mais: () => void)}
  <div class="linha larga passo"><span>{rotulo}</span><span class="linha"><button type="button" class="bt so" aria-label="Menos, {rotulo}" onclick={menos}><Icone nome="menos" /></button><b aria-live="polite">{valor}</b><button type="button" class="bt so" aria-label="Mais, {rotulo}" onclick={mais}><Icone nome="mais" /></button></span></div>
{/snippet}

<Pop capa="preco" titulo={ini ? ini.nome : 'Novo plano'} sub={ini?.titulares ? 'Mudar aqui vale só para quem entrar depois.' : ''} tipo="centro" largura={440} {de} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); if (vale) void grava(fecha); }}>
      <label class="campo"><span>Nome</span><input class="entrada" data-foco maxlength="60" placeholder="Cuidado contínuo" bind:value={nome} /></label>
      <label class="campo"><span>Numa frase, o que ele é</span><input class="entrada" maxlength="500" placeholder={pal.ato === 'sessão' ? 'Quatro sessões por mês e uma avaliação.' : 'Uma consulta por mês e a avaliação do ano.'} bind:value={texto} /></label>
      <CampoReais rotulo="Preço por mês" valor={preco} onmuda={(v) => (preco = v)} />
      <section>
        <p class="rotulo">O que inclui</p>
        <ul>
          {#each inclui as i (i.procedimento_id)}
            <li class="sobe"><b class="cresce corta">{i.nome}</b>
              <button type="button" class="bt so" aria-label="Menos vezes, {i.nome}" disabled={i.vezes === 1} onclick={() => (i.vezes = i.vezes === null ? 12 : i.vezes - 1)}><Icone nome="menos" /></button>
              <button type="button" class="bt vezes" aria-label="{i.vezes ?? 'Sem limite'} {i.vezes === null ? '' : `por ${i.cada === 'mes' ? 'mês' : 'ano'}`}. Trocar o período" onclick={() => (i.cada = i.cada === 'mes' ? 'ano' : 'mes')}>{i.vezes === null ? 'Sem limite' : `${i.vezes} por ${i.cada === 'mes' ? 'mês' : 'ano'}`}</button>
              <button type="button" class="bt so" aria-label="Mais vezes, {i.nome}" disabled={i.vezes === null} onclick={() => (i.vezes = i.vezes === 12 ? null : (i.vezes ?? 0) + 1)}><Icone nome="mais" /></button>
              <button type="button" class="bt solto so" aria-label="Tirar {i.nome}" onclick={() => (inclui = inclui.filter((x) => x !== i))}><Icone nome="x" /></button></li>
          {/each}
        </ul>
        {#if soltos.length}<select class="entrada" aria-label="Incluir um procedimento" value="" onchange={(e) => { const x = soltos.find((s) => s.id === e.currentTarget.value); if (x) inclui = [...inclui, { procedimento_id: x.id, nome: x.nome, vezes: 1, cada: 'mes' }]; e.currentTarget.value = ''; }}><option value="">Incluir um procedimento</option>{#each soltos as s (s.id)}<option value={s.id}>{s.nome}, {reais(s.preco)}</option>{/each}</select>{/if}
      </section>
      {#if preco && naTabela}
        <div class="balanca" role="img" aria-label="Na tabela {reais(naTabela)}, no plano {reais(preco)}">
          <span><small>Na tabela</small><i style:width="{Math.min(100, (naTabela / Math.max(naTabela, preco)) * 100)}%"></i><b>{reais(naTabela)}</b></span>
          <span class="no"><small>No plano</small><i style:width="{Math.min(100, (preco / Math.max(naTabela, preco)) * 100)}%"></i><b>{reais(preco)}</b></span>
          <p class="apoio">{naTabela > preco ? `Quem usa tudo economiza ${reais(naTabela - preco)} por mês.` : 'Sai mais caro que a tabela para quem usa tudo. Vale pelo resto?'}</p>
        </div>
      {/if}
      <div>
        {@render passo('Desconto no que não inclui', `${desconto}%`, () => (desconto = Math.max(0, desconto - 5)), () => (desconto = Math.min(100, desconto + 5)))}
        {@render passo('Dependentes', String(dependentes), () => (dependentes = Math.max(0, dependentes - 1)), () => (dependentes = Math.min(10, dependentes + 1)))}
        {@render passo('Espera para começar a usar', carencia ? `${carencia} dias` : 'nenhuma', () => (carencia = Math.max(0, carencia - 15)), () => (carencia = Math.min(365, carencia + 15)))}
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>Guardar o plano</button>
      {#if ini}<button type="button" class={['bt todo', { critico: ini.ativo }]} disabled={indo} onclick={() => grava(fecha, !ini.ativo)}>{ini.ativo ? 'Parar de vender' : 'Voltar a vender'}</button>{/if}
    </form>
  {/snippet}
</Pop>

<style>
  li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 52px;
    border-bottom: 1px solid var(--linha);
  }
  li b {
    font-weight: 550;
  }
  .vezes {
    min-width: 92px;
    padding: 0 8px;
    font-size: 13px;
  }
  ul {
    margin-bottom: 8px;
  }
  .passo {
    min-height: 52px;
    border-bottom: 1px solid var(--linha);
  }
  .passo b {
    min-width: 66px;
    font-variant-numeric: tabular-nums;
    text-align: center;
  }
  .balanca {
    display: grid;
    gap: 7px;
  }
  .balanca span {
    display: grid;
    grid-template-columns: 70px 1fr 78px;
    align-items: center;
    gap: 8px;
  }
  .balanca i {
    height: 14px;
    border-radius: 4px;
    background: var(--linha-forte);
    transition: width 420ms var(--curva);
  }
  .no i {
    background: var(--cor);
  }
  .balanca b {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
