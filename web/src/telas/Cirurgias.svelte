<script lang="ts">
  import { onMount } from 'svelte';
  import Mesa from '../areas/cirurgia/Mesa.svelte';
  import Prepara from '../areas/cirurgia/Prepara.svelte';
  import { emOrdem, quandoDe, relogio, SITUACAO, type Cirurgia, type Parada } from '../areas/cirurgia/regra';
  import { especie } from '../areas/dados';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { busca as q, le, recado } from '../nucleo/api';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, somaDias } from '../nucleo/tempo';
  import type { Dia, Instante } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import DeHoje from '../pecas/DeHoje.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** O dia do centro cirúrgico: quem está na mesa agora, quem acorda, quem espera a vez e quem já saiu. */
  const id = $derived(rota.pedacos[1] ?? '');
  let dia = $state<Dia>(sessao.hoje);
  let l = $state.raw<Cirurgia[] | null>(null);
  let erro = $state('');
  let agora = $state(sessao.agora);
  let nova = $state.raw<Origem | null>(null);
  let quem = $state.raw<{ id: string; nome: string } | null>(null);
  const edita = sessao.pode('EditarProntuario');
  let n = 0;
  async function busca(): Promise<void> {
    const vez = ++n;
    try {
      const r = await le<{ agora: Instante; itens: Cirurgia[] }>(`/cirurgias${q({ dia: dia === sessao.hoje ? null : dia })}`);
      if (vez !== n) return;
      l = r.itens;
      erro = '';
    } catch (e) {
      if (vez === n) erro = recado(e);
    }
  }
  $effect(() => {
    void dia;
    if (!id) void busca();
  });
  onMount(() => {
    const r = setInterval(() => { const d = sessao.agora - Date.now(); agora = Date.now() + (Math.abs(d) > 15_000 ? d : 0); }, 1000);
    const para = vigia(['cirurgia'], () => void (id || busca()));
    return () => (clearInterval(r), para());
  });
  const todas = $derived(emOrdem(l ?? []));
  const vivas = $derived(todas.filter((c) => c.situacao === 'andando' || c.situacao === 'recuperacao'));
  const resto = $derived(todas.filter((c) => c.situacao === 'preparo' || c.situacao === 'encerrada'));
  /** O roteiro só vem com a ficha aberta: aqui conta o que já foi marcado. */
  const marcados = (c: Cirurgia): number => (['antes', 'pausa', 'fim'] as Parada[]).reduce((t, k) => t + c.checagem[k].length, 0);
  const hora = (c: Cirurgia): string => { const t = quandoDe(c); return t ? horaDe(t, sessao.fuso) : 'Sem hora'; };
  const bicho = (c: Cirurgia): string => [c.paciente.especie ? especie(c.paciente.especie).toLowerCase() : '', c.paciente.tutor && `de ${c.paciente.tutor.nome}`].filter(Boolean).join(', ');
</script>

