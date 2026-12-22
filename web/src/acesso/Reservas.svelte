<script lang="ts">
  import Icone from '../pecas/Icone.svelte';

  /** Os dez códigos de reserva aparecem uma vez só. Só dá para seguir depois de levar para algum lugar. */
  const { codigos, de, acao = 'Já guardei', onpronto }: { codigos: string[]; de: string; acao?: string; onpronto: () => void } = $props();
  let levou = $state('');
  const texto = $derived(`Códigos de reserva\n${de}\n\n${codigos.join('\n')}\n\nCada um entra uma vez, no lugar dos 6 números.\n`);
  async function copia(): Promise<void> {
    try {
      await navigator.clipboard.writeText(texto);
      levou = 'Copiado. Cole em um lugar seu, fora deste computador.';
    } catch {
      levou = 'Não deu para copiar. Baixe ou anote.';
    }
  }
  function baixa(): void {
    const u = URL.createObjectURL(new Blob([texto], { type: 'text/plain' }));
    const a = document.createElement('a');
    a.href = u;
    a.download = 'codigos-de-reserva.txt';
    a.click();
    setTimeout(() => URL.revokeObjectURL(u), 1000);
    levou = 'Baixado. Leve para fora deste computador.';
  }
</script>

<div class="pilha">
  <p>Sem o celular, cada código destes abre a porta uma vez. Eles não aparecem de novo.</p>
  <ol>{#each codigos as c, i (c)}<li class="sobe" style:--i={i}>{c}</li>{/each}</ol>
  <div class="linha quebra"><button type="button" class="bt" data-foco onclick={copia}><Icone nome="copia" t={18} />Copiar</button><button type="button" class="bt" onclick={baixa}><Icone nome="baixa" t={18} />Baixar</button><button type="button" class="bt link" onclick={() => (levou = 'Confira se anotou os dez.')}>Anotei no papel</button></div>
  <p class="apoio" role="status">{levou}</p>
  <button type="button" class="bt tinta todo" disabled={!levou} onclick={onpronto}>{acao}</button>
</div>

<style>
  ol {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    padding: 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  li {
    padding: 7px 10px;
    border-radius: var(--r-p);
    background: var(--folha, Canvas);
    font-size: 14px;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-align: center;
    user-select: all;
  }
  .apoio:empty {
    display: none;
  }
</style>
