<script lang="ts">
  import { contada, legenda } from '../areas/legenda.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import { agenda } from './estado.svelte';
  import { espera, NOME } from './grade';
  import { pasta } from './pasta';

  /** Um compromisso na grade. Redesenha sozinho quando o aviso ao vivo troca só ele. */
  interface Props {
    c: Compromisso;
    alt: number;
    largo: boolean;
    parte: number;
    movel: boolean;
    levando: boolean;
    onabre: (e: MouseEvent) => void;
    onpega: (e: PointerEvent) => void;
    /** Na prévia das configurações, o tipo como está sendo escrito. */
    tipo?: { nome: string; cor: string | null } | undefined;
  }
  const { c, alt, largo, parte, movel, levando, onabre, onpega, tipo: escrito }: Props = $props();
  const dele = $derived(escrito ?? agenda.tipos.find((t) => t.id === c.tipo_id));
  const tipo = $derived(dele?.nome ?? agenda.nomeTipo(c.tipo_id));
  const texto = $derived(
    { marcado: 'a confirmar', confirmado: 'confirmou', chegou: 'já chegou', atendimento: 'em atendimento', finalizado: 'feito', faltou: 'faltou', cancelado: 'cancelado' }[c.situacao],
  );
  const linha = $derived(alt < 42);
  const atraso = $derived(espera(c) ? c.atraso_min : 0);
  /** Enquanto a pessoa não chega, a recepção vê que foi ela quem marcou. */
  const sozinho = $derived(c.marcou_sozinho && espera(c));
  const h = $derived(horaDe(c.inicio, sessao.fuso));
  const dono = $derived(legenda.dono.get(c.paciente.id));
  /** "4 de 10": quem recebe já sabe que a próxima compra está chegando. */
  const vez = $derived(contada(c.id));
</script>

<button
  class={['c', c.situacao, { linha, movel, levando }]}
  style:--parte={parte}
  style:--p={pasta(c.profissional_id)}
  style:--t={dele?.cor}
  aria-label="{c.paciente.nome}{dono ? `, ${dono}` : ''}, {h}, {tipo}, {NOME[c.situacao]}{vez ? `, sessão ${vez}` : ''}{c.encaixe ? ', encaixe' : ''}{sozinho ? ', marcou pelo celular' : ''}{atraso ? `, avisou que atrasa ${atraso} minutos` : ''}"
  onclick={onabre}
  onpointerdown={onpega}
