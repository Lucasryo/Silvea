<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { prefersReducedMotion } from 'svelte/motion';
  import { crossfade, fade } from 'svelte/transition';
  import { flip } from 'svelte/animate';
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { le, recado } from '../../nucleo/api';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { anos, idade, partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import { telefone } from '../../pacientes/diz';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Faixa from '../../pecas/novas/Faixa.svelte';
  import { naLinha } from '../../pecas/novas/linha';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Tabela from '../../pecas/novas/Tabela.svelte';
  import { desfazVez } from '../nutricao/volta';
  import { escreve } from '../numero';
  import { faltaOuFaz } from '../tempo';
  import { ultimos } from './feitos';
  import { dizPlano, PASSOS, tabua, type Passo } from './regra';
  import type { GrupoAberto, Pessoa } from './tipos';

  /** A tábua da turma: cada pessoa está no passo que falta para ela, e o passo inteiro se resolve de uma vez. */
  const { id }: { id: Id } = $props();
  const leTudo = sessao.pode('VerProntuario');
  const edita = sessao.pode('EditarProntuario');
  let g = $state.raw<GrupoAberto | null>(null);
  let erro = $state('');
  /** O que está aberto mora no endereço: o voltar do celular sai do dia de avaliação, e não do grupo. */
  const fazer = $derived(edita ? rota.parametros.get('fazer') : null);
  let so = $state.raw<Id[] | null>(null);
  let pop = $state.raw<{ q: 'pessoa'; p: Pessoa; de: Origem } | { q: 'gente' | 'muda'; de: Origem } | null>(null);
  let n = 0;
  async function busca(): Promise<void> {
    const v = ++n;
    try {
      const r = await le<GrupoAberto>(`/grupos/${id}`);
      if (v !== n) return;
      g = r;
      erro = '';
    } catch (e) {
      if (v === n) erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['grupo', 'avaliacao', 'plano_alimentar'], () => void busca());
  });
  $effect(() => {
    if (desfazVez()) untrack(() => void busca());
  });
  const t = $derived(tabua(g?.pessoas ?? []));
  const ativo = $derived(g?.situacao === 'ativo');
  const dura = $derived(prefersReducedMotion.current ? 0 : 380);
  const [manda, recebe] = crossfade({ duration: () => dura, easing: cubicOut, fallback: (no) => fade(no, { duration: Math.min(dura, 180) }) });
  const medida = (p: Pessoa): string => {
    const a = p.ultima_avaliacao;
    return a ? `${a.peso === null ? 'Medida' : `${escreve(a.peso, 1)} kg`} ${faltaOuFaz(partes(a.quando, sessao.fuso).dia, sessao.hoje)}` : p.plano || p.rascunho ? 'Sem medida ainda' : 'Sem medida e sem plano';
  };
  const VAZIO: Record<Passo, string> = { medir: 'Todo mundo tem medida.', plano: 'Ninguém sem plano.', valer: 'Nenhum rascunho esperando.', dia: 'Quem tem medida e plano valendo aparece aqui.' };
  const abre = (q: 'dia' | 'turma', l: Id[] | null = null): void => {
    so = l;
    ultimos.grupo = '';
    rota.vai(`/grupos/${id}?fazer=${q}`);
    scrollTo({ top: 0 });
  };
  const volta = (): void => {
    rota.vai(`/grupos/${id}`);
    void busca();
  };
</script>

