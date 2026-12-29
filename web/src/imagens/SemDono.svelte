<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaFalado, horaDe, partes, alta } from '../nucleo/tempo';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Mini from './Mini.svelte';
  import { nomeDo, quanto } from './regra';
  import type { SemDono } from './tipos';

  /** Exame que chegou sem dizer de quem é. A Silvea mostra quem parece ser e por quê, e a pessoa diz. */
  const { de, onfecha, onmudou }: { de: Origem | undefined; onfecha: () => void; onmudou?: () => void } = $props();
  let l = $state.raw<SemDono[] | null>(null);
  let total = $state(0);
  let erro = $state('');
  let indo = $state('');
  let outro = $state('');
  let saindo = $state('');
  /** O aparelho disse outra pessoa: a frase do servidor, e quem foi escolhida. */
  let difere = $state.raw<{ de: string; diz: string; p: { id: string; nome: string }; pedido: string | null } | null>(null);
  async function busca(): Promise<void> {
    try {
      const r = await le<{ itens: SemDono[]; total: number }>('/imagens/sem-dono');
      l = r.itens;
      total = r.total;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['imagem'], () => void busca());
  });
  async function eDe(e: SemDono, p: { id: string; nome: string }, pedido: string | null, confere = false): Promise<void> {
    if (indo) return;
    indo = e.id;
    difere = null;
    try {
      await pede('POST', `/imagens/estudos/${e.id}/ligar`, { versao: e.versao, paciente_id: p.id, pedido_id: pedido, ...(confere && { confere }) });
      saindo = e.id;
      avisos.mostra(`${nomeDo(e)} foi para a ficha de ${p.nome}.`);
      setTimeout(() => {
        l = l?.filter((x) => x.id !== e.id) ?? null;
        total--;
        saindo = '';
        onmudou?.();
      }, 280);
    } catch (x) {
      if (ehErro(x, 'outra_pessoa')) difere = { de: e.id, diz: recado(x), p, pedido };
      else avisos.ruim(recado(x));
      if (ehErro(x, 'versao_antiga', 'nao_encontrado')) void busca();
    }
    indo = '';
  }
  const quando = (q: string): string => {
    const { dia } = partes(q, sessao.fuso);
    return `${alta(diaFalado(dia, sessao.hoje))}${dia.slice(0, 4) === sessao.hoje.slice(0, 4) ? '' : ` de ${dia.slice(0, 4)}`}, ${horaDe(q, sessao.fuso)}`;
  };
  const PARECE = { alta: 'Parece muito', media: 'Parece', baixa: 'Pode ser' };
</script>

<Pop capa="traz" titulo="Chegou sem dono" sub="O aparelho mandou, mas o número não é de nenhum pedido daqui." {de} tipo="centro" largura={620} {onfecha}>
  {#if erro}<p class="erro" role="alert">{erro}</p><button class="bt" onclick={busca}>Tentar de novo</button>
  {:else if !l}<Osso n={3} alto={92} />
  {:else if !l.length}<p class="fim">Nenhum exame esperando. Todos já têm ficha.</p>
  {:else}
    <ul>
      {#each l as e, i (e.id)}
        <li class={['sobe', { saindo: saindo === e.id }]} style:--i={i}>
          <span class="foto"><Mini i={e.capa} modalidade={e.modalidade} /></span>
          <div class="cresce">
            <h3>{nomeDo(e)}</h3>
            <p class="apoio">{quando(e.feito_em)}{e.aparelho ? `, ${e.aparelho}` : ''}, {quanto(e)}</p>
            <p>{#if e.dito.nome}O aparelho diz <b>{e.dito.nome}</b>{e.dito.nascimento ? `, ${diaCheio(e.dito.nascimento)}` : ''}.{:else}O aparelho não disse nome nenhum.{/if}{#if e.duvida}{' '}<em>{e.duvida}</em>{/if}</p>
            {#if difere?.de === e.id}{const d = $derived(difere)}
              <div class="difere" role="alert"><p>{d.diz}</p><div class="linha quebra"><button class="bt" onclick={() => (difere = null)}>Não, escolher de novo</button><button class="bt" disabled={Boolean(indo)} onclick={() => eDe(e, d.p, d.pedido, true)}>Sim, guardar em {d.p.nome}</button></div></div>
            {/if}
            {#each e.sugestoes as s (s.paciente.id + (s.pedido_id ?? ''))}
              <button class="parece" disabled={Boolean(indo)} onclick={() => eDe(e, s.paciente, s.pedido_id)}><span class="cresce"><b>{s.paciente.nome}</b><small>{PARECE[s.certeza]}: {s.porque.map((x) => x.charAt(0).toLowerCase() + x.slice(1)).join(', ')}</small></span><span class="diz">É {pal.bicho ? 'este' : 'desta pessoa'}</span></button>
            {/each}
            {#if outro === e.id}<div class="outra"><AchaPaciente rotulo="De quem é" foco onescolhe={(p) => p && eDe(e, p, null)} /></div>
            {:else}<button class="bt solto outro" onclick={() => (outro = e.id)}>{e.sugestoes.length ? 'É de outra ficha' : 'Dizer de quem é'}</button>{/if}
          </div>
        </li>
      {/each}
    </ul>
    {#if total > l.length}<p class="apoio">Mais {total - l.length} esperando. Aparecem conforme estes saem.</p>{/if}
  {/if}
</Pop>

<style>
  ul {
    display: grid;
    gap: 18px;
  }
  li {
    display: flex;
    gap: 16px;
    transition: opacity 260ms var(--curva), translate 260ms var(--curva);
  }
  li + li {
    padding-top: 18px;
    border-top: 1px solid var(--linha);
  }
  .saindo {
    opacity: 0;
    translate: 40px 0;
  }
  .foto {
    flex: none;
    width: 112px;
    height: 92px;
    border-radius: var(--r);
    overflow: hidden;
  }
  h3 {
    font-size: 15px;
  }
  em {
    color: var(--atencao);
    font-style: normal;
  }
  .parece {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: var(--alvo-g);
    margin-top: 8px;
    padding: 8px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    text-align: left;
    transition: border-color 140ms, background-color 140ms;
  }
  .parece:hover,
  .parece:focus-visible {
    border-color: var(--cor);
    background: var(--suave);
  }
  .parece small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.4;
  }
  .diz {
    flex: none;
    font-weight: 600;
  }
  .difere {
    display: grid;
    gap: 10px;
    margin-top: 10px;
    padding: 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .outro {
    margin: 6px 0 0 -10px;
  }
  .outra {
    margin-top: 10px;
  }
  .fim {
    padding: 18px 0;
    color: var(--tinta-2);
  }
  @media (max-width: 480px) {
    .foto {
      width: 72px;
      height: 72px;
    }
    li {
      gap: 12px;
    }
    .parece {
      flex-wrap: wrap;
      gap: 2px 12px;
    }
    .parece .cresce {
      flex-basis: 100%;
    }
  }
</style>
