<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import { agenda } from './estado.svelte';
  import { NOME } from './grade';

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
  }
  const { c, alt, largo, parte, movel, levando, onabre, onpega }: Props = $props();
  const tipo = $derived(agenda.nomeTipo(c.tipo_id));
  const texto = $derived(
    { marcado: 'a confirmar', confirmado: 'confirmou', chegou: 'já chegou', atendimento: 'em atendimento', finalizado: 'feito', faltou: 'faltou', cancelado: 'cancelado' }[c.situacao],
  );
  const linha = $derived(alt < 42);
  const h = $derived(horaDe(c.inicio, sessao.fuso));
</script>

<button
  class={['c', c.situacao, { linha, movel, levando }]}
  style:--parte={parte}
  aria-label="{c.paciente.nome}, {h}, {tipo}, {NOME[c.situacao]}{c.encaixe ? ', encaixe' : ''}"
  onclick={onabre}
  onpointerdown={onpega}
>
  {#if c.situacao === 'atendimento'}<i></i>{/if}
  {#key c.situacao}<span class="muda"></span>{/key}
  <span class="a"><b class="corta">{c.paciente.nome}</b><small class="corta">{c.situacao === 'atendimento' && !linha ? texto : largo || !linha ? `${h}, ${texto}` : h}</small></span>
  {#if largo && alt > 24}<span class="t">{#if c.encaixe}<em>Encaixe</em>{/if}{tipo}</span>{/if}
</button>

<style>
  .c {
    position: absolute;
    inset: 0;
    display: flex;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 10px;
    border: 1px solid var(--linha-forte);
    border-radius: 12px;
    background: #fff;
    overflow: hidden;
    line-height: 1.3;
    font-size: 14px;
    transition: transform 200ms var(--curva), box-shadow 200ms;
    user-select: none;
    -webkit-user-select: none;
  }
  .c:hover,
  .c:focus-visible {
    transform: translateY(-2px);
    box-shadow: 0 10px 22px -12px rgb(27 23 18 / 0.35);
    z-index: 2;
  }
  .movel {
    cursor: grab;
  }
  .levando {
    opacity: 0.35;
  }
  .a {
    min-width: 0;
    flex: 1;
  }
  .linha .a {
    display: flex;
    align-items: baseline;
    gap: 9px;
  }
  .linha {
    padding-block: 2px;
    align-items: center;
  }
  .linha small {
    flex: 0 1 auto;
  }
  .linha b {
    flex: 0 1 auto;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .t {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 20px;
    font-size: 13px;
    color: var(--tinta-2);
    white-space: nowrap;
  }
  em {
    padding: 1px 8px;
    border: 1px solid var(--linha-forte);
    border-radius: 999px;
    background: #fff;
    font-size: 12px;
    font-style: normal;
    font-weight: 600;
    color: var(--tinta);
  }
  .finalizado {
    border-color: transparent;
    background: var(--nevoa);
  }
  .finalizado b {
    color: var(--tinta-2);
  }
  .faltou {
    border-color: transparent;
    background: var(--critico-suave);
  }
  .faltou small,
  .faltou .t {
    color: var(--critico);
  }
  .faltou b {
    text-decoration: line-through;
    text-decoration-thickness: 1px;
  }
  .chegou {
    border-color: #bfe0cc;
    background: var(--feito-suave);
  }
  .chegou small,
  .chegou .t {
    color: var(--feito);
  }
  .marcado {
    border: 1px dashed #c26a10;
  }
  .marcado small,
  .marcado .t {
    color: var(--atencao);
  }
  .atendimento {
    border-color: color-mix(in srgb, var(--cor) 45%, white);
    background: color-mix(in srgb, var(--suave) 55%, white);
  }
  .atendimento b,
  .atendimento small,
  .atendimento .t {
    position: relative;
    color: var(--link);
  }
  i {
    position: absolute;
    inset: 0;
    background: color-mix(in srgb, var(--cor) 12%, white);
    transform: scaleY(var(--parte));
    transform-origin: top;
    transition: transform 600ms var(--curva);
  }
  /* Onda que passa quando a situação muda, inclusive por outra tela. */
  .muda {
    position: absolute;
    inset: 0;
    background: currentColor;
    opacity: 0;
    transform-origin: left;
    animation: onda 620ms var(--curva);
    pointer-events: none;
  }
  @keyframes onda {
    from {
      opacity: 0.14;
      transform: scaleX(0);
    }
    to {
      opacity: 0;
      transform: scaleX(1);
    }
  }
</style>
