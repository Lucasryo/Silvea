<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { temVoz } from '../atendimento/voz.svelte';
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe, idadeDe } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Lista, PacienteCurto } from '../nucleo/tipos';
  import type { Quem } from '../pergunta/quem';
  import Icone from '../pecas/Icone.svelte';
  import { casa } from '../menu/frase';
  import { completa, LACUNA, temLacuna, type Atalho } from './atalhos';
  import { conversa } from './conversa.svelte';
  import { sai } from './envio';
  import { jeito } from './jeito.svelte';

  /**
   * A caixa de escrever e falar. Enter manda; o que foi dito em voz alta vai sozinho quando a pessoa para. Com `@` ela
   * aponta a pessoa certa entre as de mesmo nome, com `/` ela
   * vira a lista de atalhos, e a seta para cima traz a última frase.
   */
  let texto = $state('');
  const { convite, onmanda, onroda, onatalhos, embaixo = false }: { convite: string; onmanda: (t: string, apontados: Quem[]) => void; /** `espera`: ninguém escreveu nada agora, então o cartão pede o toque. */ onroda: (passos: string[], espera: boolean) => void; onatalhos: () => void; /** A lista abre para baixo, onde há lugar. */ embaixo?: boolean } = $props();
  let falando = $state('');
  let campo = $state<HTMLTextAreaElement>();
  let caixa = $state<HTMLElement>();
  /** Quantas vezes a seta do botão já subiu. */
  let idas = $state(0);
  let fala = $state<{ aperta: () => void; solta: () => void }>();
  /** Quem começou a escrever e completou falando confere antes de mandar. */
  let soVoz = false;
  const mouse = matchMedia('(hover: hover)').matches;
  export const foca = (): void => campo?.focus({ preventScroll: true });
  /** Põe a frase na caixa com a lacuna já escolhida: é só escrever por cima. */
  export function poe(t: string): void {
    texto = t;
    void tick().then(() => {
      foca();
      const i = t.indexOf('___');
      if (i >= 0) campo?.setSelectionRange(i, i + 3);
    });
  }
  /** Um atalho de vários pedidos com lacuna: a caixa pede só o que falta, uma vez. */
  let falta = $state.raw<Atalho | null>(null);
  export function usa(a: Atalho): void {
    texto = '';
    if (conversa.indo) return;
    if (!temLacuna(a.passos)) onroda(a.passos, true);
    else if (a.passos.length === 1) poe(a.passos[0]!.replace(LACUNA, conversa.pessoa?.nome ?? LACUNA));
    else {
      falta = a;
      texto = conversa.pessoa?.nome ?? '';
      foca();
    }
  }
  /* A lista do `/`. */
  let nao = $state('');
  const atalhos = $derived(!falta && texto.startsWith('/') && nao !== texto ? [...jeito.v.atalhos, ...conversa.prontos].filter((a) => casa(a.nome, texto.slice(1))) : null);
  /* Quem se aponta com `@`. Sem letra nenhuma, são as pessoas de hoje. */
  interface Achado extends Quem { sub: string }
  let arroba = $state.raw<{ de: number; ate: number; q: string } | null>(null);
  let gente = $state.raw<Achado[] | null>(null);
  let apontados = $state.raw<Quem[]>([]);
  const ditos = $derived(apontados.filter((q) => texto.includes(q.nome)));
  /** Quem já foi embora fica no fim. */
  const ja = (x: { situacao: string }): number => Number(['finalizado', 'faltou'].includes(x.situacao));
  function olhaArroba(): void {
    const ate = campo?.selectionStart ?? texto.length;
    const m = sessao.pode('VerFichaPaciente') ? /(?:^|\s)@([\p{L}][\p{L}' -]{0,30})?$/u.exec(texto.slice(0, ate)) : null;
    const q = m?.[1] ?? '';
    arroba = m && nao !== `@${q}` ? { de: ate - q.length - 1, ate, q } : null;
    if (!arroba) gente = null;
  }
  $effect(() => {
    const q = arroba?.q.trim();
    if (q === undefined) return;
    if (!q) {
      const dia = agenda.doDia(sessao.hoje).filter((x) => x.situacao !== 'cancelado').sort((a, b) => ja(a) - ja(b) || a.inicio.localeCompare(b.inicio));
      gente = [...new Map(dia.map((x) => [x.paciente.id, { id: x.paciente.id, nome: x.paciente.nome, sub: `hoje às ${horaDe(x.inicio, sessao.fuso)}` }])).values()].slice(0, 6);
      return;
    }
    let vale = true;
    const espera = setTimeout(() => {
      le<Lista<PacienteCurto>>(`/pacientes?busca=${encodeURIComponent(q)}`).then((r) => {
        if (vale) gente = r.itens.slice(0, 6).map((x) => ({ id: x.id, nome: x.nome_social ?? x.nome, sub: [idadeDe(x, sessao.hoje), x.convenio].filter(Boolean).join(', ') }));
      }, () => vale && (gente = []));
    }, 140);
    return () => {
      vale = false;
      clearTimeout(espera);
    };
  });
  function aponta(q: Achado): void {
    if (!arroba) return;
    const antes = `${texto.slice(0, arroba.de)}${q.nome}`, depois = texto.slice(arroba.ate);
    texto = `${antes}${/^[\s,.;?!]/.test(depois) ? '' : ' '}${depois}`;
    apontados = [...apontados.filter((x) => x.id !== q.id), { id: q.id, nome: q.nome }];
    arroba = gente = null;
    const onde = antes.length + 1;
    void tick().then(() => { foca(); campo?.setSelectionRange(onde, onde); });
  }
  /** O nome achado, com o pedaço que a pessoa escreveu em destaque. */
  function parte(nome: string): [string, string, string] {
    const q = semAcento(arroba?.q.trim() ?? ''), i = q ? semAcento(nome).indexOf(q) : -1;
    return i < 0 || semAcento(nome).length !== nome.length ? [nome, '', ''] : [nome.slice(0, i), nome.slice(i, i + q.length), nome.slice(i + q.length)];
  }
  /** As duas listas andam igual: seta, Enter e Esc. */
  interface Opcao { id: string; vai: () => void }
  const lista = $derived<Opcao[] | null>(atalhos ? [...atalhos.map((a) => ({ id: a.id, vai: () => escolhe(a) })), { id: 'novo', vai: () => escolhe(undefined) }] : arroba && gente?.length ? gente.map((q) => ({ id: q.id, vai: () => aponta(q) })) : null);
  let vez = $state(0);
  const id = $props.id();
  function tecla(e: KeyboardEvent): void {
    if (e.isComposing) return;
    if (lista) {
      const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
      const total = lista.length;
      if (d) vez = (vez + d + total) % total;
      else if (e.key === 'Escape') {
        nao = arroba ? `@${arroba.q}` : texto;
        arroba = null;
      }
      else if (e.key === 'Enter' || (e.key === 'Tab' && total > (atalhos ? 1 : 0))) lista[vez]?.vai();
      else return;
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (e.key === 'Escape' && conversa.naIa) {
      e.preventDefault();
      conversa.para();
    } else if (e.key === 'Escape' && falta) {
      e.preventDefault();
      falta = null;
      texto = '';
    } else if (e.key === 'ArrowUp' && !texto && !falta && conversa.ultima) {
      e.preventDefault();
      poe(conversa.ultima);
    } else if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      manda();
    }
  }
  function escolhe(a: Atalho | undefined): void {
    texto = '';
    if (a) usa(a);
    else onatalhos();
  }
  function manda(): void {
    const t = texto.trim();
    if (!t || conversa.indo) return;
    if (lista) return lista[vez]?.vai();
    idas++;
    sai(campo, caixa);
    if (falta) {
      const passos = completa(falta.passos, t);
      falta = null;
      texto = '';
      return onroda(passos, false);
    }
    const dela = ditos;
    texto = '';
    apontados = [];
    soVoz = false;
    // Escolher alguém deixa um espaço depois do nome: antes do ponto ele sobra.
    onmanda(dela.length ? t.replace(/ +([?!.,;:])/g, '$1') : t, dela);
    foca();
  }
  function dita(t: string): void {
    if (!texto.trim()) soVoz = true;
    texto = [texto.trim(), t.trim()].filter(Boolean).join(' ').replace(/[.]$/, '');
  }
  // A caixa cresce com o texto, até seis linhas.
  $effect(() => {
    void texto;
    if (!campo) return;
    campo.style.height = 'auto';
    campo.style.height = `${Math.min(campo.scrollHeight, 150)}px`;
  });
  onMount(() => void (mouse && foca()));
</script>

<svelte:window
  onkeydowncapture={(e) => {
    if (!fala || !e.altKey || e.ctrlKey || e.metaKey || e.code !== 'KeyV' || document.querySelector('dialog[open]')) return;
    e.preventDefault();
    if (!e.repeat) fala.aperta();
  }}
  onkeyup={(e) => (e.code === 'KeyV' || e.key === 'Alt') && fala?.solta()}
/>
<form bind:this={caixa} onsubmit={(e) => { e.preventDefault(); manda(); }}>
  {#if atalhos}
    <div class={['lista', 'surge', { embaixo }]} id="{id}-l" role="listbox" aria-label="Atalhos">
      {#each atalhos as a, i (a.id)}
        <button type="button" role="option" id="{id}-{i}" tabindex="-1" aria-selected={vez === i} onpointermove={() => (vez = i)} onpointerdown={(e) => e.preventDefault()} onclick={() => escolhe(a)}><b>{a.nome}</b><span class="corta">{a.passos.join(', ').replaceAll(LACUNA, '...')}</span></button>
      {/each}
      <button type="button" role="option" id="{id}-{atalhos.length}" tabindex="-1" aria-selected={vez === atalhos.length} onpointermove={() => (vez = atalhos.length)} onpointerdown={(e) => e.preventDefault()} onclick={() => escolhe(undefined)}><b>{atalhos.length ? 'Criar ou mudar atalhos' : 'Nenhum com esse nome. Criar atalho'}</b></button>
    </div>
  {:else if arroba && gente}
    {#if gente.length}
      <div class={['lista', 'surge', { embaixo }]} id="{id}-l" role="listbox" aria-label={pal.Uns}>
        {#each gente as q, i (q.id)}
          {const [a, b, c] = $derived(parte(q.nome))}
          <button type="button" role="option" id="{id}-{i}" tabindex="-1" aria-selected={vez === i} onpointermove={() => (vez = i)} onpointerdown={(e) => e.preventDefault()} onclick={() => aponta(q)}><b class="corta">{a}<mark>{b}</mark>{c}</b><span class="corta">{q.sub}</span></button>
        {/each}
      </div>
    {:else}<p class={['lista', 'surge', 'ninguem', { embaixo }]} role="status">{arroba.q ? 'Ninguém com esse nome.' : 'Escreva o nome.'}</p>{/if}
  {/if}
  {#if falta}<p class="sobre surge"><span class="cresce"><b>{falta.nome}</b>{#each falta.passos as p, i (i)}<span class="vai-ser">{#each p.split(LACUNA) as x, j (j)}{#if j}<mark>{texto.trim() || '...'}</mark>{/if}{x}{/each}</span>{/each}</span><button type="button" class="tira" aria-label="Deixar o atalho" onclick={() => { falta = null; texto = ''; foca(); }}><Icone nome="x" /></button></p>
  {:else if ditos.length}<p class="sobre surge">Falando de {ditos.map((q) => q.nome).join(' e ')}</p>
  {:else if conversa.pessoa}<p class="sobre surge">Falando de {conversa.pessoa.nome}<button type="button" class="tira" aria-label="Parar de falar de {conversa.pessoa.nome}" onclick={() => { conversa.pessoa = null; foca(); }}><Icone nome="x" /></button></p>{/if}
  <textarea bind:this={campo} bind:value={texto} rows="1" maxlength="600" aria-label="Peça ou pergunte" placeholder={falando || (falta ? 'Escreva o que falta' : convite)}
    aria-controls={lista ? `${id}-l` : undefined} aria-autocomplete="list" aria-activedescendant={lista ? `${id}-${vez}` : undefined}
    oninput={() => { soVoz = false; vez = 0; nao = ''; olhaArroba(); }} onclick={olhaArroba} onkeydown={tecla}></textarea>
  {#if temVoz && sessao.tem('ditado')}{#await import('../faz/Fala.svelte') then { default: Fala }}<Fala bind:this={fala} ondito={dita} onvindo={(x) => (falando = x)} onfim={() => soVoz && manda()} />{/await}{/if}
  {#if conversa.naIa}<button type="button" class="bt surge" onclick={() => { conversa.para(); foca(); }}>Parar</button>
  {:else}<button class="bt tinta so vai" aria-label="Mandar" disabled={!texto.trim() || conversa.indo}>{#key idas}<span class={{ foi: idas }}><Icone nome="sobe" /></span>{/key}</button>{/if}
</form>
<style>
  form {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 6px 8px;
    padding: 9px 10px 9px 22px;
    border: 1px solid var(--linha-forte);
    border-radius: 28px;
    background: var(--papel);
    box-shadow: var(--sombra);
    transition: border-color 200ms, box-shadow 200ms;
  }
  form:hover {
    border-color: var(--tinta-3);
  }
  form:focus-within {
    border-color: var(--cor-funda);
    box-shadow: 0 0 0 3px var(--suave), var(--sombra);
  }
  form :global(.bt) {
    min-height: max(38px, var(--alvo));
    border-radius: 999px;
  }
  .vai {
    width: 38px;
    height: 38px;
    min-height: 38px;
    overflow: hidden;
  }
  .vai span {
    display: grid;
  }
  /* A seta sai por cima e outra chega por baixo: a frase foi. */
  .foi {
    animation: foi 420ms var(--curva);
  }
  @keyframes foi {
    0% {
      transform: none;
      animation-timing-function: ease-in;
    }
    32% {
      transform: translateY(-30px);
    }
    33% {
      transform: translateY(30px);
      animation-timing-function: cubic-bezier(0.22, 1, 0.36, 1);
    }
  }
  .sobre {
    display: flex;
    flex: 1 1 100%;
    align-items: center;
    min-width: 0;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .vai-ser {
    display: block;
    line-height: 1.6;
  }
  .vai-ser mark {
    background: none;
    border-bottom: 1.5px dashed var(--cor-funda);
    color: var(--tinta);
    font-weight: 600;
  }
  .lista {
    position: absolute;
    right: 0;
    bottom: calc(100% + 8px);
    left: 0;
    z-index: 6;
    max-height: min(320px, 44dvh);
    padding: 6px;
    overflow-y: auto;
    border: 1px solid var(--linha);
    border-radius: 20px;
    background: var(--papel);
    box-shadow: var(--sombra-alta);
  }
  .lista.embaixo {
    top: calc(100% + 8px);
    bottom: auto;
  }
  .lista button {
    display: flex;
    align-items: baseline;
    gap: 12px;
    width: 100%;
    min-height: max(40px, var(--alvo));
    padding: 10px 14px;
    border-radius: 14px;
    text-align: left;
  }
  .lista button[aria-selected='true'] {
    background: var(--suave);
  }
  .lista b {
    flex: none;
    max-width: 100%;
    font-weight: 600;
  }
  .lista mark {
    background: none;
    box-shadow: inset 0 -2px var(--cor);
    color: inherit;
  }
  .ninguem {
    padding: 14px 20px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .lista span.corta {
    min-width: 0;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .tira {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: 26px;
    color: var(--tinta-3);
  }
  textarea {
    flex: 1 1 0;
    min-width: 0;
    min-height: 38px;
    padding: 8px 0;
    border: 0;
    outline: 0;
    background: none;
    font: inherit;
    font-size: max(var(--campo), 16px);
    line-height: 22px;
    resize: none;
  }
  textarea::placeholder {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--tinta-3);
  }
  /* No dedo a caixa e o Falar têm 44, como todo alvo. */
  @media (pointer: coarse) {
    textarea {
      min-height: 44px;
      padding-block: 11px;
    }
  }
  @media (hover: none) {
    .tira {
      height: 40px;
    }
    .vai {
      width: 44px;
      height: 44px;
    }
  }
</style>
