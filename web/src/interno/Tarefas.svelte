<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { vigia } from '../dinheiro/fonte.svelte';
  import type { Tarefa } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Anota from './Anota.svelte';
  import PopTarefa from './PopTarefa.svelte';
  import { CARGOS, conclui, marca } from './tarefas';

  /** As tarefas da pessoa por ordem do relógio, e o que ela pediu para os outros. */
  const { curta = false }: { curta?: boolean } = $props();
  let v = $state.raw<Tarefa[] | null>(null);
  let feitas = $state.raw<Tarefa[] | null>(null);
  let mais = $state<string | null>(null);
  let erro = $state('');
  let indo = $state<string[]>([]);
  let nova = $state<Origem | null>(null);
  const eu = $derived(sessao.eu?.usuario.id);

  async function busca(): Promise<void> {
    try {
      const l = await le<Lista<Tarefa>>('/tarefas');
      v = l.itens;
      mais = l.cursor ?? null;
      erro = '';
      if (feitas) feitas = (await le<Lista<Tarefa>>('/tarefas?feitas=true')).itens;
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['tarefa'], () => void busca());
  });
  const minhas = $derived((v ?? []).filter((t) => t.minha));
  const outros = $derived((v ?? []).filter((t) => !t.minha));
  const fimDeHoje = $derived((t: Tarefa) => t.prazo && partes(t.prazo, sessao.fuso).dia <= sessao.hoje);
  const passou = (t: Tarefa): boolean => Boolean(t.prazo && Date.parse(t.prazo) < sessao.agora);
  const grupos = $derived(
    [
      { t: 'Passou da hora', v: minhas.filter(passou) },
      { t: 'Hoje', v: minhas.filter((t) => fimDeHoje(t) && !passou(t)) },
      { t: 'Depois', v: minhas.filter((t) => t.prazo && !fimDeHoje(t)) },
      { t: 'Sem prazo', v: minhas.filter((t) => !t.prazo) },
      { t: 'Você pediu ou acompanha', v: outros },
    ].filter((g) => g.v.length && !(curta && g.t.startsWith('Você'))),
  );
  const cargo = (t: Tarefa): string => CARGOS.find((c) => c.v === t.para_cargo)?.t ?? '';
  const quem = (t: Tarefa): string =>
    [t.prazo && `${diaFalado(partes(t.prazo, sessao.fuso).dia, sessao.hoje).toLowerCase()}, ${horaDe(t.prazo, sessao.fuso)}`, !t.minha && (t.para?.nome ?? cargo(t)), t.minha && t.para_cargo && `da ${cargo(t).toLowerCase()}`, t.de.id !== eu && `pediu ${t.de.nome}`].filter(Boolean).join('. ');
  async function feita(t: Tarefa): Promise<void> {
    indo = [...indo, t.id];
    // O traço corre antes de a linha sair: a pessoa vê o que marcou.
    const [ok] = await Promise.all([conclui(t, () => {}), new Promise((r) => setTimeout(r, 420))]);
    if (ok) {
      v = v!.filter((x) => x.id !== t.id);
      if (!v.some((x) => x.minha)) festa.mostra('Tudo feito', 'Nenhuma tarefa sua em aberto.');
    }
    indo = indo.filter((x) => x !== t.id);
  }
  async function volta(t: Tarefa): Promise<void> {
    try {
      await marca(t, false);
      await busca();
      avisos.mostra('Voltou para a lista.');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

<section class={{ curta }} aria-label="Tarefas">
  {#if curta}<header class="linha larga"><h2>Com você</h2><button class="bt solto so" aria-label="Nova tarefa para alguém" onclick={(e) => (nova = origemDe(e))}><Icone nome="mais" /></button></header>{:else}<div class="linha topo"><div class="cresce"><Anota oncriou={() => void busca()} /></div><button class="bt" onclick={(e) => (nova = origemDe(e))}><Icone nome="gente" t={18} />Pedir a alguém</button></div>{/if}
  {#if v && !grupos.length}
    {#if curta}<p class="apoio">Nada em aberto.</p>{:else}<Vazio titulo="Nenhuma tarefa em aberto" texto="Escreva acima o que não pode esquecer. O prazo sai da própria frase." />{/if}
  {/if}
  {#each grupos as g (g.t)}
    <h3 class={{ ruim: g.t === 'Passou da hora' }}>{g.t}</h3>
    <ul>
      {#each g.v as t, i (t.id)}
        <li class={['sobe', { indo: indo.includes(t.id) }]} style:--i={Math.min(i, 8)} animate:flip={{ duration: 280 }}>
          <button class="caixa" role="checkbox" aria-checked={indo.includes(t.id)} aria-label="Marcar como feita: {t.texto}" onclick={() => feita(t)}><Icone nome="certo" t={18} /></button>
          <div class="cresce"><p><span class="risca">{t.texto}</span></p><small>{quem(t)}{#if t.paciente?.id && t.paciente.nome}{quem(t) ? '. ' : ''}Sobre <Pessoa id={t.paciente.id} nome={t.paciente.nome} />{/if}</small></div>
          {#if !t.minha && t.para}<Rosto nome={t.para.nome} t={32} />{/if}
        </li>
      {/each}
    </ul>
  {/each}
  {#if mais && !curta}<button class="bt solto" onclick={async () => { const l = await le<Lista<Tarefa>>(`/tarefas?cursor=${encodeURIComponent(mais!)}`); v = [...v!, ...l.itens]; mais = l.cursor ?? null; }}>Mostrar mais</button>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p><button class="bt" onclick={busca}>Tentar de novo</button>{/if}
  {#if !curta && v}
    {#if feitas}
      <h3>Já feitas</h3>
      <ul>{#each feitas as t, i (t.id)}<li class="sobe feita" style:--i={Math.min(i, 8)}><button class="caixa cheia" aria-label="Voltar para a lista: {t.texto}" onclick={() => volta(t)}><Icone nome="certo" t={18} /></button><div class="cresce"><p>{t.texto}</p><small>{t.feita_por ?? ''}{t.feita_em ? `, ${diaFalado(partes(t.feita_em, sessao.fuso).dia, sessao.hoje)} às ${horaDe(t.feita_em, sessao.fuso)}` : ''}</small></div></li>{:else}<li class="apoio">Nada por enquanto.</li>{/each}</ul>
    {:else}<button class="bt solto" onclick={() => { feitas = []; void busca(); }}><Icone nome="historia" t={18} />Ver as já feitas</button>{/if}
  {/if}
</section>
{#if nova}<PopTarefa de={nova} onfecha={() => (nova = null)} oncriou={() => void busca()} />{/if}

<style>
  .topo {
    margin-bottom: 8px;
  }
  .topo .bt {
    min-height: 44px;
  }
  h3 {
    margin: 18px 0 4px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  h3.ruim {
    color: var(--atencao);
  }
  li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 48px;
    padding: 6px 10px 6px 0;
    border-bottom: 1px solid var(--linha);
    background: #fff;
  }
  .curta li {
    align-items: flex-start;
    border: 0;
  }
  .caixa {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    flex: none;
    margin-left: -8px;
    border-radius: var(--r);
    color: transparent;
  }
  .caixa :global(svg) {
    box-sizing: content-box;
    padding: 3px;
    border: 2px solid var(--linha-forte);
    border-radius: var(--r-p);
    transition: all 220ms var(--curva);
  }
  .caixa:hover :global(svg) {
    border-color: var(--feito);
    color: var(--feito);
  }
  .indo .caixa :global(svg),
  .cheia :global(svg) {
    border-color: var(--feito);
    background: var(--feito);
    color: #fff;
  }
  .indo .caixa :global(svg) {
    animation: pula 420ms var(--curva);
  }
  @keyframes pula {
    40% {
      transform: scale(1.25);
    }
  }
  .risca {
    background: linear-gradient(currentColor, currentColor) no-repeat 0 55% / 0 1.5px;
    transition: background-size 380ms var(--curva);
  }
  .indo .risca {
    background-size: 100% 1.5px;
  }
  .indo p {
    color: var(--tinta-3);
  }
  p {
    font-weight: 500;
    line-height: 1.35;
  }
  .curta .cresce {
    padding-top: 10px;
  }
  .feita p {
    color: var(--tinta-2);
    font-weight: 400;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  @media (max-width: 760px) {
    .topo {
      flex-wrap: wrap;
    }
    .topo .cresce {
      flex-basis: 100%;
    }
  }
</style>
