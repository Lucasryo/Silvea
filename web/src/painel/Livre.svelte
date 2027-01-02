<script lang="ts">
  import { noAparelho } from '../nucleo/caixa';
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { abre, contada } from '../areas/legenda.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { le } from '../nucleo/api';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { TELAS } from '../nucleo/telas';
  import { horaDe, somaDias } from '../nucleo/tempo';
  import type { Compromisso, PacienteCurto } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import { comeco } from '../primeiro/chegada.svelte';
  import { clinicaNova } from '../primeiro/nova';
  import { VAZIA, type Casa } from '../primeiro/passos';
  import { cobraOPapel } from '../primeiro/vez';
  import { dizLivre, oQueFalta, proximoDe } from './livre';

  /**
   * O dia vazio de quem atende diz o próximo passo. Em Hoje, quem vem depois e Atender sem hora marcada, que é para outra pessoa. Em Atendimento, a busca já
   * vem aberta: a pessoa e a consulta, dois toques.
   */
  interface Props { atendidos: number; abertas?: number; busca: boolean; indo: string; onabre: (c: Compromisso, de: Origem) => void; onatende: (paciente: string, de: Origem) => void; onprocura: (de: Origem) => void; onnovo: (nome: string, de: Origem) => void }
  const { atendidos, abertas = 0, busca, indo, onabre, onatende, onprocura, onnovo }: Props = $props();
  const meu = $derived(sessao.eu?.usuario.profissional_id);
  // A semana de hoje já está na memória. No sábado e no domingo, quem vem depois está na outra.
  const outra = $derived(somaDias(sessao.hoje, 7));
  // Quando a agenda relê tudo, esta semana sai da memória: aqui ela volta.
  $effect(() => void (agenda.leu(outra) || agenda.traz(outra)));
  const leu = $derived(agenda.leu(sessao.hoje) && agenda.leu(outra));
  const proximo = $derived(proximoDe(agenda.comps.values(), sessao.hoje, meu, sessao.fuso));
  const dele = $derived(proximo?.id);
  $effect(() => abre(dele));
  const diz = $derived(dizLivre({ atendidos, abertas, proximo, hoje: sessao.hoje, fuso: sessao.fuso }));
  const cria = $derived(sessao.pode('EditarPaciente'));

  /** Na clínica sem horário nenhum, o cartão de cima já chama para os primeiros passos: aqui nada disputa com ele. */
  let nova = $state(true);
  let casa = $state.raw<Casa | null>(null);
  const falta = $derived(casa && oQueFalta(casa, cobraOPapel(comeco.v) ? 'dados' : null));
  onMount(async () => {
    nova = await clinicaNova();
    if (nova || busca || !TELAS.find((t) => t.raiz === 'comecar')?.pode()) return;
    // Completa uma vez, este aparelho não pergunta mais.
    const inteira = `silvea.comecou.${sessao.clinica!.id}.inteira`;
    if (noAparelho.le(inteira)) return;
    try {
      const [dados, a, cat] = await Promise.all([le<Casa['dados']>('/clinica/dados'), le<{ itens: Casa['atendem'] }>('/profissionais'), le<{ tipos: Casa['tipos'] }>('/agenda/catalogo')]);
      casa = { ...VAZIA, dados, atendem: a.itens, tipos: cat.tipos };
      if (!oQueFalta(casa)) noAparelho.poe(inteira, '1');
    } catch {
      /* sem resposta não se cobra passo nenhum */
    }
  });
  let caixa: HTMLElement;
  const aqui = (): Origem => { const r = caixa.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: Math.min(r.height, 60) }; };
</script>

