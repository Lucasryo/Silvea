<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { diaDaSemana, duracao, instante, SEMANA, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso, Dia, Id, Instante } from '../nucleo/tipos';
  import Passo from '../pecas/Passo.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { umTab } from '../pecas/umtab';
  import Datas, { type Data } from './Datas.svelte';
  import { CADA, chaveDe, datas, falaRegra, impede, MAIOR, type Cada, type Ponto } from './serie';

  /** "Repete toda semana", dentro de Marcar. Devolve as datas já conferidas, ou nada enquanto é uma vez só. */
  export interface Serie { inicios: Instante[]; presas: number; lendo: boolean; fala: string }
  interface Props { prof: Id; tipo: Id; sala: Id | null; aparelho: Id; dur: number; dia: Dia; min: number; ja?: boolean | undefined; /** O nome do serviço, quando ele é o de quem vem pela primeira vez. */ primeira?: string; /** O serviço da segunda vez em diante. */ segue?: { tipo: Id; nome: string; dur: number; preco?: string } | null; oniguais?: ((v: boolean) => void) | undefined; onmuda: (s: Serie | null) => void }
  const { prof, tipo, sala, aparelho, dur, dia, min, ja, primeira = '', segue = null, oniguais, onmuda }: Props = $props();
  /** A série não entrou porque alguém marcou antes: confere de novo. */
  export const confere = (): void => void vez++;

  // svelte-ignore state_referenced_locally
  let cada = $state<Cada | 0>(ja ? 1 : 0);
  let quais = $state<number[] | null>(null);
  let vezes = $state(10);
  let ate = $state<Dia | null>(null);
  const puladas = new SvelteSet<Dia>();
  const trocas = new SvelteMap<string, Instante>();
  const pontos = new SvelteMap<Instante, Ponto>();
  let lendo = $state(false);
  /** Sobe quando a agenda mexeu por baixo: a outra recepção pode ter pegado uma destas datas. */
  let vez = $state(0);
  $effect(() => aoVivo.ouve('compromisso', (d) => { if (cada && (d as Compromisso).profissional_id === prof) vez++; }));
  $effect(() => aoVivo.ouve('recarregue', () => { if (cada) vez++; }));
  let erro = $state('');

  const dias = $derived(quais ?? [diaDaSemana(dia)]);
  const regra = $derived({ dias, cada: cada || 1, vezes, ate });
  const itens = $derived<Data[]>(cada ? datas(dia, regra, puladas).map((d) => ({ chave: d, inicio: trocas.get(d) ?? instante(d, min, sessao.fuso), trocada: trocas.has(d) })) : []);
  const inicios = $derived([...new Set(itens.map((x) => x.inicio))].sort());
  /** A primeira data é a do serviço escolhido. As outras seguem com o que vem depois, no tempo dele. */
  const vestidos = $derived(segue ? itens.map((x) => (x.inicio === inicios[0] ? x : { ...x, tipo: segue.tipo, dur: segue.dur })) : itens);
  const outras = $derived(inicios.length - 1);
  const presas = $derived(itens.filter((x) => impede(pontos.get(x.inicio))));

  // Mudou com quem, a hora ou a duração: a troca feita para a hora antiga não vale mais.
  $effect(() => {
    void [prof, tipo, dur, min, sala, aparelho, segue?.tipo];
    untrack(() => {
      trocas.clear();
      pontos.clear();
    });
  });
  $effect(() => {
    void vez;
    if (!cada) return;
    const quer = inicios;
    const corpo = { profissional_id: prof, tipo_id: tipo, ...(segue && { depois_tipo_id: segue.tipo }), duracao_min: dur, sala_id: sala, ...(aparelho && { equipamento_id: aparelho }), inicios: quer };
    if (!quer.length || !tipo) return;
    lendo = true;
    let vale = true;
    const t = setTimeout(() => {
      pede<{ itens: Ponto[] }>('POST', '/agenda/series/ver', corpo).then(
        (r) => {
          if (!vale) return;
          erro = '';
          // O servidor escreve a hora do jeito dele: a chave é a daqui.
          r.itens.forEach((p) => pontos.set(chaveDe(p.inicio), p));
          lendo = false;
        },
        (e: unknown) => {
          if (!vale) return;
          lendo = false;
          if (!ehErro(e, 'sem_sessao')) erro = recado(e);
        },
      );
    }, 220);
    return () => {
      vale = false;
      clearTimeout(t);
    };
  });
  $effect(() => onmuda(cada ? { inicios, presas: presas.length, lendo: lendo || !inicios.every((i) => pontos.has(i)), fala: falaRegra(regra, min) } : null));

  let corpo = $state<HTMLElement>();
  /** As datas nascem embaixo: a janela rola até elas, senão a pessoa não vê o que mudou. */
  async function escolhe(v: Cada): Promise<void> {
    const nova = !cada;
    cada = v;
    if (!nova) return;
    await tick();
    corpo?.scrollIntoView({ block: 'start', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  function alterna(d: number): void {
    const v = dias.includes(d) ? dias.filter((x) => x !== d) : [...dias, d];
    if (v.length) quais = v;
  }
  const resumo = $derived(lendo && !pontos.size ? 'Conferindo as datas' : presas.length ? `${plural(itens.length, 'data', 'datas')}. ${presas.length === 1 ? 'Uma pede' : `${presas.length} pedem`} outra escolha.` : `${plural(itens.length, 'data livre', 'datas livres')}, ${falaRegra(regra, min)}.`);
</script>

<fieldset class="repete">
  <legend class="rotulo">Repete</legend>
  <div class="vez" role="group" aria-label="De quanto em quanto tempo" {@attach umTab}>
    <button type="button" class="pilula" aria-pressed={!cada} onclick={() => (cada = 0)}>Só esta vez</button>
    {#each CADA as c (c.v)}<button type="button" class="pilula" aria-pressed={cada === c.v} onclick={() => escolhe(c.v)}>{c.t}</button>{/each}
  </div>
  {#if cada}
    <div class="regra" bind:this={corpo}>
      <div class="semana" role="group" aria-label="Dias da semana" {@attach umTab}>
        {#each [1, 2, 3, 4, 5, 6, 0] as d (d)}<button type="button" class="pilula" aria-label={SEMANA[d]} aria-pressed={dias.includes(d)} onclick={() => alterna(d)}>{SEMANA[d]!.slice(0, 3)}</button>{/each}
      </div>
      <div class="fim">
        <Segmento nome="Quando termina" opcoes={[{ v: 'vezes', t: 'Vezes' }, { v: 'ate', t: 'Até o dia' }]} valor={ate ? 'ate' : 'vezes'} onmuda={(v) => (ate = v === 'ate' ? somaDias(dia, 84) : null)} />
        {#if ate}<input class="entrada" type="date" aria-label="Até que dia" min={somaDias(dia, 7)} bind:value={() => ate ?? '', (v) => { if (v) ate = v; }} />
        {:else}<Passo nome="Quantas vezes" texto="{vezes} vezes" onmenos={() => vezes--} onmais={() => vezes++} menos={vezes > 2} mais={vezes < MAIOR} />{/if}
      </div>
      <p class={['resumo', { chama: presas.length }]} role="status">{resumo}</p>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if primeira && outras > 0}
        <div class="so-uma linha quebra">
          <p class="cresce" role="status">{#if segue}Só a primeira é <b>{primeira}</b>. {outras === 1 ? 'A outra entra' : `As outras ${outras} entram`} como <b>{segue.nome}</b>, {[duracao(segue.dur), segue.preco].filter(Boolean).join(', ')}.{:else}As {inicios.length} datas entram como <b>{primeira}</b>.{oniguais ? '' : ' Para mudar, escolha outro serviço ali em cima.'}{/if}</p>
          {#if oniguais}<button type="button" class="bt" onclick={() => oniguais(Boolean(segue))}>{segue ? 'Deixar todas iguais' : 'Só a primeira'}</button>{/if}
        </div>
      {/if}
      <Datas itens={vestidos} {pontos} {prof} {tipo} {dur} ontroca={(c, i) => { if (i) trocas.set(c, chaveDe(i)); else trocas.delete(c); }} onpula={(c) => { trocas.delete(c); puladas.add(c); }} />
      {#if puladas.size}<button type="button" class="bt solto" onclick={() => puladas.clear()}>{puladas.size === 1 ? 'Uma data pulada' : `${puladas.size} datas puladas`}. Trazer de volta</button>{/if}
    </div>
  {/if}
</fieldset>

<style>
  .vez {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
    margin-top: 6px;
  }
  .vez .pilula {
    text-align: center;
  }
  .regra {
    display: grid;
    gap: 12px;
    margin-top: 12px;
    scroll-margin-top: 12px;
    animation: sobe 260ms var(--curva);
  }
  .semana {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 6px;
  }
  .semana .pilula {
    min-width: 0;
    padding: 0;
    text-align: center;
  }
  .fim {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 10px;
    align-items: center;
  }
  .so-uma {
    gap: 6px 10px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .so-uma p {
    flex-basis: 180px;
  }
  .so-uma b {
    color: var(--tinta);
    font-weight: 550;
  }
  .resumo {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .chama {
    color: var(--atencao);
    font-weight: 550;
  }
</style>
