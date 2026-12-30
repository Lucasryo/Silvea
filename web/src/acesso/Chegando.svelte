<script lang="ts">
  import Gota from '../pecas/Gota.svelte';
  import { caixa } from './caixa';

  /** A mensagem como vai aparecer na caixa da pessoa: quem sabe o que procurar acha mais rápido, e não cai em imitação. */
  const { assunto, email }: { assunto: string; email: string } = $props();
  const onde = $derived(caixa(email));
</script>

<figure>
  <div class="carta"><span class="gota"><Gota t={26} /></span><span class="cresce"><b>Silvea</b><span class="corta">{assunto}</span></span><small>agora</small></div>
  <figcaption class="apoio">Procure por esta mensagem. Se não estiver lá, olhe também em spam.</figcaption>
</figure>
{#if onde}<a class="bt todo" href={onde.onde} target="_blank" rel="noopener noreferrer">Abrir o {onde.nome}</a>{/if}

<style>
  figure {
    margin: 0;
  }
  .carta {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    animation: pousa 520ms var(--curva) backwards;
  }
  .cresce {
    display: grid;
    min-width: 0;
  }
  b {
    font-weight: 600;
  }
  small {
    align-self: start;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .gota {
    flex: none;
    animation: pinga 620ms 260ms var(--curva) backwards;
  }
  figcaption {
    margin-top: 8px;
  }
  @keyframes pousa {
    from {
      opacity: 0;
      transform: translateY(-26px);
    }
  }
  @keyframes pinga {
    from {
      transform: translateY(-14px) scale(0.6);
      opacity: 0;
    }
  }
</style>
