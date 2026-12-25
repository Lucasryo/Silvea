<script lang="ts">
  /** A resposta chega por palavras, em meio segundo no máximo. O texto já está todo ali: quem lê com leitor não espera. */
  const { t, viva }: { t: string; viva: boolean } = $props();
  // Quem nasceu viva continua com as mesmas palavras: mudar no meio faria a frase piscar.
  const anda = (() => viva)();
</script>

{#if anda}{#each t.split(' ') as p, i (i)}{#if i}{' '}{/if}<span style:--i={i}>{p}</span>{/each}{:else}{t}{/if}

<style>
  span {
    display: inline-block;
    max-width: 100%;
    animation: palavra 280ms var(--curva) calc(min(var(--i), 14) * 16ms) backwards;
  }
  @keyframes palavra {
    from {
      opacity: 0;
      transform: translateY(7px);
    }
  }
</style>
