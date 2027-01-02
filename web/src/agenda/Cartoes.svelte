<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaDaSemana, diaFalado, duracao, hora, horaDe, SEMANA } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Dia, Id, Situacao } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { quanto, saida } from '../pix/saida.svelte';
  import { agenda } from './estado.svelte';
  import { buracos } from './grade';
  import { nomesDe, quemEspera } from './vaga';
  import { visao } from './visao.svelte';

  /** O resumo do que está aberto. Cada cartão abre a lista de quem está nele. */
  interface Props {
    onlista: (l: { titulo: string; sub: string; ids: Id[]; passo: [Situacao, string] | null; telefone?: boolean; de: Origem }) => void;
    onburaco: (b: { nome: string; ids: Id[]; prof: Id; dia: Dia; min: number; de: Origem }) => void;
    onsaida: (de: Origem) => void;
  }
  const { onlista, onburaco, onsaida }: Props = $props();
  $effect(() => saida.liga());

  const todos = $derived(visao.modo === 'dia' ? agenda.doDia(visao.dia) : visao.dias.flatMap((d) => agenda.doDia(d).filter((c) => c.profissional_id === visao.profId)));
  const de = (s: Situacao) => todos.filter((c) => c.situacao === s);
  const feitos = $derived(de('finalizado'));
  const agora = $derived(de('atendimento'));
  const chegou = $derived(de('chegou'));
  const falta = $derived(de('marcado'));
  const espera = (c: { chegou_em: string | null }): number => Math.max(0, Math.round((sessao.agora - Date.parse(c.chegou_em ?? '')) / 60_000) || 0);

  /** O primeiro vão que serve para alguém da lista. Só soma e compara: nada é marcado sozinho. */
  const buraco = $derived.by(() => {
    for (const c of visao.colunas) {
      if (!c.profissional_id || c.dia < sessao.hoje) continue;
      const p = agenda.prof(c.profissional_id)!;
      const vem = new Set(agenda.doDia(c.dia).map((x) => x.paciente.id));
      for (const b of buracos(c.livres, c.dia === sessao.hoje ? sessao.minuto : 0, 10)) {
        const x = quemEspera(p, b, agenda.espera, vem, { dia: c.dia, hoje: sessao.hoje, agora: sessao.minuto })[0];
        if (x) return { b: { de: x.min, ate: b.ate }, c, p, cabe: x.quem };
      }
    }
    return null;
  });
  const parte = (n: number): number => (todos.length ? n / todos.length : 0);
</script>

