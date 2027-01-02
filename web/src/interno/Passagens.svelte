<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import type { Passagem, Tarefa } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { conversas } from '../nucleo/conversas.svelte';
  import { copia } from '../nucleo/guarda';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';
  import { quemRecebe } from './tarefas';
  import PopReceber from './PopReceber.svelte';
  import Quem from './Quem.svelte';

  /** Quem sai conta o que ficou, com as tarefas abertas junto. Quem recebe lê e assina. */
  let v = $state.raw<Passagem[] | null>(null);
  let minhas = $state.raw<Tarefa[]>([]);
  let erro = $state('');
  const rascunho = copia<string>('passagem', () => 0);
  let texto = $state(rascunho.le() ?? '');
  let outra = $state<Id | undefined>();
  let fora = $state<Id[]>([]);
  let indo = $state(false);
  let falta = $state('');
  let abre = $state.raw<{ p: Passagem; de: Origem } | null>(null);
  let id = uuid7();
  const eu = $derived(sessao.eu?.usuario.id);
  async function busca(): Promise<void> {
    try {
      const [p, t] = await Promise.all([le<{ itens: Passagem[] }>('/passagem'), le<Lista<Tarefa>>('/tarefas')]);
      v = p.itens;
      minhas = t.itens.filter((x) => x.minha && x.para?.id === eu || (x.minha && !x.para && !x.para_cargo));
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['tarefa'], () => void busca());
  });
  const esperam = $derived((v ?? []).filter((p) => p.para.id === eu && !p.lida_em));
  const outras = $derived((v ?? []).filter((p) => !esperam.includes(p)));
  /** Quem recebe costuma ser a mesma pessoa: já vem escolhida, se ainda trabalha aqui. */
  const para = $derived(outra ?? conversas.gente.find((p) => p.id === quemRecebe(v ?? [], eu))?.id);
  const vao = $derived(minhas.filter((t) => !fora.includes(t.id)));
  const SUGERE = ['Tudo em dia.', 'Falta retornar para ', 'Atenção com ', 'A sala '];
  let campo = $state<HTMLTextAreaElement>();

  async function passa(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (!para) return void (falta = 'Escolha quem recebe.');
    if (texto.trim().length < 3) return void (falta = 'Conte como ficou, nem que seja "tudo em dia".');
    indo = true;
    falta = '';
    try {
      await pede('POST', '/passagem', { id, para, texto: texto.trim(), tarefas: vao.map((t) => t.id) }, { repete: true });
      festa.mostra('Dia passado', `${conversas.gente.find((p) => p.id === para)?.nome ?? 'A pessoa'} recebe o aviso e assina quando ler.`);
      texto = '';
      rascunho.tira();
      outra = undefined;
      fora = [];
      id = uuid7();
      await busca();
    } catch (x) {
      falta = recado(x);
    }
    indo = false;
  }
</script>

<div class="duas">
  <div class="pilha">
    {#each esperam as p, i (p.id)}
      <button class="cartao carta vivo sobe" style:--i={i} onclick={(e) => (abre = { p, de: origemDe(e) })}><Rosto nome={p.de.nome} t={44} /><span class="cresce"><b>{p.de.nome} passou o dia para você</b><small class="corta">{p.texto}</small></span><span class="bt tinta">Ler e receber</span></button>
    {/each}
    <form class="bandeja sobe" style:--i={1} onsubmit={passa}>
      <header><h2>Passar o seu dia</h2></header>
      <div class="miolo">
      <label class="campo"><span>Como ficou</span><textarea class="entrada" rows="5" maxlength="4000" bind:this={campo} bind:value={texto} oninput={() => rascunho.poe(texto)} placeholder="O que a próxima pessoa precisa saber"></textarea></label>
      <div class="linha quebra">{#each SUGERE as s (s)}<button type="button" class="pilula" onclick={() => { texto = `${texto}${texto && !texto.endsWith('\n') ? '\n' : ''}${s}`; rascunho.poe(texto); campo?.focus(); }}>{s.trim()}</button>{/each}</div>
      {#if minhas.length}
        <fieldset><legend class="rotulo">{vao.length ? `${plural(vao.length, 'tarefa vai', 'tarefas vão')} junto` : 'Nenhuma tarefa vai junto'}</legend>
          {#each minhas as t (t.id)}<label class="vai"><input type="checkbox" checked={!fora.includes(t.id)} onchange={() => (fora = fora.includes(t.id) ? fora.filter((x) => x !== t.id) : [...fora, t.id])} />{t.texto}</label>{/each}
        </fieldset>
      {/if}
      <div class="campo"><span>Quem recebe</span><Quem valor={para ? { para } : {}} cargos={false} eu={false} onmuda={(a) => (outra = a.para)} /></div>
      {#if falta}<p class="erro" role="alert">{falta}</p>{/if}
      <button class={['bt', { tinta: !esperam.length }]} disabled={indo}>{para ? `Passar o dia para ${conversas.gente.find((p) => p.id === para)?.nome}` : 'Passar o dia'}</button>
      </div>
    </form>
  </div>
  <section class="bandeja" aria-labelledby="t-ante">
    <header><h2 id="t-ante">As últimas</h2></header>
    <div class="miolo">
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <ol>{#each outras as p, i (p.id)}
      <li class="sobe" style:--i={Math.min(i, 8)}><button onclick={(e) => (abre = { p, de: origemDe(e) })} disabled={p.para.id !== eu || Boolean(p.lida_em)}>
        <b>{p.de.id === eu ? 'Você' : p.de.nome} para {p.para.id === eu ? 'você' : p.para.nome}</b>
        <span class="texto">{p.texto}</span>
        <small>{alta(diaFalado(p.dia, sessao.hoje))}. {p.lida_em ? `Recebida às ${horaDe(p.lida_em, sessao.fuso)}` : 'Ainda não foi lida'}{p.tarefas.length ? `. ${plural(p.tarefas.length, 'tarefa', 'tarefas')}, ${plural(p.tarefas.filter((t) => t.feita_em).length, 'feita', 'feitas')}` : ''}</small>
      </button></li>
    {:else}{#if v}<li class="apoio">Nenhuma troca de turno ainda. A primeira aparece aqui, com quem recebeu e a que horas.</li>{/if}{/each}</ol>
    </div>
  </section>
</div>
{#if abre}<PopReceber id={abre.p.id} p={abre.p} de={abre.de} onfecha={() => (abre = null)} onpronto={busca} />{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  form .miolo {
    display: grid;
    gap: 16px;
    padding: 18px;
  }
  form .miolo > .bt {
    justify-self: start;
  }
  .vivo {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    padding: 14px 16px;
    border-color: var(--cor);
    background: color-mix(in srgb, var(--suave) 45%, var(--papel));
    text-align: left;
  }
  .vivo .cresce {
    min-width: 0;
  }
  .vai {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: var(--alvo);
  }
  .vai input {
    width: 20px;
    height: 20px;
    accent-color: var(--cor);
  }
  ol {
    margin: -10px 0;
  }
  li.apoio {
    padding: 10px 0;
  }
  li:not(.apoio, :last-child) {
    border-bottom: 1px solid var(--linha);
  }
  li button {
    display: grid;
    gap: 3px;
    width: 100%;
    padding: 12px 0;
    text-align: left;
  }
  li button:disabled {
    cursor: default;
    opacity: 1;
  }
  .texto {
    white-space: pre-line;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  @media (max-width: 1100px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 560px) {
    .vivo {
      flex-wrap: wrap;
    }
    .vivo .bt {
      width: 100%;
    }
  }
</style>
