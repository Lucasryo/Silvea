<script lang="ts">
  /**
   * O que a Silvea está fazendo agora, de verdade. Nasce escondido: resposta rápida não pisca. Só a espera que passa de um
   * quarto de segundo aparece, e a que passa de cinco diz que dá para parar.
   */
  const { etapa, longa }: { etapa: string; /** Dá para parar. */ longa: boolean } = $props();
  let demora = $state(false);
  $effect(() => {
    if (!longa) return;
    const t = setTimeout(() => (demora = true), 5000);
    return () => clearTimeout(t);
  });
</script>

<div class="lendo pensa" role="status">
  {#key etapa}<p class="passa">{etapa || 'Vendo isso'}</p>{/key}
  <i class="fio-de-luz" aria-hidden="true"></i>
  {#if longa && demora}<p class="miudo surge">Está demorando mais que o normal. Você pode esperar ou tocar em Parar.</p>{/if}
</div>

<style>
  .pensa {
    display: grid;
    justify-items: start;
    gap: 5px;
    color: var(--tinta-2);
    animation: surge 220ms ease-out 250ms backwards;
  }
  .passa {
    line-height: 22px;
    animation: vira 260ms var(--curva) backwards;
  }
  @keyframes vira {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
  /* Um fio com uma gota de luz correndo: anda sem prometer quanto falta. */
  .fio-de-luz {
    position: relative;
    width: 120px;
    height: 2px;
    overflow: hidden;
    border-radius: 2px;
    background: var(--linha-forte);
  }
  .fio-de-luz::after {
    position: absolute;
    inset: 0 auto 0 0;
    width: 44px;
    border-radius: 2px;
    background: var(--cor);
    content: '';
    animation: corre-luz 1.1s cubic-bezier(0.45, 0, 0.55, 1) infinite alternate;
  }
  @keyframes corre-luz {
    from {
      transform: translateX(-20px);
    }
    to {
      transform: translateX(96px);
    }
  }
</style>