{#snippet sai(i: number)}
  {#if saida.itens.length && visao.dia === sessao.hoje}
    <button class="cartao carta sobe" style:--i={i} onclick={(e) => onsaida(origemDe(e))}>
      <span class="bola feito" style:--p="0.55"><b>{saida.itens.length}</b></span>
      <span class="cresce"><strong>Falta receber</strong><small>{primeiro(saida.itens[0]!.conta.paciente.nome)}, {reais(quanto(saida.itens[0]!.conta))}</small></span>
    </button>
  {/if}
{/snippet}

<div class="cartoes">
  <button class="cartao carta sobe" onclick={(e) => onlista({ titulo: 'Em atendimento', sub: `${plural(feitos.length, 'atendimento feito', 'atendimentos feitos')} de ${todos.length}.`, ids: agora.map((c) => c.id), passo: null, de: origemDe(e) })}>
    <span class="bola cor" style:--p={parte(feitos.length)}><b>{visao.modo === 'dia' ? feitos.length : todos.length}</b></span>
    <span class="cresce"><strong>{visao.modo === 'dia' ? `Atendidos de ${todos.length}` : 'Horários marcados'}</strong><small>{agora.length ? `${agora.length} em atendimento agora` : 'ninguém em atendimento'}</small></span>
  </button>
  <!-- No celular os cartões rolam: sem ninguém esperando, o dinheiro que falta vem antes. -->
  {#if !chegou.length}{@render sai(1)}{/if}
  <button class="cartao carta sobe" style:--i="1" onclick={(e) => onlista({ titulo: pal.Espera, sub: chegou.length ? 'Quem já chegou e espera ser chamado.' : '', ids: chegou.map((c) => c.id), passo: null, de: origemDe(e) })}>
    <span class="bola feito" style:--p={chegou.length ? 0.5 : 0}><b>{chegou.length}</b></span>
    <span class="cresce"><strong>{pal.Espera}</strong><small>{chegou[0] ? `${primeiro(chegou[0].paciente.nome)} espera há ${duracao(espera(chegou[0]))}` : 'ninguém esperando'}</small></span>
  </button>
  {#if chegou.length}{@render sai(2)}{/if}
  <button class="cartao carta sobe" style:--i="2" onclick={(e) => onlista({ titulo: 'A confirmar', sub: falta.length ? 'Ligue e marque quem confirmou.' : '', ids: falta.map((c) => c.id), passo: ['confirmado', 'Confirmou'], telefone: true, de: origemDe(e) })}>
    <span class="bola atencao" style:--p={falta.length ? 0.55 : 0}><b>{falta.length}</b></span>
    <span class="cresce"><strong>A confirmar</strong><small class={{ alerta: falta.length }}>{falta[0] ? `${falta[0].paciente.nome}, ${horaDe(falta[0].inicio, sessao.fuso)}` : 'todos confirmaram'}</small></span>
  </button>
  {#if buraco}
    {const x = $derived(buraco)}
    <button class="cartao carta sobe" style:--i="3" onclick={(e) => onburaco({ nome: `Cabem em ${alta(diaFalado(x.c.dia, sessao.hoje)).toLowerCase()} às ${hora(x.b.de)}`, ids: x.cabe.map((c) => c.id), prof: x.p.id, dia: x.c.dia, min: x.b.de, de: origemDe(e) })}>
      <span class="bola cor" style:--p="0"><b>{x.b.ate - x.b.de}</b></span>
      <span class="cresce"><strong>Horário livre {x.c.dia === sessao.hoje ? '' : `${SEMANA[diaDaSemana(x.c.dia)]} `}às {hora(x.b.de)}</strong><small class="link">{x.cabe.length === 1 ? 'Cabe' : 'Cabem'} {nomesDe(x.cabe, primeiro)}</small></span>
      <Gota t={22} />
    </button>
  {:else}
    <div class="cartao sobe" style:--i="3"><span class="bola cor" style:--p="0"><b>{agenda.espera.length}</b></span><span class="cresce"><strong>Na lista de espera</strong><small>nenhum horário livre serve agora</small></span></div>
  {/if}
</div>

<style>
  .cartoes {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }
  .cartao {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 10px 14px 10px 12px;
  }
  strong,
  small {
    display: block;
    font-size: 14px;
    font-weight: 600;
  }
  small {
    font-size: 13px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  .alerta {
    color: var(--atencao);
  }
  .link {
    color: var(--link);
  }
  .bola {
    position: relative;
    display: grid;
    place-items: center;
    width: var(--alvo-g);
    height: var(--alvo-g);
    flex: none;
    border-radius: 50%;
    overflow: hidden;
    font-size: 15px;
  }
  .bola::before {
    content: '';
    position: absolute;
    inset: 0;
    transform: translateY(calc(100% - var(--p) * 100%));
    transition: transform 700ms var(--curva);
  }
  .bola b {
    position: relative;
    font-weight: 600;
  }
  .cor {
    background: var(--bandeja);
  }
  .cor::before {
    background: var(--linha-forte);
  }
  .feito {
    background: var(--suave);
  }
  .feito::before {
    background: var(--cor);
  }
  .atencao {
    background: var(--bandeja);
  }
  .atencao::before {
    background: var(--linha-forte);
  }
  @media (max-width: 1100px) {
    .cartoes {
      grid-template-columns: 1fr 1fr;
    }
  }
  /* No celular os quatro viram uma faixa que desliza: o próximo aparece pela metade e convida. */
  @media (max-width: 760px) {
    .cartoes {
      display: flex;
      gap: 8px;
      margin-inline: -16px;
      padding: 2px 16px;
      overflow-x: auto;
      scroll-snap-type: x proximity;
      scroll-padding-inline: 16px;
      scrollbar-width: none;
    }
    .cartao {
      flex: none;
      gap: 9px;
      min-height: 44px;
      max-width: 78vw;
      padding: 5px 14px 5px 6px;
      border-radius: var(--r);
      scroll-snap-align: start;
    }
    .bola {
      width: 38px;
      height: 38px;
      font-size: 14px;
    }
    strong {
      font-size: 13px;
      line-height: 1.25;
    }
    small {
      font-size: 12px;
      line-height: 1.3;
      white-space: nowrap;
    }
    .cartao :global(svg) {
      display: none;
    }
  }
</style>
