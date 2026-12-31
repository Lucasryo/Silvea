<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { vigia } from '../dinheiro/fonte.svelte';
  import type { Tarefa } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Anota from './Anota.svelte';
  import PopTarefa from './PopTarefa.svelte';
  import { CARGOS, conclui, deSempre, marca } from './tarefas';

  /** As tarefas da pessoa por ordem do relógio, e o que ela pediu para os outros. */
  let { curta = false, nova = $bindable(null) }: { curta?: boolean; nova?: Origem | null } = $props();
  let v = $state.raw<Tarefa[] | null>(null);
  let feitas = $state.raw<Tarefa[] | null>(null);
  let mais = $state<string | null>(null);
  let erro = $state('');
  let indo = $state<string[]>([]);
  /** A linha mostra o começo do texto. Tocar nela abre a tarefa inteira. */
  let aberta = $state.raw<{ t: Tarefa; de: Origem } | null>(null);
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
  const prazo = (q: string): string => `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, ${horaDe(q, sessao.fuso)}`;
  const comQuem = (t: Tarefa): string => (t.para ? (t.para.id === eu ? 'Você' : t.para.nome) : t.para_cargo ? cargo(t) : 'Você');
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

{#snippet caixa(t: Tarefa)}<button class="caixa" role="checkbox" aria-checked={indo.includes(t.id)} aria-label="Marcar como feita: {t.texto}" onclick={() => feita(t)}><Icone nome="certo" /></button>{/snippet}
<section class={{ curta }} aria-label="Tarefas">
  {#if curta}
    <header class="linha larga"><h2>Com você</h2><button class="bt solto so" aria-label="Nova tarefa para alguém" onclick={(e) => (nova = origemDe(e))}><Icone nome="mais" /></button></header>
    {#if v && !grupos.length}<p class="apoio">Nada em aberto.</p>{/if}
    {#each grupos as g (g.t)}
      <h3 class={{ ruim: g.t === 'Passou da hora' }}>{g.t}</h3>
      <ul>
        {#each g.v as t, i (t.id)}
          <li class={['sobe', { indo: indo.includes(t.id) }]} style:--i={Math.min(i, 8)} animate:flip={{ duration: 280 }}>
            {@render caixa(t)}
            <div class="cresce"><p><span class="risca">{t.texto}</span></p><small>{quem(t)}{#if t.paciente?.id && t.paciente.nome}{quem(t) ? '. ' : ''}Sobre <Pessoa id={t.paciente.id} nome={t.paciente.nome} />{/if}</small></div>
          </li>
        {/each}
      </ul>
    {/each}
  {:else}
    <div class="anota"><Anota oncriou={() => void busca()} /></div>
    {#if v && !grupos.length}<Vazio titulo="Nenhuma tarefa em aberto" texto="Escreva acima o que não pode esquecer. O prazo sai da própria frase." />{/if}
    {#if grupos.length}
      <Tabela nome="Tarefas em aberto" vez={v}>
        {#snippet alto()}<th class="marca"><span class="so-leitor">Feita</span></th><th>O que fazer</th><th>Com quem</th><th class="larga">Quem pediu</th><th class="num">Prazo</th>{/snippet}
        {#snippet linhas()}
          {#each grupos as g (g.t)}
            <tr class="grupo"><th colspan="5" class={{ ruim: g.t === 'Passou da hora' }}>{g.t} <span>{g.v.length}</span></th></tr>
            {#each g.v as t (t.id)}
              <tr data-id={t.id} class={{ indo: indo.includes(t.id) }}>
                <td class="marca">{@render caixa(t)}</td>
                <td class="um"><button class="nome" onclick={(e) => (aberta = { t, de: origemDe(e) })}><b class="risca">{t.texto}</b></button>{#if t.paciente?.id && t.paciente.nome}<small>sobre <Pessoa id={t.paciente.id} nome={t.paciente.nome} /></small>{/if}</td>
                <td class="tres"><span class="gente">{#if t.para}<Rosto nome={t.para.nome} t={24} />{:else}{/if}{comQuem(t)}</span></td>
                <td class="larga apagado">{t.de.id === eu ? 'Você' : t.de.nome}</td>
                <td class={['dois num prazo', { ruim: passou(t) }]}>{t.prazo ? prazo(t.prazo) : ''}</td>
              </tr>
            {/each}
          {/each}
        {/snippet}
      </Tabela>
    {:else if !v && !erro}<Osso n={5} />{/if}
  {/if}
  {#if mais && !curta}<button class="bt solto" onclick={async () => { const l = await le<Lista<Tarefa>>(`/tarefas?cursor=${encodeURIComponent(mais!)}`); v = [...v!, ...l.itens]; mais = l.cursor ?? null; }}>Mostrar mais</button>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p><button class="bt" onclick={busca}>Tentar de novo</button>{/if}
  {#if !curta && v}
    {#if feitas}
      <h3>Já feitas</h3>
      <ul>{#each feitas as t, i (t.id)}<li class="sobe feita" style:--i={Math.min(i, 8)}><button class="caixa cheia" aria-label="Voltar para a lista: {t.texto}" onclick={() => volta(t)}><Icone nome="certo" /></button><div class="cresce"><p>{t.texto}</p><small>{t.feita_por ?? ''}{t.feita_em ? `, ${diaFalado(partes(t.feita_em, sessao.fuso).dia, sessao.hoje)} às ${horaDe(t.feita_em, sessao.fuso)}` : ''}</small></div></li>{:else}<li class="apoio">Nada por enquanto.</li>{/each}</ul>
    {:else}<button class="bt solto antigas" onclick={() => { feitas = []; void busca(); }}>Ver as já feitas</button>{/if}
  {/if}
</section>
{#if aberta}
  {const t = $derived(aberta.t)}
  <Pop titulo="Tarefa" sub={quem(t)} de={aberta.de} largura={460} onfecha={() => (aberta = null)}>
    <p class="inteira">{t.texto}</p>
    {#if t.paciente?.id && t.paciente.nome}<p class="apoio">Sobre <Pessoa id={t.paciente.id} nome={t.paciente.nome} /></p>{/if}
    {#snippet pe(fecha)}<button class="bt tinta cresce" disabled={indo.includes(t.id)} onclick={() => { const f = t; fecha(); void feita(f); }}>Marcar como feita</button>{/snippet}
  </Pop>
{/if}
{#if nova}<PopTarefa outra para={deSempre(v ?? [], eu)} de={nova} onfecha={() => (nova = null)} oncriou={() => void busca()} />{/if}

<style>
  .anota {
    max-width: 720px;
    margin-bottom: 14px;
  }
  .antigas {
    margin: 10px 0 0 -8px;
  }
  .grupo th {
    height: 32px;
    padding: 10px 14px 4px;
    background: var(--papel);
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 600;
    text-align: left;
  }
  .grupo th span {
    font-weight: 500;
    color: var(--tinta-3);
  }
  .grupo th.ruim,
  td.prazo.ruim {
    color: var(--atencao);
  }
  td.prazo.num {
    font-weight: 500;
  }
  b {
    font-weight: 600;
  }
  td small {
    margin-top: -2px;
  }
  button.nome {
    max-width: 100%;
    min-height: var(--alvo);
    text-align: left;
  }
  button.nome .risca {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .inteira {
    font-weight: 400;
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .gente {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .gente > :global(svg) {
    width: 24px;
    color: var(--tinta-3);
  }
  tr.indo {
    color: var(--tinta-3);
  }
  .curta header h2 {
    font-size: 14px;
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
    gap: 8px;
    min-height: 48px;
    padding: 6px 10px 6px 0;
    border-bottom: 1px solid var(--linha);
    background: var(--papel);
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
    color: var(--papel);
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
  .curta .caixa {
    margin-left: -8px;
  }
  .curta .cresce {
    padding-top: 6px;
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
    tr.grupo.grupo {
      display: block;
      padding: 0;
    }
    .grupo th {
      display: block;
      height: auto;
      padding: 10px 12px 5px;
      border: 0;
    }
    .um .nome,
    .um .nome .risca {
      white-space: normal;
    }
    /* O prazo fica ao lado de quem, para o nome da tarefa ter a linha inteira. */
    tr:not(.grupo) > td.um {
      grid-area: 1 / 2 / 2 / 4;
    }
    tr:not(.grupo) > td.prazo {
      grid-area: 2 / 3;
    }
    .gente > :global(.rosto),
    .gente > :global(svg) {
      display: none;
    }
  }
</style>