>
  {#if c.situacao === 'atendimento'}<i></i>{/if}
  {#key c.situacao}<span class="muda"></span>{/key}
  <span class="a"><b class="corta">{c.paciente.nome}{#if dono}<span class="dono">{dono}</span>{/if}</b><small class="corta">{#if dele?.cor && !(largo && alt > 24)}<u></u>{/if}{c.situacao === 'atendimento' && !linha ? texto : atraso && !largo ? `${h}, atrasa ${atraso} min` : largo || !linha ? `${h}, ${texto}` : h}</small></span>
  {#if largo && alt > 24}<span class="t">{#if atraso}<em class="tarde">Atrasa {atraso} min</em>{:else if c.encaixe}<em>Encaixe</em>{:else if sozinho}<em title="Marcou pelo celular">Pelo celular</em>{/if}{#if dele?.cor}<u></u>{/if}<span class="corta">{tipo}</span>{#if vez}<b class="vez">{vez}</b>{/if}</span>{/if}
</button>

<style>
  .dono {
    margin-left: 6px;
    color: var(--tinta-2);
    font-weight: 400;
  }
  .chegou .dono,
  .chegou .vez {
    color: inherit;
  }
  .vez {
    flex: none;
    margin-left: 1px;
    color: var(--tinta);
    font-weight: 600;
  }
  .c {
    position: absolute;
    inset: 0;
    display: flex;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 9px 5px 15px;
    border: 1px solid var(--linha-forte);
    border-radius: 8px;
    background: var(--papel);
    overflow: hidden;
    line-height: 1.35;
    font-size: 13.5px;
    transition: transform 180ms var(--curva), box-shadow 180ms, border-color 180ms;
    user-select: none;
    -webkit-user-select: none;
  }
  /* A lombada da pasta de quem atende. */
  .c::before {
    content: '';
    position: absolute;
    left: 5px;
    top: 6px;
    bottom: 6px;
    width: 3px;
    border-radius: 3px;
    background: var(--p);
  }
  .c:hover,
  .c:focus-visible {
    border-color: var(--fio-2, #bdbdba);
    transform: translateY(-1px);
    box-shadow: var(--sombra);
    z-index: 2;
  }
  .movel {
    cursor: grab;
  }
  .levando {
    opacity: 0.35;
  }
  .a {
    position: relative;
    min-width: 0;
    flex: 1;
  }
  .linha .a {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .linha {
    padding-block: 0;
    align-items: center;
  }
  /* Faltou lugar, encolhe a hora, que a régua já diz. O nome é o último, e nem um fio de pixel o corta. */
  .linha b {
    flex: none;
    max-width: 100%;
  }
  /* A hora que não cabe inteira cai para a linha de baixo, que não aparece: um 0 sozinho não diz nada. */
  .linha:has(.t) .a {
    flex-wrap: wrap;
    height: 1.35em;
    overflow: hidden;
  }
  .linha:has(.t) small {
    flex: 1 1 38px;
  }
  /* No cartão de duas linhas quem cede é o serviço. O selo de encaixe ou de atraso fica. */
  .c:not(.linha) .a {
    flex: 1 0 auto;
    max-width: 100%;
  }
  .c:not(.linha):has(em) .a {
    max-width: calc(100% - 100px);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .t {
    position: relative;
    display: flex;
    min-width: 0;
    max-width: 60%;
    align-items: center;
    gap: 6px;
    height: 19px;
    font-size: 12.5px;
    color: var(--tinta-2);
    white-space: nowrap;
  }
  /* O quadradinho é o tipo de atendimento. Quem atende é a lombada. */
  u {
    display: inline-block;
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 2.5px;
    background: var(--t);
  }
  small u {
    margin-right: 5px;
  }
  .finalizado u {
    opacity: 0.45;
  }
  em {
    padding: 0 6px;
    border-radius: 5px;
    background: var(--papel);
    box-shadow: 0 0 0 1px var(--linha-forte);
    font-size: 11.5px;
    font-style: normal;
    font-weight: 550;
    color: var(--tinta);
  }
  .tarde {
    background: var(--atencao-suave);
    box-shadow: none;
    color: var(--atencao);
  }
  .finalizado {
    border-color: var(--linha);
    background: var(--papel);
  }
  .finalizado::before {
    opacity: 0.3;
  }
  .finalizado b,
  .finalizado small,
  .finalizado .t {
    color: var(--tinta-3);
    font-weight: 500;
  }
  .faltou {
    background: var(--nevoa);
  }
  .faltou::before {
    background: var(--critico);
  }
  .faltou small,
  .faltou .t {
    color: var(--critico);
  }
  .faltou b {
    text-decoration: line-through;
    text-decoration-thickness: 1px;
  }
  /* Quem está na recepção é a única coisa acesa da grade: alguém espera de verdade. */
  .chegou {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .chegou::before {
    background: var(--sobre-cor);
  }
  .chegou small,
  .chegou .t {
    color: #4a3a10;
  }
  .marcado {
    border-style: dashed;
  }
  .marcado small {
    color: var(--atencao);
  }
  .atendimento {
    border-color: var(--cor);
  }
  /* A consulta enche como um copo: o âmbar é o agora. */
  i {
    position: absolute;
    inset: 0;
    background: linear-gradient(0deg, var(--ambar) 1.5px, var(--suave) 1.5px);
    clip-path: inset(0);
    height: calc(var(--parte) * 100%);
    transition: height 600ms var(--curva);
  }
  .atendimento::before {
    z-index: 1;
  }
  /* Onda que passa quando a situação muda, inclusive por outra tela. */
  .muda {
    position: absolute;
    inset: 0;
    background: var(--cor);
    opacity: 0;
    transform-origin: left;
    animation: onda 620ms var(--curva);
    pointer-events: none;
  }
  @keyframes onda {
    from {
      opacity: 0.45;
      transform: scaleX(0);
    }
    to {
      opacity: 0;
      transform: scaleX(1);
    }
  }
</style>
