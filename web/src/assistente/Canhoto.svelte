<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { NOME } from '../agenda/grade';
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaDaSemana, horaDe, MESES, partes, SEMANA } from '../nucleo/tempo';
  import type { Compromisso, Id } from '../nucleo/tipos';
  import { CORES, FOTOS } from '../pecas/capas/capas';
  import type { Linha } from './conversa.svelte';

  /**
   * O canhoto do horário: o que saiu da conversa, do jeito que a pessoa leva. É vivo: se alguém mudar o horário na
   * agenda, ele muda aqui também. Sem achar o horário, mostra o que ficou escrito.
   */
  const { horario, campos, desfeito, nasceu }: { horario: Id; campos: Linha[]; desfeito: boolean; /** Foi este pedido que criou o horário: desfazer tira da agenda. Nos outros, o horário volta ao que era. */ nasceu: boolean } = $props();
  const c = $derived(agenda.comps.get(horario));
  $effect(() => {
    if (!agenda.comps.has(horario)) le<Compromisso>(`/agenda/compromissos/${horario}`).then((x) => agenda.aplica(x), () => {});
  });
  const p = $derived(c && partes(c.inicio, sessao.fuso));
  // Desfeito, vale o que está na agenda agora, e não o que o cartão guardou.
  $effect(() => {
    if (desfeito && !nasceu) le<Compromisso>(`/agenda/compromissos/${horario}`).then((x) => agenda.aplica(x), () => {});
  });
  const saiu = $derived((desfeito && nasceu) || c?.situacao === 'cancelado');
  /** Cada mês com a sua luz, para o olho reconhecer o papel. */
  const LUZ = ['mar', 'praia', 'serra', 'nuvem', 'lago', 'luz'] as const;
  const foto = $derived(p ? LUZ[Number(p.dia.slice(5, 7)) % LUZ.length]! : 'mar');
  const sit = $derived(saiu ? 'Fora da agenda' : desfeito ? 'De volta' : c ? NOME[c.situacao] : '');
</script>

{#if c && p}
  <div class={['canhoto', { saiu }]}>
    <div class="dia" aria-hidden="true" style:background-color={CORES[foto]}><img src={FOTOS[foto]} alt="" decoding="async" /><small>{SEMANA[diaDaSemana(p.dia)]}</small><b>{Number(p.dia.slice(8))}</b><small>{MESES[Number(p.dia.slice(5, 7)) - 1]}{p.dia.slice(0, 4) === sessao.hoje.slice(0, 4) ? '' : ` ${p.dia.slice(0, 4)}`}</small></div>
    <div class="corpo">
      <p class="hora"><span class="so-leitor">{SEMANA[diaDaSemana(p.dia)]}, {Number(p.dia.slice(8))} de {MESES[Number(p.dia.slice(5, 7)) - 1]}, às </span>{horaDe(c.inicio, sessao.fuso)}{#if sit}<span class={['etiqueta', { critico: saiu }]}>{c.encaixe && !saiu ? 'Encaixe' : sit}</span>{/if}</p>
      <p class="nome">{c.paciente.nome}</p>
      <p class="miudo">{[agenda.nomeTipo(c.tipo_id), agenda.prof(c.profissional_id)?.nome, c.sala_id && !pal.sozinho ? agenda.nomeSala(c.sala_id) : ''].filter(Boolean).join(', ')}</p>
    </div>
  </div>
{:else if !desfeito}
  <dl class="escrito">{#each campos as x (x.n)}<div><dt>{x.n}</dt><dd>{x.v}</dd></div>{/each}</dl>
{/if}

<style>
  /* Um canhoto de papel: a foto guarda o dia, e a picotada separa o que a pessoa leva. */
  .canhoto {
    display: grid;
    grid-template-columns: 116px minmax(0, 1fr);
    width: 100%;
    max-width: 480px;
    overflow: hidden;
    border: 1px solid var(--linha-forte);
    border-radius: 18px;
    background: var(--papel);
    box-shadow: var(--sombra);
    animation: sai-do-bloco 460ms var(--curva) backwards;
  }
  @keyframes sai-do-bloco {
    from {
      clip-path: inset(0 0 100% round 18px);
      translate: 0 -14px;
    }
    to {
      clip-path: inset(0 0 0 round 18px);
    }
  }
  .dia {
    position: relative;
    isolation: isolate;
    display: grid;
    align-content: center;
    justify-items: center;
    min-height: 118px;
    padding: 14px 6px;
    border-right: 2px dashed var(--papel);
    color: var(--sobre-foto);
    text-align: center;
    text-shadow: 0 1px 6px rgb(22 20 18 / 0.5);
  }
  .dia::after {
    content: '';
    position: absolute;
    inset: 0;
    z-index: -1;
    background: rgb(22 20 18 / 0.44);
  }
  img {
    position: absolute;
    inset: 0;
    z-index: -1;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .dia small {
    font-size: 12.5px;
    font-weight: 550;
  }
  .dia b {
    font-size: 40px;
    font-weight: 650;
    letter-spacing: -0.04em;
    line-height: 1.05;
  }
  /* Desfeito: o papel se solta, balança e volta para o bloco. */
  .canhoto.saiu {
    box-shadow: none;
    animation: solta 520ms var(--curva);
  }
  @keyframes solta {
    30% {
      transform: translateY(-7px) rotate(-1.8deg);
    }
    62% {
      transform: translateY(1px) rotate(0.7deg);
    }
  }
  .saiu .dia {
    filter: grayscale(1);
  }
  .corpo {
    display: grid;
    align-content: center;
    gap: 2px;
    min-width: 0;
    padding: 14px 18px;
  }
  .hora {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    font-size: 21px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.01em;
  }
  .nome {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .saiu .hora,
  .saiu .nome {
    color: var(--tinta-3);
  }
  .saiu .nome {
    text-decoration: line-through;
  }
  .escrito {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 22px;
    margin: 0;
  }
  dt {
    color: var(--tinta-2);
    font-size: 12px;
  }
  dd {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
</style>
