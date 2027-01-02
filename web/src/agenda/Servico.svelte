<script lang="ts">
  import { tick } from 'svelte';
  import type { Id } from '../nucleo/tipos';
  import { andou } from '../pecas/lugar';
  import { umTab } from '../pecas/umtab';
  import { agenda } from './estado.svelte';
  import { acha, agrupa, CABEM, dizPreco, dizTudo, opcoes, semRepetir, type Opcao, type Precos } from './servico';

  /**
   * O serviço pelo nome. Poucos ficam à vista, um botão cada. Muitos viram um campo: escrever "gastro" mostra quem faz,
   * em quanto tempo e por quanto, e um toque escolhe o serviço e a pessoa juntos.
   */
  interface Props {
    /** Vazio é qualquer pessoa. */
    prof: Id | '';
    tipo: Id | '';
    precos: Precos | null;
    onescolhe: (tipo: Id, prof: Id | '') => void;
    /** Só o que esta pessoa faz: trocar de pessoa é mudar o horário de lugar. */
    so?: boolean;
    /** Os serviços que valem, quando não é a agenda quem diz. */
    lista?: Opcao[];
    /** Por que está sem nada escolhido. */
    aviso?: string;
  }
  const { prof, tipo, precos, onescolhe, so = false, lista: dados, aviso = '' }: Props = $props();
  const id = $props.id();
  const todos = $derived(dados ?? opcoes(so ? agenda.profissionais.filter((p) => p.id === prof) : agenda.profissionais, agenda.tipos));
  const dele = $derived(acha(todos, '', prof));
  /** O que só outra pessoa faz: também se oferece, com o nome dela. */
  const outros = $derived(prof ? semRepetir(todos.filter((o) => !dele.some((d) => d.tipo === o.tipo))) : []);
  const muitos = $derived(dele.length > CABEM);
  const cabem = $derived(dele.length + outros.length <= CABEM);
  const escolhido = $derived(dele.find((o) => o.tipo === tipo));
  /** O serviço de agora saiu de uso, ou a pessoa deixou de fazer: continua com nome. */
  const orfao = $derived(tipo && !escolhido ? agenda.nomeTipo(tipo) : '');
  const curto = $derived(agenda.prof(prof || null)?.curto ?? '');

  let abriu = $state(false);
  const procura = $derived(abriu || (muitos && !escolhido && !orfao));
  let texto = $state('');
  let vez = $state(0);
  let campo = $state<HTMLInputElement>();
  let caixa = $state<HTMLUListElement>();
  let raiz = $state<HTMLElement>();
  const grupos = $derived(agrupa(acha(todos, texto, prof)));
  const lista = $derived(grupos.flatMap((g) => g.itens));
  /** Com um grupo só, o título não separa nada. */
  const titulos = $derived(grupos.length > 1);
  const deQuem = (o: Opcao): string => (prof && o.prof === prof ? '' : prof || texto.trim() ? o.curto : '');
  const abaixo = (o: Opcao): string => [deQuem(o) && `com ${o.curto}`, dizTudo({ ...o, prof: '' }, null)].filter(Boolean).join(', ');

  async function abre(): Promise<void> {
    abriu = true;
    texto = '';
    vez = 0;
    await tick();
    campo?.focus();
  }
  function pega(o: Opcao | undefined): void {
    if (!o) return;
    // Quem escreveu viu com quem é: a escolha leva a pessoa junto.
    const com = prof || texto.trim() ? o.prof : '';
    abriu = false;
    texto = '';
    vez = 0;
    // O campo some com a escolha: o foco segue no serviço escolhido, e o Tab continua dali. Tocar nele de novo não muda nada.
    const aqui = document.activeElement === campo;
    onescolhe(o.tipo, com);
    if (aqui) void tick().then(() => raiz?.querySelector<HTMLElement>('.todos .sim')?.focus({ preventScroll: true }));
  }
  async function anda(d: number): Promise<void> {
    if (!lista.length) return;
    vez = (vez + d + lista.length) % lista.length;
    await tick();
    caixa?.querySelector('.vez')?.scrollIntoView({ block: 'nearest' });
  }
  function tecla(e: KeyboardEvent): void {
    if (e.key === 'ArrowDown') void anda(1);
    else if (e.key === 'ArrowUp') void anda(-1);
    else if (e.key === 'Enter') pega(lista[vez]);
    else if (e.key === 'Escape' && texto) texto = '';
    else if (e.key === 'Escape' && abriu) abriu = false;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<div class="campo" data-mao bind:this={raiz}>
  <div class="alto"><span class="rotulo" id="{id}r">Serviço</span>{#if abriu}<button type="button" class="troca" onclick={() => (abriu = false)}>Voltar</button>{:else if !muitos && outros.length && !cabem}<button type="button" class="troca" onclick={abre}>Outro serviço</button>{/if}</div>
  {#if procura}
    <div class="acha surge">
      <input bind:this={campo} class="entrada" role="combobox" aria-expanded="true" aria-controls="{id}l" aria-autocomplete="list" aria-labelledby="{id}r" aria-activedescendant={lista.length ? `${id}${vez}` : undefined} aria-invalid={aviso ? 'true' : undefined} autocomplete="off" spellcheck="false" placeholder={so ? 'Nome ou especialidade' : 'Nome, especialidade ou quem faz'} bind:value={texto} oninput={() => (vez = 0)} onkeydown={tecla} />
      <ul bind:this={caixa} id="{id}l" role="listbox" tabindex="-1" aria-label="Serviços">
        {#each grupos as g (g.area)}
          {#if titulos}<li class="area" role="presentation">{g.area || 'Geral'}</li>{/if}
          {#each g.itens as o (o.tipo + o.prof)}{const i = $derived(lista.indexOf(o))}{const preco = $derived(dizPreco(precos, o.tipo, prof || texto.trim() ? o.prof : ''))}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li id="{id}{i}" class={['op', { vez: i === vez }]} role="option" aria-selected={o.tipo === tipo && o.prof === prof} onclick={() => pega(o)} onpointermove={(e) => andou(e) && (vez = i)}><span class="cresce"><b>{o.nome}</b><small>{abaixo(o)}</small></span>{#if preco}<em>{preco}</em>{/if}</li>
          {/each}
        {:else}<li class="nada" role="option" aria-selected="false" aria-disabled="true">Nenhum serviço com "{texto.trim()}".</li>{/each}
      </ul>
      {#if !texto.trim() && outros.length}<p class="miudo">{curto} faz estes. Escreva para achar os de outras pessoas.</p>{/if}
    </div>
  {:else if muitos || orfao}
    <div class="um surge"><span class="cresce"><b>{escolhido?.nome ?? orfao}</b><small>{escolhido ? [escolhido.area, dizTudo(escolhido, precos)].filter(Boolean).join(', ') : `${curto} não faz mais`}</small></span><button type="button" class="bt" onclick={abre}>Trocar</button></div>
  {:else}
    <div class="todos" role="group" aria-labelledby="{id}r" {@attach umTab}>
      {#each cabem ? [...dele, ...outros] : dele as o (o.tipo)}{const meu = $derived(!prof || o.prof === prof)}{const sim = $derived(o.tipo === tipo && meu)}
        <button type="button" class={{ sim }} aria-pressed={sim} onclick={() => onescolhe(o.tipo, prof ? o.prof : '')}>{o.nome}<small>{meu ? dizTudo({ ...o, prof }, precos) : `com ${o.curto}`}</small></button>
      {/each}
    </div>
  {/if}
  {#if aviso}<p class="erro" role="alert">{aviso}</p>{/if}
</div>

<style>
  .campo {
    min-width: 0;
  }
  .alto {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .troca {
    position: relative;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
    border-radius: 4px;
  }
  .troca:hover {
    color: var(--tinta);
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  .troca::after {
    content: '';
    position: absolute;
    inset: 50% -8px auto;
    height: var(--alvo);
    translate: 0 -50%;
  }
  .todos {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(146px, 1fr));
    gap: 8px;
  }
  .todos button {
    overflow-wrap: anywhere;
    display: grid;
    align-content: center;
    min-height: 48px;
    padding: 6px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 600;
    text-align: center;
    transition: background-color 180ms, border-color 180ms;
  }
  .todos button:hover {
    background: var(--nevoa);
  }
  .todos .sim,
  .todos .sim:hover {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  small {
    color: var(--tinta-2);
    font-size: 12px;
    font-weight: 450;
    font-variant-numeric: tabular-nums;
  }
  .acha {
    display: grid;
    gap: 6px;
  }
  ul {
    max-height: 312px;
    padding: 5px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    overflow: auto;
    overscroll-behavior: contain;
  }
  .area {
    padding: 10px 9px 4px;
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 550;
  }
  .area:first-child {
    padding-top: 5px;
  }
  .op,
  .um {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .op {
    min-height: 46px;
    padding: 5px 9px;
    border-radius: var(--r-p);
    cursor: pointer;
  }
  .op .cresce,
  .um .cresce {
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  b {
    font-size: 13.5px;
    font-weight: 600;
  }
  em {
    flex: none;
    max-width: 45%;
    font-size: 13px;
    font-style: normal;
    font-weight: 550;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .vez {
    background: var(--suave);
  }
  .nada {
    padding: 10px 9px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .um {
    padding: 9px 9px 9px 13px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--suave);
  }
  .um .bt {
    flex: none;
    background: var(--papel);
  }
</style>
