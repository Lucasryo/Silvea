<script lang="ts">
  import { onMount } from 'svelte';
  import Mesa from '../areas/nutricao/Mesa.svelte';
  import PopNovo from '../areas/nutricao/PopNovo.svelte';
  import PopReceita from '../areas/nutricao/PopReceita.svelte';
  import { escreveQuanto, medidaNo } from '../areas/nutricao/regra';
  import type { Cozinha, PlanoCurto } from '../areas/nutricao/tipos';
  import { escreve } from '../areas/numero';
  import { ate } from '../areas/tempo';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { somaDias } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import DeHoje from '../pecas/DeHoje.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';

  /** Sem plano no endereço, a tela é a cozinha da clínica: de quem é o plano, os modelos guardados e as receitas. */
  const id = $derived(rota.pedacos[1]);
  const edita = sessao.pode('EditarProntuario');
  let modelos = $state.raw<PlanoCurto[]>([]);
  let usos = $state.raw<{ id: string; nome: string; situacao: 'rascunho' | 'valendo'; ate: string | null; paciente: { id: string; nome: string }; por: string | null }[]>([]);
  let receitas = $state.raw<Omit<Cozinha, 'ingredientes' | 'preparo' | 'sem_dado'>[] | null>(null);
  let erro = $state('');
  let filtro = $state('');
  let pop = $state.raw<{ q: 'novo'; paciente: string; nome: string } | { q: 'receita'; id: string | null; de: Origem } | null>(null);
  function busca(): void {
    le<{ itens: NonNullable<typeof receitas> }>('/receitas-de-cozinha').then((r) => ((receitas = r.itens), (erro = '')), (e: unknown) => (erro = recado(e)));
    le<{ itens: typeof usos }>('/planos-alimentares').then((r) => (usos = r.itens), () => {});
    if (edita) le<{ itens: PlanoCurto[] }>('/modelos-alimentares').then((r) => (modelos = r.itens), () => {});
  }
  onMount(() => void (id || busca()));
  $effect(() => {
    if (!id && !receitas) busca();
  });
  const vistas = $derived((receitas ?? []).filter((r) => semAcento(r.nome).includes(semAcento(filtro.trim()))));
  async function tira(m: PlanoCurto): Promise<void> {
    try {
      await pede('DELETE', `/planos-alimentares/${m.id}`);
      modelos = modelos.filter((x) => x.id !== m.id);
      avisos.mostra(`${m.nome} saiu dos modelos`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

{#if id}{#key id}<Mesa {id} />{/key}
{:else}
  <div class="pagina pilha">
    <h1 class="so-leitor">Planos alimentares</h1>
    <div class="quem"><AchaPaciente rotulo="De quem é o plano" onescolhe={(p) => p && (pop = { q: 'novo', paciente: p.id, nome: p.nome_social ?? p.nome })} /><DeHoje onescolhe={(p) => (pop = { q: 'novo', paciente: p.id, nome: p.nome })} /></div>
    {#if usos.length}<section><h2>Em uso agora</h2>{#each usos as u (u.id)}<div class="l"><button class="abre" onclick={() => rota.vai(`/plano/${u.id}`)}><b>{u.paciente.nome}</b> <span>{u.nome}</span></button><span class={{ perto: u.situacao === 'valendo' && u.ate !== null && u.ate <= somaDias(sessao.hoje, 7) }}>{u.situacao === 'rascunho' ? 'rascunho, falta pôr para valer' : u.ate ? ate(u.ate, sessao.hoje) : 'sem data para acabar'}</span></div>{/each}</section>{/if}
    {#if modelos.length}<section><h2>Modelos da clínica</h2>{#each modelos as m (m.id)}<div class="l"><button class="abre" onclick={() => rota.vai(`/plano/${m.id}`)}><b>{m.nome}</b></button><span>{m.kcal ? `${escreve(m.kcal, 0)} kcal` : ''}</span><button class="bt solto" onclick={() => tira(m)}>Tirar</button></div>{/each}</section>{/if}
    <section>
      <div class="linha larga"><h2>Receitas da clínica</h2><div class="linha">{#if (receitas?.length ?? 0) > 8}<input class="entrada filtro" type="search" aria-label="Achar receita" placeholder="Achar receita" bind:value={filtro} />{/if}{#if edita}<button class="bt" onclick={(e) => (pop = { q: 'receita', id: null, de: origemDe(e) })}>Nova receita</button>{/if}</div></div>
      {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
      {:else if !receitas}<Osso n={5} alto={44} />
      {:else if !receitas.length}<p class="apoio">Aqui ficam as receitas que a clínica ensina, com o que cada porção leva. Elas entram no plano como um alimento.</p>
      {:else}
        <table class="tabela"><thead><tr><th>Receita</th><th>Rende</th><th>Tempo</th><th>Tem</th><th class="num">kcal</th><th class="num">Prot.</th><th class="num">Carb.</th><th class="num">Gord.</th></tr></thead>
          <tbody>{#each vistas as r (r.id)}<tr><td><button class="abre" onclick={(e) => (pop = { q: 'receita', id: r.id, de: origemDe(e) })}><b>{r.nome}</b></button></td><td>{escreveQuanto(r.rende.porcoes)} {medidaNo(r.rende.porcoes, 'porção')}</td><td>{r.minutos ? `${r.minutos} min` : ''}</td><td>{r.alergenos.join(', ').toLowerCase()}</td>{#each ['kcal', 'proteina', 'carbo', 'gordura'] as k (k)}<td class="num">{escreve(r.por_porcao[k], 0)}</td>{/each}</tr>{/each}</tbody></table>
        <p class="miudo">Números de uma porção, em gramas.</p>
      {/if}
    </section>
  </div>
{/if}
{#if pop?.q === 'novo'}<PopNovo paciente={pop.paciente} nome={pop.nome} onfecha={() => (pop = null)} />
{:else if pop?.q === 'receita'}<PopReceita id={pop.id} de={pop.de} onfecha={() => { pop = null; busca(); }} />{/if}

<style>
  section > .larga {
    margin-bottom: 8px;
  }
  section > .larga h2 {
    margin-bottom: 0;
  }
  .pilha {
    gap: 22px;
  }
  .quem {
    max-width: 520px;
  }
  h2 {
    margin-bottom: 6px;
  }
  .filtro {
    width: 220px;
  }
  .l {
    display: flex;
    align-items: center;
    gap: 14px;
    max-width: 720px;
    min-height: 44px;
    border-top: 1px solid var(--linha);
  }
  .l span {
    color: var(--tinta-2);
  }
  .l .perto {
    color: var(--atencao);
  }
  .abre {
    flex: 1;
    min-height: var(--alvo);
    text-align: left;
  }
  .abre:hover b {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 3px;
  }
  .num {
    text-align: right;
  }
  @media (max-width: 760px) {
    th:nth-child(n + 3):not(:nth-child(5)),
    td:nth-child(n + 3):not(:nth-child(5)) {
      display: none;
    }
  }
</style>
