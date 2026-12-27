<script lang="ts">
  /** Uma gota por atendimento do mês. As de tinta pagam a casa, as âmbar sobram, e as vazadas são as que faltam. */
  const { faz, precisa }: { faz: number; precisa: number } = $props();
  const MAX = 400;
  /** Clínica grande: cada gota passa a valer mais de um, e a tela diz. */
  const vale = $derived(Math.max(1, Math.ceil(Math.max(faz, precisa) / MAX)));
  const n = $derived(Math.ceil(Math.max(faz, precisa) / vale));
  const pagam = $derived(Math.ceil(Math.min(faz, precisa) / vale));
  const feitas = $derived(Math.ceil(faz / vale));
</script>

<div class="gotas" role="img" aria-label={precisa > faz ? `${faz} atendimentos feitos, todos para pagar a casa. ${precisa - faz === 1 ? 'Falta' : 'Faltam'} ${precisa - faz}` : `${precisa} atendimentos pagam a casa e ${faz - precisa} sobram`}>
  {#each { length: n } as _, i (i)}<i class={{ paga: i < pagam, falta: i >= feitas }} style:--i={Math.min(i, 120)}></i>{/each}
</div>
<p class="legenda"><span><i class="paga"></i>Pagam a casa</span>{#if precisa > faz}<span><i class="falta"></i>Faltam</span>{:else}<span><i></i>Sobram</span>{/if}<span class="miudo">Cada gota {vale === 1 ? 'é um atendimento' : `vale ${vale} atendimentos`}</span></p>

<style>
  .gotas {
    display: grid;
    grid-template-columns: repeat(auto-fill, 13px);
    gap: 5px;
  }
  i {
    display: inline-block;
    width: 11px;
    height: 11px;
    border-radius: 2px 50% 50%;
    background: var(--cor);
    rotate: 45deg;
    transition: background-color 260ms var(--curva), box-shadow 260ms;
  }
  .gotas i {
    animation: pinga 380ms var(--curva) calc(var(--i) * 5ms) backwards;
  }
  .paga {
    background: var(--tinta-2);
  }
  .falta {
    background: var(--papel);
    box-shadow: inset 0 0 0 1.5px var(--critico);
  }
  @keyframes pinga {
    from {
      opacity: 0;
      translate: 0 -12px;
      scale: 0.4;
    }
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 16px;
    margin-top: 12px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .legenda span {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }
  @media (prefers-reduced-motion: reduce) {
    .gotas i {
      animation: none;
    }
  }
</style>
