<script lang="ts">
  import { fita, type Casa, type Pacote } from './regra';
  /** As sessões do pacote em fila, uma casa cada. Muita sessão se espreme: a fita nunca quebra nem rola. */
  const { p, alta = false }: { p: Pick<Pacote, 'total' | 'preco' | 'feitas' | 'pago'>; alta?: boolean } = $props();
  const v = $derived(fita(p));
  const NOMES: Record<Casa, string> = { feita: 'feitas e pagas', deve: 'feitas e ainda não pagas', paga: 'pagas e ainda não feitas', livre: 'ainda por pagar e por fazer' };
  const diz = $derived((Object.keys(NOMES) as Casa[]).map((c) => [v.filter((x) => x === c).length, NOMES[c]] as const).filter(([n]) => n).map(([n, t]) => `${n} ${t}`).join(', '));
</script>

<span class={['fita', { alta, muitas: v.length > 24 }]} role="img" aria-label="{p.total} sessões: {diz}">{#each v as c, i (i)}<i class={c} style:--i={i}></i>{/each}</span>

<style>
  .fita {
    display: flex;
    gap: 3px;
    width: 100%;
    max-width: 320px;
  }
  .muitas {
    gap: 1px;
  }
  .alta {
    max-width: none;
  }
  i {
    flex: 1 1 0;
    min-width: 1px;
    height: 12px;
    border-radius: 3px;
    transition: background-color 300ms var(--curva), box-shadow 300ms var(--curva);
    animation: enche 320ms var(--curva) calc(min(var(--i), 20) * 16ms) backwards;
  }
  .alta i {
    height: 30px;
    border-radius: 6px;
  }
  .feita {
    background: var(--tinta-2);
  }
  .paga {
    background: var(--cor);
  }
  .deve {
    background: repeating-linear-gradient(135deg, var(--critico) 0 2px, var(--critico-suave) 2px 5px);
  }
  .livre {
    box-shadow: inset 0 0 0 1.5px var(--linha-forte);
  }
  @keyframes enche {
    from {
      transform: scaleY(0.2);
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    i {
      animation: none;
    }
  }
</style>