<div class="livre surge" bind:this={caixa}>
  {#if leu}<p class="diz" role="status"><b>{diz.titulo}</b><span>{diz.texto}</span></p>{/if}
  {#if proximo}
    <div class="vem">
      <button class="hora" aria-label="Horário das {horaDe(proximo.inicio, sessao.fuso)}, {proximo.paciente.nome}" onclick={(e) => onabre(proximo, origemDe(e))}>{horaDe(proximo.inicio, sessao.fuso)}</button>
      <Rosto nome={proximo.paciente.nome} t={34} />
      <div class="cresce"><b><Pessoa id={proximo.paciente.id} nome={proximo.paciente.nome} /></b><small>{agenda.nomeTipo(proximo.tipo_id)}{contada(proximo.id) ? ` ${contada(proximo.id)}` : ''}{proximo.situacao === 'confirmado' ? ', confirmou' : ''}</small></div>
      {#if busca}<button class={['bt', { tinta: !cria && !nova }]} disabled={indo === proximo.paciente.id} aria-label="Atender hoje {proximo.paciente.nome}" onclick={(e) => onatende(proximo.paciente.id, origemDe(e))}>Atender hoje</button>{/if}
    </div>
  {/if}
  {#if busca}
    <div class="acha">
      {#await import('../pecas/AchaPaciente.svelte') then { default: AchaPaciente }}<AchaPaciente rotulo="Quem você vai atender?" escolhido={null} onescolhe={(x: PacienteCurto | null) => x && onatende(x.id, aqui())} onnovo={cria ? (n: string) => onnovo(n, aqui()) : undefined} />{/await}
      {#if cria}<button class={['bt', { tinta: !nova }]} onclick={(e) => onnovo('', origemDe(e))}>{pal.Um} novo</button>{/if}
    </div>
  {:else}
    <div class="linha quebra pe">
      <button class={['bt', { tinta: !nova }]} onclick={(e) => onprocura(origemDe(e))}>Atender sem hora marcada</button>
      {#if falta}<span class="falta surge"><span>{falta.diz}</span><a class="bt link" href="/comecar/{falta.v}" {@attach liga}>Resolver</a></span>{/if}
    </div>
  {/if}
</div>

<style>
  .diz {
    padding: 2px 24px 14px;
  }
  .diz b,
  .diz span,
  small {
    display: block;
  }
  .diz b {
    font-size: 17px;
    letter-spacing: -0.02em;
  }
  .diz span,
  small {
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 13px;
  }
  .vem {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 8px 14px;
    border-top: 1px solid var(--linha);
  }
  .hora {
    min-width: 54px;
    min-height: var(--alvo);
    padding: 0 10px;
    border-radius: var(--r-p);
    color: var(--tinta-2);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .hora:hover {
    background: var(--linha);
  }
  .cresce {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .vem > .bt {
    flex: none;
  }
  .pe,
  .acha {
    padding: 14px 24px 18px;
    border-top: 1px solid var(--linha);
  }
  .pe {
    gap: 10px 18px;
  }
  .pe .tinta {
    min-height: 44px;
    padding: 0 26px;
    font-size: 14px;
  }
  .falta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .falta .bt {
    padding-inline: 0;
  }
  .acha {
    display: grid;
    gap: 12px;
  }
  .acha > .bt {
    justify-self: start;
    min-height: 44px;
  }
  @media (max-width: 560px) {
    .diz {
      padding-inline: 16px;
    }
    .vem {
      padding-inline: 6px 12px;
      gap: 10px;
    }
    .pe,
    .acha {
      padding-inline: 16px;
    }
    .pe .tinta,
    .acha > .bt {
      width: 100%;
    }
  }
  /* No celular estreito o nome fica inteiro e o botão desce, do tamanho da linha. */
  @media (max-width: 400px) {
    .vem {
      flex-wrap: wrap;
    }
    .vem > .bt {
      flex: 1 0 100%;
      min-height: 44px;
      margin-bottom: 6px;
    }
    .vem:has(> .bt) {
      padding-inline: 16px;
    }
    .vem:has(> .bt) .hora {
      min-width: 0;
      padding: 0;
    }
  }
</style>