{#if g && fazer === 'dia'}{#await import('./Dia.svelte') then { default: Dia }}<Dia g={g!} {so} onmediu={(p) => (g = { ...g!, pessoas: g!.pessoas.map((x) => (x.paciente.id === p.paciente.id ? p : x)) })} onfim={volta} onplano={() => abre('turma')} />{/await}
{:else if g && fazer === 'turma'}{#await import('./Turma.svelte') then { default: Turma }}<Turma g={g!} {so} onfim={volta} onfez={busca} onmede={(l) => abre('dia', l)} />{/await}
{:else}
  <Faixa>
    <button class="bt solto volta" onclick={() => rota.vai('/grupos')}><Icone nome="esq" />Grupos</button>
    <span class="cresce"></span>
    {#if g?.pessoas.length && edita && ativo}
      <button class="bt" onclick={(e) => (pop = { q: 'gente', de: origemDe(e) })}>Pôr gente</button><button class="bt" onclick={() => abre('turma')}>Plano para a turma</button><button class="bt tinta" onclick={() => abre('dia')}>Dia de avaliação</button>
    {/if}
  </Faixa>
  <div class="pagina pilha">
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
    {#if !g}{#if !erro}<Osso n={6} alto={52} />{/if}
    {:else}
      <header class="cab">
        <div class="cresce"><h1>{g.nome}</h1>
          <p class="apoio">{#if g.onde}{g.onde}.{' '}{/if}{#if g.contato || g.telefone}Falar com {g.contato ?? 'a turma'}{#if g.telefone}{' '}no <a href="tel:{g.telefone.replace(/[^\d+]/g, '')}">{telefone(g.telefone)}</a>{/if}{/if}</p></div>
        {#if !ativo}<span class="etiqueta">Encerrado</span>{/if}
        {#if edita}<button class="bt solto" onclick={(e) => (pop = { q: 'muda', de: origemDe(e) })}>Mudar</button>{/if}
      </header>
      {#if !g.pessoas.length}
        <div class="vazia"><h2>Ninguém no grupo ainda</h2><p class="apoio">Ponha a turma e ela aparece aqui, cada pessoa no passo que falta: medir, montar o plano ou pôr para valer.</p>{#if edita && ativo}<button class="bt tinta" onclick={(e) => (pop = { q: 'gente', de: origemDe(e) })}>Pôr gente</button>{/if}</div>
      {:else if leTudo}
        <div class="tabua">
          {#each PASSOS as x (x.v)}
            {const l = $derived(t[x.v])}
            <section class={['bandeja', { oca: !l.length }]} aria-label="{x.t}: {l.length}">
              <header><h2 class="cresce">{x.t}<b>{l.length}</b></h2>
                {#if edita && ativo && l.length}{#if x.v === 'medir'}<button class="bt solto" onclick={() => abre('dia', l.map((p) => p.paciente.id))}>Medir</button>{:else if x.v === 'plano'}<button class="bt solto" onclick={() => abre('turma', l.map((p) => p.paciente.id))}>Fazer {l.length > 1 ? `os ${l.length}` : 'o plano'}</button>{/if}{/if}
              </header>
              <div class="miolo">
                {#if l.length}<ul>
                  {#each l as p, i (p.paciente.id)}
                    <li class="sobe" style:--i={i} in:recebe={{ key: p.paciente.id }} out:manda={{ key: p.paciente.id }} animate:flip={{ duration: dura }}>
                      <button onclick={(e) => (pop = { q: 'pessoa', p, de: origemDe(e) })}><b>{p.paciente.nome}</b><small>{medida(p)}</small>{#if x.v !== 'plano' && (p.ultima_avaliacao || p.plano || p.rascunho)}<small>{dizPlano(p)}</small>{/if}</button>
                    </li>
                  {/each}
                </ul>{:else}<p class="miudo">{VAZIO[x.v]}</p>{/if}
              </div>
            </section>
          {/each}
        </div>
      {:else}
        <Tabela nome="Gente do grupo">
          {#snippet alto()}<th>Quem</th><th>Idade</th><th>No grupo</th>{/snippet}
          {#snippet linhas()}
            {#each g!.pessoas as p (p.paciente.id)}
              <tr class="toca" onclick={naLinha(() => rota.vai(`/pacientes/${p.paciente.id}`))}>
                <td class="um"><button class="nome" onclick={() => rota.vai(`/pacientes/${p.paciente.id}`)}>{p.paciente.nome}</button></td>
                <td class="dois apagado">{anos(idade(p.paciente.nascimento, sessao.hoje))}</td>
                <td class="tres apagado">entrou {faltaOuFaz(partes(p.entrou_em, sessao.fuso).dia, sessao.hoje)}</td>
              </tr>
            {/each}
          {/snippet}
        </Tabela>
        <p class="miudo">Medida e plano só aparecem para quem lê prontuário.</p>
      {/if}
    {/if}
  </div>
{/if}

{#if g && pop?.q === 'pessoa'}{#await import('./PopPessoa.svelte') then { default: PopPessoa }}{#if pop?.q === 'pessoa'}<PopPessoa p={pop.p} grupo={id} edita={edita && ativo} de={pop.de} onfecha={() => (pop = null)} onmede={() => abre('dia', pop?.q === 'pessoa' ? [pop.p.paciente.id] : null)} onsaiu={busca} />{/if}{/await}
{:else if g && pop?.q === 'gente'}{#await import('./PopPessoas.svelte') then { default: PopPessoas }}{#if pop}<PopPessoas g={g!} de={pop.de} onfecha={() => (pop = null)} onpronto={(x) => (g = x)} />{/if}{/await}
{:else if g && pop?.q === 'muda'}{#await import('./PopGrupo.svelte') then { default: PopGrupo }}{#if pop}<PopGrupo g={g!} de={pop.de} onfecha={() => (pop = null)} onpronto={(x) => (g = x)} />{/if}{/await}{/if}

<style>
  .volta {
    justify-content: flex-start;
    margin-left: -12px;
    padding-left: 6px;
  }
  .cab {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .cab a {
    white-space: nowrap;
    font-weight: 550;
  }
  .tabua {
    display: flex;
    align-items: flex-start;
    gap: 14px;
  }
  /* O passo vazio encolhe: o lugar é de quem espera. */
  .tabua section {
    flex: 1 1 0;
    transition: flex-grow 420ms var(--curva);
  }
  .tabua .oca {
    flex-grow: 0.62;
  }
  h2 {
    font-size: 13.5px;
    color: var(--tinta);
  }
  h2 b {
    margin-left: 7px;
    color: var(--tinta-3);
    font-weight: 500;
  }
  .miolo {
    padding: 4px;
  }
  .miolo .miudo {
    padding: 9px 11px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li button {
    display: block;
    width: 100%;
    min-height: 44px;
    padding: 8px 11px;
    border-radius: var(--r-p);
    transition: background-color 140ms, transform 200ms var(--curva);
  }
  li button:hover {
    background: var(--nevoa);
    transform: translateX(2px);
  }
  li b {
    display: block;
    font-weight: 600;
  }
  li small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .vazia {
    display: grid;
    justify-items: start;
    gap: 6px;
    max-width: 640px;
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .vazia .bt {
    margin-top: 8px;
  }
  @media (max-width: 1180px) {
    .tabua {
      display: grid;
      grid-template-columns: 1fr 1fr;
    }
  }
  @media (max-width: 760px) {
    .tabua {
      grid-template-columns: minmax(0, 1fr);
    }
    /* No celular, passo sem ninguém é só rolagem. */
    .tabua .oca {
      display: none;
    }
  }
</style>
