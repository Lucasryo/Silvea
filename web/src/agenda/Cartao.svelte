<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import { agenda } from './estado.svelte';
  import { espera, NOME } from './grade';
  import Icone from '../pecas/Icone.svelte';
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
</script>

<button
  class={['c', c.situacao, { linha, movel, levando }]}
  style:--parte={parte}
  style:--p={pasta(c.profissional_id)}
  style:--t={dele?.cor}
  aria-label="{c.paciente.nome}, {h}, {tipo}, {NOME[c.situacao]}{c.encaixe ? ', encaixe' : ''}{sozinho ? ', marcou pelo celular' : ''}{atraso ? `, avisou que atrasa ${atraso} minutos` : ''}"
  onclick={onabre}
  onpointerdown={onpega}
>
  {#if c.situacao === 'atendimento'}<i></i>{/if}
  {#key c.situacao}<span class="muda"></span>{/key}
  <span class="a"><b class="corta">{c.paciente.nome}</b><small class="corta">{#if dele?.cor && !(largo && alt > 24)}<u></u>{/if}{c.situacao === 'atendimento' && !linha ? texto : atraso && !largo ? `${h}, atrasa ${atraso} min` : largo || !linha ? `${h}, ${texto}` : h}</small></span>
  {#if largo && alt > 24}<span class="t">{#if atraso}<em class="tarde">Atrasa {atraso} min</em>{:else if c.encaixe}<em>Encaixe</em>{:else if sozinho}<em class="cel" title="Marcou pelo celular"><Icone nome="celular" t={13} /></em>{/if}{#if dele?.cor}<u></u>{/if}{tipo}</span>{/if}
  <s></s>
</button>

<style>
  .c {
    --f: color-mix(in srgb, var(--p) 11%, #fff);
    position: absolute;
    inset: 0;
    display: flex;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 9px 5px 15px;
    border: 1px solid color-mix(in srgb, var(--p) 13%, #fff);
    border-radius: 8px;
    background: linear-gradient(90deg, var(--f), color-mix(in srgb, var(--p) 4%, #fff));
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
    border-color: color-mix(in srgb, var(--p) 40%, #fff);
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
  .linha small,
  .linha b {
    flex: 0 1 auto;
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
    align-items: center;
    gap: 6px;
    height: 19px;
    padding-right: 13px;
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
  .chegou u {
    background: color-mix(in srgb, var(--t) 55%, #fff);
  }
  .finalizado u {
    opacity: 0.45;
  }
  em {
    padding: 0 6px;
    border-radius: 5px;
    background: #fff;
    box-shadow: 0 0 0 1px var(--linha-forte);
    font-size: 11.5px;
    font-style: normal;
    font-weight: 550;
    color: var(--tinta);
  }
  .cel {
    display: grid;
    padding: 3px;
  }
  .tarde {
    background: var(--atencao-suave);
    box-shadow: none;
    color: var(--atencao);
  }
  /* O ponto diz a situação; o texto ao lado da hora diz a mesma coisa por escrito. */
  s {
    position: absolute;
    right: 9px;
    top: 11px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--p);
  }
  .linha s {
    top: 50%;
    translate: 0 -50%;
  }
  .confirmado s {
    background: none;
    box-shadow: inset 0 0 0 1.5px var(--p);
  }
  .finalizado {
    border-color: var(--linha);
    background: #fff;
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
  .finalizado s {
    background: var(--feito);
  }
  .faltou {
    border-color: transparent;
    background: var(--critico-suave);
  }
  .faltou::before,
  .faltou s {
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
  /* Quem está na recepção é a única coisa escura da grade: alguém espera de verdade. */
  .chegou {
    border-color: var(--tinta);
    background: var(--tinta);
    color: #fff;
  }
  .chegou small {
    color: var(--ambar);
    font-weight: 550;
  }
  .chegou .t {
    color: #d5ddd9;
  }
  .chegou s {
    background: var(--ambar);
    animation: bate 1.8s ease-in-out infinite alternate;
  }
  @keyframes bate {
    to {
      box-shadow: 0 0 0 4px rgb(249 181 43 / 0.25);
    }
  }
  .marcado {
    border: 1px dashed color-mix(in srgb, var(--p) 55%, #fff);
    background: #fff;
  }
  .marcado small {
    color: var(--atencao);
    font-weight: 550;
  }
  .marcado s {
    background: var(--ambar);
  }
  .atendimento {
    border-color: color-mix(in srgb, var(--p) 34%, #fff);
    background: color-mix(in srgb, var(--p) 7%, #fff);
  }
  .atendimento s {
    display: none;
  }
  .atendimento .t {
    padding-right: 0;
  }
  /* A consulta enche como um copo: o âmbar é o agora. */
  i {
    position: absolute;
    inset: 0;
    background: linear-gradient(0deg, var(--ambar) 1.5px, color-mix(in srgb, var(--p) 20%, #fff) 1.5px);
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
    background: var(--p);
    opacity: 0;
    transform-origin: left;
    animation: onda 620ms var(--curva);
    pointer-events: none;
  }
  @keyframes onda {
    from {
      opacity: 0.22;
      transform: scaleX(0);
    }
    to {
      opacity: 0;
      transform: scaleX(1);
    }
  }
</style>