<h1 class="so-leitor">Cirurgias</h1>
{#if id}
  <div class="pagina"><a class="volta" href="/cirurgias" {@attach liga}><Icone nome="esq" />Cirurgias</a>{#key id}<Mesa {id} />{/key}</div>
{:else}
  <div class="pagina pilha">
    <div class="linha larga quebra">
      <div class="linha dia"><button class="bt so solto" aria-label="Dia anterior" onclick={() => (dia = somaDias(dia, -1))}><Icone nome="esq" /></button><Data nome="Dia" valor={dia} onmuda={(d) => (dia = d)} /><button class="bt so solto" aria-label="Dia seguinte" onclick={() => (dia = somaDias(dia, 1))}><Icone nome="dir" /></button>{#if dia !== sessao.hoje}<button class="bt solto" onclick={() => (dia = sessao.hoje)}>Hoje</button>{/if}</div>
      {#if edita}<button class="bt tinta" onclick={(e) => { quem = null; nova = origemDe(e); }}>Preparar cirurgia</button>{/if}
    </div>
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
    {:else if !l}<Osso n={5} alto={52} />
    {:else if !l.length}<div class="vazia"><h2>Nenhuma cirurgia {dia === sessao.hoje ? 'hoje' : `em ${diaFalado(dia, sessao.hoje)}`}</h2><p class="apoio">A que você preparar aparece aqui, com o roteiro de segurança e a ficha anestésica andando com o relógio.</p></div>
    {:else}
      {#if vivas.length}<ul class="vivas">{#each vivas as c, i (c.id)}
        <li class="sobe" style:--i={i}><a href="/cirurgias/{c.id}" {@attach liga} class={{ agora: c.situacao === 'andando' }}>
          <span class="cresce"><b>{c.paciente.nome}</b><small>{bicho(c)}</small><span class="proc">{c.procedimento}</span></span>
          <span class="tempo"><b>{relogio(agora - Date.parse((c.situacao === 'andando' ? c.comecou_em : c.terminou_em) ?? new Date(agora).toISOString()))}</b><small>{c.situacao === 'andando' ? 'em cirurgia' : 'acordando'}</small></span></a></li>{/each}</ul>{/if}
      {#if resto.length}
        <Tabela nome="Cirurgias do dia">
          {#snippet alto()}<th>Hora</th><th>Animal</th><th>Procedimento</th><th class="larga">Na sala</th><th></th>{/snippet}
          {#snippet linhas()}{#each resto as c (c.id)}<tr data-id={c.id} onclick={() => rota.vai(`/cirurgias/${c.id}`)}>
            <td class="dois hora">{hora(c)}</td><td class="um"><a href="/cirurgias/{c.id}" {@attach liga} onclick={(e) => e.stopPropagation()}><b>{c.paciente.nome}</b></a><small>{bicho(c)}</small></td><td class="tres">{c.procedimento}</td>
            <td class="larga">{c.equipe.map((e) => e.nome).join(', ') || 'Ninguém disse'}</td>
            <td class="quatro fim"><span class={['etiqueta', { feito: c.situacao === 'encerrada' }]}>{SITUACAO[c.situacao]}{c.situacao === 'preparo' && marcados(c) ? `, ${marcados(c)} conferidos` : ''}</span></td></tr>{/each}{/snippet}
        </Tabela>
      {/if}
    {/if}
  </div>
{/if}

{#if nova}<Pop capa="agenda" titulo="Preparar cirurgia" sub={quem?.nome ?? alta(diaFalado(dia, sessao.hoje))} de={nova} tipo="gaveta" largura={500} onfecha={() => (nova = null)}>{#snippet children(fecha)}
  {#if !quem}<AchaPaciente foco onescolhe={(p) => p && (quem = { id: p.id, nome: p.nome_social ?? p.nome })} /><DeHoje onescolhe={(p) => (quem = p)} />{:else}<Prepara paciente={quem} onpronto={(c) => { fecha(); rota.vai(`/cirurgias/${c.id}`); }} />{/if}{/snippet}</Pop>{/if}

<style>
  .volta {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: var(--alvo);
    margin: -8px 0 6px -6px;
    padding-right: 8px;
    color: var(--tinta-2);
  }
  .volta:hover {
    color: var(--tinta);
  }
  .dia {
    gap: 2px;
    margin-left: -8px;
  }
  .vivas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr));
    gap: 12px;
  }
  .vivas a {
    display: flex;
    gap: 16px;
    padding: 14px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    transition: border-color 160ms, box-shadow 200ms;
  }
  .vivas a:hover {
    box-shadow: var(--sombra);
  }
  .vivas .agora {
    border-color: var(--cor);
    background: var(--suave);
  }
  .vivas b {
    font-size: 17px;
    font-weight: 600;
  }
  .proc {
    display: block;
    margin-top: 6px;
  }
  .tempo {
    text-align: right;
  }
  .vivas .tempo b {
    font-size: 24px;
    letter-spacing: -0.03em;
    line-height: 1.15;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  tr {
    cursor: pointer;
  }
  .hora {
    white-space: nowrap;
  }
  .fim {
    text-align: right;
  }
  td b {
    font-weight: 600;
    white-space: normal;
  }
  .vazia {
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  td.um small {
    white-space: normal;
  }
</style>
