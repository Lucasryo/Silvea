<script lang="ts">
  import { ehErro, le, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import type { CodigoPix } from './chave';

  /** O QR de uma conta a receber. Vira a tela para a pessoa, ou copia e manda. O dinheiro cai direto na clínica. */
  const { id, onsem }: { id: Id; onsem?: () => void } = $props();
  let c = $state.raw<CodigoPix | null>(null);
  let erro = $state('');
  let copiou = $state(false);
  $effect(() => {
    c = null;
    erro = '';
    le<CodigoPix>(`/caixa/${id}/pix`).then((x) => (c = x), (e: unknown) => {
      if (ehErro(e, 'sem_pix') && onsem) onsem();
      else erro = recado(e);
    });
  });
  const copia = (): void => void navigator.clipboard.writeText(c!.codigo).then(() => (copiou = true), () => (erro = 'O navegador não deixou copiar.'));
</script>

{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if c}
  <div class="pix">
    <svg viewBox="-2 -2 {c.qr.lado + 4} {c.qr.lado + 4}" role="img" aria-label="QR do Pix de {reais(c.valor)} para {c.nome}" shape-rendering="crispEdges"><path d={c.qr.traco} /></svg>
    <div class="ao">
      <p class="valor">{reais(c.valor)}</p>
      <p class="miudo">Vai para {c.nome}. Peça para apontar a câmera do banco.</p>
      <button type="button" class="bt" onclick={copia}><Icone nome={copiou ? 'certo' : 'copia'} t={16} />{copiou ? 'Copiado' : 'Copiar código'}</button>
    </div>
  </div>
{:else if !erro}<Osso n={1} alto={168} />{/if}

<style>
  .pix {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  svg {
    flex: none;
    width: 168px;
    height: 168px;
    border-radius: var(--r);
    background: #fff;
    /* O código se abre do meio, como a gota. */
    animation: abre 420ms var(--curva) backwards;
  }
  @keyframes abre {
    from {
      clip-path: circle(0 at 50% 50%);
    }
    to {
      clip-path: circle(75% at 50% 50%);
    }
  }
  .ao {
    display: grid;
    gap: 8px;
    justify-items: start;
  }
  @media (max-width: 460px) {
    .pix {
      flex-direction: column;
      text-align: center;
    }
    .ao {
      justify-items: center;
    }
    svg {
      width: 220px;
      height: 220px;
    }
  }
</style>
