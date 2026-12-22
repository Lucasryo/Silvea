<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { regua } from '../agenda/grade';
  import { pasta } from '../agenda/pasta';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaDaSemana, hora, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso } from '../nucleo/tipos';

  /**
   * O dia inteiro correndo no pé do cabeçalho, em qualquer tela: um traço por horário, na cor de quem atende,
   * e o âmbar que anda com o relógio. É a assinatura do sistema.
   */
  const hoje = $derived(agenda.doDia(sessao.hoje));
  const min = (iso: string): number => partes(iso, sessao.fuso).min;
  const faixa = $derived.by(() => {
    const s = diaDaSemana(sessao.hoje);
    return regua([
      ...agenda.profissionais.flatMap((p) => p.expediente.filter((e) => e.dia === s).map((e) => ({ de: e.de_min, ate: e.ate_min }))),
      ...hoje.map((c) => ({ de: min(c.inicio), ate: min(c.fim) })),
    ]);
  });
  const em = (m: number): number => Math.max(0, Math.min(100, ((m - faixa.de) / (faixa.ate - faixa.de)) * 100));
  const equipe = $derived(agenda.profissionais.filter((p) => hoje.some((c) => c.profissional_id === p.id)));
  const feitos = $derived(hoje.filter((c) => c.situacao === 'finalizado').length);
  const agora = $derived(em(sessao.minuto));

  let caixa = $state<HTMLElement>();
  let sobre = $state<{ x: number; m: number; quem: Compromisso[] } | null>(null);
  function passa(e: PointerEvent): void {
    if (!caixa || e.pointerType === 'touch') return;
    const r = caixa.getBoundingClientRect();
    const m = faixa.de + ((e.clientX - r.x) / r.width) * (faixa.ate - faixa.de);
    sobre = { x: Math.max(110, Math.min(r.width - 110, e.clientX - r.x)), m, quem: hoje.filter((c) => min(c.inicio) <= m && min(c.fim) > m) };
  }
</script>

{#if agenda.pronta && hoje.length}
  <button
    bind:this={caixa}
    class="dia"
    aria-label="O dia de hoje: {feitos} de {plural(hoje.length, 'horário feito', 'horários feitos')}. Abrir a agenda"
    onpointermove={passa}
    onpointerleave={() => (sobre = null)}
    onclick={() => rota.vai('/agenda')}
  >
    {#each hoje as c (c.id)}
      {const fila = $derived(equipe.findIndex((p) => p.id === c.profissional_id))}
      <i
        class={c.situacao}
        style:left="{em(min(c.inicio))}%"
        style:width="calc({em(min(c.fim)) - em(min(c.inicio))}% - 2px)"
        style:bottom="{4 + (fila % 4) * 4}px"
        style:--p={pasta(c.profissional_id)}
      ></i>
    {/each}
    <span class="nivel" style:--n={agora / 100}></span>
    {#if agora > 1 && agora < 99}<span class="agora" style:left="{agora}%">{hora(sessao.minuto)}</span>{/if}
    {#if sobre}
      <span class="conta" style:left="{sobre.x}px">
        <b>{hora(Math.round(sobre.m / 5) * 5)}</b>
        {#each sobre.quem.slice(0, 4) as c (c.id)}<span><u style:background={pasta(c.profissional_id)}></u>{c.paciente.nome}<small>{horaDe(c.inicio, sessao.fuso)}</small></span>{:else}<small>Ninguém marcado</small>{/each}
      </span>
    {/if}
  </button>
{/if}

<style>
  .dia {
    position: absolute;
    inset: auto 0 -1px;
    height: 20px;
    cursor: pointer;
  }
  i {
    position: absolute;
    height: 2.5px;
    border-radius: 2px;
    background: var(--p);
    transition: opacity 300ms;
  }
  .finalizado,
  .faltou {
    opacity: 0.28;
  }
  .nivel {
    position: absolute;
    inset: auto 0 0;
    height: 2px;
    background: var(--ambar);
    transform: scaleX(var(--n));
    transform-origin: left;
    transition: transform 900ms var(--curva);
    animation: enche 900ms var(--curva);
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  .agora {
    position: absolute;
    bottom: 0;
    padding: 0 5px;
    border-radius: 4px 4px 0 0;
    background: var(--ambar);
    color: var(--tinta);
    font-size: 11px;
    font-weight: 650;
    line-height: 15px;
    translate: -50% 0;
    transition: left 900ms var(--curva);
  }
  .conta {
    position: absolute;
    top: calc(100% + 8px);
    z-index: 30;
    display: grid;
    gap: 3px;
    width: 212px;
    padding: 9px 11px;
    border-radius: var(--r);
    background: var(--tinta);
    color: #fff;
    font-size: 12.5px;
    line-height: 1.35;
    text-align: left;
    translate: -50% 0;
    pointer-events: none;
    animation: surge 120ms;
  }
  .conta span {
    display: flex;
    align-items: center;
    gap: 7px;
    white-space: nowrap;
  }
  u {
    width: 3px;
    height: 12px;
    flex: none;
    border-radius: 2px;
  }
  small {
    color: #b9c6bf;
    font-size: 12px;
  }
  .conta span small {
    margin-left: auto;
  }
  @media (max-width: 900px) {
    .agora {
      display: none;
    }
  }
</style>
