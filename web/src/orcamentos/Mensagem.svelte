<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  /** O texto pronto. Dá para ajustar antes de copiar, e nada sai daqui sozinho. */
  const { texto, oncopia }: { texto: string; oncopia?: () => void } = $props();
  const id = $props.id();
  // svelte-ignore state_referenced_locally
  let t = $state(texto);
  let estado = $state<'' | 'foi' | 'nao'>('');
  let campo: HTMLTextAreaElement;
  async function copia(): Promise<void> {
    try {
      await navigator.clipboard.writeText(t);
      estado = 'foi';
      oncopia?.();
    } catch {
      estado = 'nao';
      campo.select();
    }
  }
</script>

<div class="msg">
  <label class="so-leitor" for={id}>Mensagem</label>
  <textarea {id} bind:this={campo} bind:value={t} rows="5" oninput={() => (estado = '')}></textarea>
  <button class={['bt tinta todo', { foi: estado === 'foi' }]} data-foco onclick={copia}><Icone nome={estado === 'foi' ? 'certo' : 'copia'} t={18} />{estado === 'foi' ? 'Copiada' : 'Copiar mensagem'}</button>
  <p class={estado === 'nao' ? 'erro' : 'so-leitor'} role="status">{estado === 'nao' ? 'O navegador não deixou copiar. O texto está marcado: copie pelo teclado.' : estado === 'foi' ? 'Mensagem copiada' : ''}</p>
</div>

<style>
  .msg {
    display: grid;
    gap: 12px;
  }
  textarea {
    width: 100%;
    padding: 14px 16px;
    border: 1px solid transparent;
    border-radius: var(--r-g) var(--r-g) var(--r-g) 4px;
    background: var(--suave);
    font-size: 14px;
    line-height: 1.5;
    resize: vertical;
    animation: sobe 320ms var(--curva);
  }
  textarea:focus {
    outline: none;
    border-color: var(--cor);
  }
  .foi {
    background: var(--feito);
    border-color: var(--feito);
  }
  .msg .foi:hover:not(:disabled) {
    background: var(--feito);
  }
</style>
