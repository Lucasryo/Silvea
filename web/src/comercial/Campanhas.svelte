<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem as Ponto } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { paraQuem, PUBLICOS } from './regra';
  import type { Campanha, Previa, Publico } from './tipos';

  /** Escolhe o motivo, confere quem recebe e prepara. A recepção aprova cada mensagem: nada sai sozinho. */
  const fonte = new Fonte<{ itens: Campanha[] }>(() => le('/campanhas'));
  onMount(() => {
    void fonte.busca();
    return vigia(['campanha', 'mensagem'], () => void fonte.busca());
  });
  let pop = $state<{ c: Campanha | null; de: Ponto } | null>(null);
  let f = $state<{ id: string; versao?: number; nome: string; publico: Publico; dias: number; texto: string }>({ id: '', nome: '', publico: 'sumiu', dias: 180, texto: '' });
  let previa = $state.raw<Previa | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let guardado = '';
  let t: ReturnType<typeof setTimeout> | undefined;
  const situacao = { rascunho: 'Rascunho', preparada: pal.sozinho ? 'Na fila para mandar' : 'Na fila da recepção', encerrada: 'Encerrada' } as const;
  const publico = $derived(PUBLICOS.find((p) => p.v === f.publico)!);

  function abre(c: Campanha | null, de: Ponto): void {
    const p = PUBLICOS[1]!;
    f = c ? { id: c.id, versao: c.versao, nome: c.nome, publico: c.publico, dias: c.dias, texto: c.texto } : { id: uuid7(), nome: p.t, publico: p.v, dias: 180, texto: p.texto };
    previa = null;
    erro = '';
    guardado = '';
    pop = { c, de };
    confere();
  }
  function escolhe(v: Publico): void {
    const p = PUBLICOS.find((x) => x.v === v)!;
    if (PUBLICOS.some((x) => x.texto === f.texto)) f.texto = p.texto;
    if (PUBLICOS.some((x) => x.t === f.nome)) f.nome = p.t;
    f.publico = v;
    f.dias = p.dias[1]!;
    confere();
  }
  /** Guarda o rascunho e pergunta ao servidor quem receberia. Espera a pessoa parar de escrever. */
  function confere(): void {
    clearTimeout(t);
    t = setTimeout(() => void guarda(), 600);
  }
  async function guarda(): Promise<void> {
    const corpo = { nome: f.nome.trim(), publico: f.publico, dias: f.dias, texto: f.texto.trim() };
    if (!corpo.nome || corpo.texto.length < 5) return;
    try {
      if (JSON.stringify(corpo) !== guardado) {
        const c = await pede<Campanha>('PUT', `/campanhas/${f.id}`, { ...corpo, versao: f.versao });
        f.versao = c.versao;
        guardado = JSON.stringify(corpo);
      }
      previa = await le<Previa>(`/campanhas/${f.id}/previa`);
      erro = '';
      void fonte.busca();
    } catch (e) {
      erro = recado(e);
    }
  }
  async function prepara(fecha: () => void): Promise<void> {
    clearTimeout(t);
    indo = true;
    await guarda();
    if (!erro) {
      try {
        const c = await pede<Campanha>('POST', `/campanhas/${f.id}/preparar`, { versao: f.versao });
        fecha();
        avisos.mostra(`${plural(c.na_fila, 'mensagem foi', 'mensagens foram')} para a fila${pal.sozinho ? '' : ' da recepção'}.`, () => void recolhe(c));
        void fonte.busca();
      } catch (e) {
        erro = recado(e);
      }
    }
    indo = false;
  }
  async function recolhe(c: Campanha): Promise<void> {
    try {
      await pede('POST', `/campanhas/${c.id}/recolher`, { versao: c.versao });
      avisos.mostra('Recolhida. O que ainda não tinha saído não sai mais.');
      void fonte.busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const conta = $derived(previa ? [
    { t: 'cabem neste motivo', n: previa.publico },
    { t: 'não autorizaram receber', n: -previa.sem_permissao },
    { t: 'sem telefone', n: -previa.sem_telefone },
    { t: 'receberam há pouco', n: -previa.receberam_ha_pouco },
    { t: 'ficam para a próxima', n: -previa.ficam_para_depois },
  ].filter((x) => x.n) : []);
</script>

<div class="linha larga"><p class="apoio">Só recebe quem disse sim. A recepção confere cada mensagem antes de sair.</p><button class="bt tinta" onclick={(e) => abre(null, origemDe(e))}>Nova campanha</button></div>
{#if fonte.erro}<p class="erro" role="alert">{fonte.erro} <button class="bt link" onclick={fonte.busca}>Tentar de novo</button></p>{/if}
{#if fonte.dado?.itens.length}
  <div class="rola"><table class="tabela">
    <thead><tr><th>Campanha</th><th>Para quem</th><th>Situação</th><th class="n">Saíram</th><th class="n">Marcaram</th><th><span class="so-leitor">Ação</span></th></tr></thead>
    <tbody>
      {#each fonte.dado.itens as c (c.id)}
        <tr><td><b>{c.nome}</b><small>{c.preparada_em ? `Preparada em ${diaCurto(partes(c.preparada_em, sessao.fuso).dia)}` : `Criada em ${diaCurto(partes(c.criada_em, sessao.fuso).dia)}`}</small></td>
          <td class="quem">{paraQuem(c)}</td><td><span class={['etiqueta', { atencao: c.situacao === 'preparada', feito: c.situacao === 'encerrada' }]}>{situacao[c.situacao]}</span></td>
          <td class="n">{c.enviadas}{c.na_fila ? ` de ${c.enviadas + c.na_fila}` : ''}</td><td class="n"><b>{c.marcaram || (c.enviadas ? 0 : '')}</b></td>
          <td class="acao">{#if c.situacao === 'rascunho'}<button class="bt" onclick={(e) => abre(c, origemDe(e))}>Continuar</button>{:else if c.situacao === 'preparada' && c.na_fila}<button class="bt solto" onclick={() => recolhe(c)}>Recolher</button>{/if}</td></tr>
      {/each}
    </tbody>
  </table></div>
{:else if fonte.dado}<Vazio titulo="Nenhuma campanha ainda" texto="Quem não volta há seis meses é o melhor começo: já conhece a clínica." ><button class="bt" onclick={(e) => abre(null, origemDe(e))}>Ver quem são</button></Vazio>{/if}

{#if pop}
  <Pop capa="aviso" titulo={pop.c ? pop.c.nome : 'Nova campanha'} tipo="centro" largura={480} de={pop.de} onfecha={() => { clearTimeout(t); pop = null; }}>
    {#snippet children(fecha)}
      <div class="pilha">
        <fieldset><legend>Por que falar com a pessoa</legend>{#each PUBLICOS as p (p.v)}<label class={{ vez: f.publico === p.v }}><input type="radio" name="publico" checked={f.publico === p.v} onchange={() => escolhe(p.v)} /><span><b>{p.t}</b><small>{p.diz}</small></span></label>{/each}</fieldset>
        <div class="linha" role="group" aria-label={f.publico === 'aniversario' ? 'Nos próximos' : 'Há mais de'}><span class="apoio">{f.publico === 'aniversario' ? 'Nos próximos' : 'Há mais de'}</span>{#each publico.dias as d (d)}<button class={['bt', { solto: f.dias !== d }]} aria-pressed={f.dias === d} onclick={() => { f.dias = d; confere(); }}>{d} dias</button>{/each}</div>
        <label class="campo"><span>Mensagem</span><textarea class="entrada" rows="4" maxlength="600" bind:value={f.texto} oninput={confere}></textarea><small>{'{nome}'} vira o primeiro nome. Como sair da lista entra no fim, sempre.</small></label>
        {#if previa}
          <section class="bandeja surge" aria-live="polite"><header>Quem recebe</header><div class="miolo">
            <p class="valor">{previa.vao_receber} <small>{previa.vao_receber === 1 ? 'pessoa' : 'pessoas'}</small></p>
            <ul>{#each conta as x (x.t)}<li><span>{x.t}</span><b>{x.n}</b></li>{/each}</ul>
            {#if previa.exemplo}<p class="fala">{previa.exemplo}</p>{/if}
          </div></section>
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={indo || !previa?.vao_receber} onclick={() => prepara(fecha)}>{previa?.vao_receber ? `Mandar ${previa.vao_receber} para a recepção aprovar` : 'Ninguém para receber'}</button>
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .rola {
    overflow-x: auto;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .quem {
    min-width: 150px;
  }
  .n {
    text-align: right;
  }
  .acao {
    width: 1%;
    text-align: right;
  }
  fieldset {
    display: grid;
    margin: 0;
    padding: 0;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  legend {
    float: left;
    padding: 9px 14px;
    background: var(--nevoa);
    font-size: 13px;
    font-weight: 550;
  }
  fieldset label {
    clear: both;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 14px;
    border-top: 1px solid var(--linha);
    cursor: pointer;
  }
  fieldset label.vez {
    background: var(--suave);
  }
  input[type='radio'] {
    width: 16px;
    height: 16px;
    accent-color: var(--cor);
  }
  ul {
    display: grid;
    gap: 3px;
    margin: 8px 0 12px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  li {
    display: flex;
    justify-content: space-between;
  }
  .fala {
    padding: 11px 13px;
    border-radius: 12px 12px 12px 4px;
    background: var(--suave);
    font-size: 13px;
    white-space: pre-line;
  }
</style>
