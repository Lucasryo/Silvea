<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { andou } from '../pecas/lugar';
  import { opcoes, type Opcao } from './opcoes.svelte';

  /**
   * Quem paga: particular ou um dos convênios da clínica. Nunca texto solto, porque é deste vínculo que saem o preço, a
   * senha, o prazo e o extrato. Poucos ficam à vista, num toque; muitos viram uma lista em que se procura.
   */
  interface Props {
    valor: Id | null;
    onmuda: (id: Id | null) => void;
    rotulo?: string;
    /** O nome do escolhido, para quando ele já saiu da lista da clínica. */
    nome?: string | null | undefined;
    /** O que já estava escrito em algum lugar: entra pronto no campo de quem for cadastrar. */
    escrito?: string;
  }
  const { valor, onmuda, rotulo = 'Convênio', nome = null, escrito = '' }: Props = $props();
  const id = $props.id();
  const cria = $derived(sessao.pode('ConfigurarFaturamento'));
  onMount(() => void (opcoes.itens || opcoes.busca()));
  const guardado = $derived(valor && opcoes.itens && !opcoes.itens.some((o) => o.id === valor) ? { id: valor, nome: nome ?? 'Convênio guardado' } : null);
  const lista = $derived<Opcao[]>([...(opcoes.itens ?? []), ...(guardado ? [guardado] : [])]);
  /** Até aqui cabem à vista sem virar parede de botões. */
  const muitos = $derived(lista.length > 6);
  const dele = $derived(lista.find((o) => o.id === valor)?.nome ?? (valor ? (nome ?? '') : 'Particular'));

  let outro = $state(false);
  let novo = $state('');
  let erro = $state('');
  let indo = $state(false);
  let campo = $state<HTMLInputElement>();
  async function cadastra(texto: string): Promise<void> {
    const n = texto.trim();
    if (n.length < 2 || indo) return;
    const ja = lista.find((o) => semAcento(o.nome) === semAcento(n));
    indo = true;
    erro = '';
    try {
      const o = ja ?? (await opcoes.cria(n));
      onmuda(o.id);
      if (!ja) avisos.mostra(`${o.nome} entrou na lista de convênios`);
      outro = aberto = false;
      novo = '';
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  async function abreOutro(): Promise<void> {
    outro = !outro;
    erro = '';
    if (outro && !novo) novo = escrito;
    await tick();
    campo?.focus();
  }

  // Muitos: um campo que procura. O que se escreve só filtra; ao sair sem escolher, volta o que estava.
  let aberto = $state(false);
  let texto = $state('');
  let vez = $state(0);
  let caixa = $state<HTMLUListElement>();
  const achados = $derived.by<{ id: Id | ''; nome: string }[]>(() => {
    const p = semAcento(texto).split(/\s+/).filter(Boolean);
    return [{ id: '' as const, nome: 'Particular' }, ...lista].filter((o) => p.every((x) => semAcento(o.nome).includes(x)));
  });
  const oferece = $derived(cria && texto.trim().length > 1 && !lista.some((o) => semAcento(o.nome) === semAcento(texto)));
  const total = $derived(achados.length + (oferece ? 1 : 0));
  function abre(): void {
    if (aberto) return;
    texto = '';
    aberto = true;
    vez = Math.max(0, achados.findIndex((o) => o.id === (valor ?? '')));
    void mostra();
  }
  const mostra = async (): Promise<void> => {
    await tick();
    caixa?.querySelector('.vez')?.scrollIntoView({ block: 'nearest' });
  };
  function pega(i: number): void {
    const o = achados[i];
    if (!o) return void (oferece && cadastra(texto));
    onmuda(o.id || null);
    aberto = false;
  }
  function tecla(e: KeyboardEvent): void {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (!aberto) abre();
      else if (total) vez = (vez + (e.key === 'ArrowDown' ? 1 : -1) + total) % total;
      void mostra();
    } else if (!aberto) return;
    else if (e.key === 'Enter') pega(vez);
    else if (e.key === 'Escape') aberto = false;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<div class="quem">
  {#if opcoes.itens && !muitos}
    <div class="alto"><span class="rotulo">{rotulo}</span><button type="button" class="outro" aria-expanded={outro} onclick={abreOutro}>{outro ? 'Fechar' : cria ? 'Outro convênio' : 'Não está aqui'}</button></div>
    <Chips nome={rotulo} mostra={false} opcoes={[{ v: '', t: 'Particular' }, ...lista.map((o) => ({ v: o.id, t: o.nome }))]} valor={valor ?? ''} onmuda={(v) => onmuda(v || null)} />
    {#if outro && cria}
      <div class="novo sobe">
        <input bind:this={campo} class="entrada" maxlength="120" autocomplete="off" placeholder="Nome do convênio" aria-label="Nome do novo convênio" bind:value={novo} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void cadastra(novo); } else if (e.key === 'Escape') { e.stopPropagation(); e.preventDefault(); outro = false; } }} />
        <button type="button" class="bt" disabled={indo || novo.trim().length < 2} onclick={() => cadastra(novo)}>Cadastrar</button>
      </div>
    {:else if outro}<p class="apoio sobe" role="status">{pal.sozinho ? 'Quem cuida da clínica cadastra' : 'A gerência cadastra'} o convênio em Serviços e preços. Até lá, deixe como particular.</p>{/if}
  {:else if opcoes.itens}
    <label class="campo"><span>{rotulo}</span>
      <input class={['entrada', { fechado: !aberto }]} role="combobox" aria-expanded={aberto} aria-controls="{id}l" aria-autocomplete="list" aria-activedescendant={aberto && total ? `${id}${vez}` : undefined} autocomplete="off" spellcheck="false" placeholder={dele} value={aberto ? texto : dele} onfocus={abre} onclick={abre} oninput={(e) => { texto = e.currentTarget.value; aberto = true; vez = 0; }} onkeydown={tecla} onblur={() => setTimeout(() => (aberto = false), 150)} />
    </label>
    <!-- Clique demorado: sem isto o campo perde o foco e a lista some antes de o dedo soltar. -->
    <ul bind:this={caixa} id="{id}l" role="listbox" tabindex="-1" aria-label={rotulo} hidden={!aberto} onmousedown={(e) => e.preventDefault()}>
      {#each achados as o, i (o.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id="{id}{i}" role="option" aria-selected={o.id === (valor ?? '')} class={{ vez: i === vez, sim: o.id === (valor ?? '') }} onclick={() => pega(i)} onpointermove={(e) => andou(e) && (vez = i)}>{o.nome}</li>
      {/each}
      {#if oferece}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id="{id}{achados.length}" role="option" aria-selected="false" class={['criar', { vez: vez === achados.length }]} onclick={() => cadastra(texto)} onpointermove={(e) => andou(e) && (vez = achados.length)}>Cadastrar {texto.trim()}</li>
      {:else if !achados.length}<li class="nada" role="option" aria-selected="false" aria-disabled="true">{pal.sozinho ? 'Quem cuida da clínica cadastra' : 'Não está na lista. A gerência cadastra'} em Serviços e preços.</li>{/if}
    </ul>
  {:else}<span class="rotulo">{rotulo}</span>{#if opcoes.erro}<p class="erro" role="alert">{opcoes.erro} <button type="button" class="bt link" onclick={opcoes.busca}>Tentar de novo</button></p>{:else}<span class="vem" aria-hidden="true"></span>{/if}{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</div>

<style>
  .quem {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .alto {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .outro {
    position: relative;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
    border-radius: 4px;
  }
  .outro:hover {
    color: var(--tinta);
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  .outro::after {
    content: '';
    position: absolute;
    inset: 50% -8px auto;
    height: var(--alvo);
    translate: 0 -50%;
  }
  .novo {
    display: flex;
    gap: 8px;
  }
  .novo .entrada {
    flex: 1;
    min-width: 0;
    min-height: var(--alvo);
  }
  .fechado {
    cursor: pointer;
    text-overflow: ellipsis;
  }
  ul {
    max-height: 232px;
    padding: 5px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    box-shadow: 0 8px 24px -12px rgb(20 20 22 / 0.2);
    overflow: auto;
    overscroll-behavior: contain;
    animation: sobe 200ms var(--curva);
  }
  li {
    display: flex;
    align-items: center;
    min-height: var(--alvo);
    padding: 4px 9px;
    border-radius: var(--r-p);
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  .sim {
    font-weight: 600;
  }
  .vez {
    background: var(--suave);
  }
  .criar {
    font-weight: 600;
  }
  .nada {
    color: var(--tinta-2);
    font-size: 13px;
    cursor: default;
  }
  .vem {
    height: var(--alvo);
    border-radius: var(--r);
    background: var(--bandeja);
  }
</style>
