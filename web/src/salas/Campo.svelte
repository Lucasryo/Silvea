<script lang="ts">
  /**
   * Texto que se edita onde está. Enter ou sair do campo guarda, Esc volta ao que era.
   * `onmuda` devolve o recado do que está errado, ou nada quando aceitou.
   */
  interface Props { valor: string; nome: string; dica?: string; modo?: 'text' | 'decimal' | 'numeric'; dir?: boolean; forte?: boolean; max?: number; vazio?: boolean; borda?: boolean; onmuda: (t: string) => string | void; onseta?: ((d: number) => void) | undefined }
  const { valor, nome, dica = '', modo = 'text', dir = false, forte = false, max = 80, vazio = false, borda = false, onmuda, onseta }: Props = $props();
  let texto = $derived(valor);
  let erro = $state('');
  const uid = $props.id();
  function fim(): void {
    const t = texto.trim();
    if (t === valor.trim()) return void ((texto = valor), (erro = ''));
    if (!t && !vazio) return void ((texto = valor), (erro = ''));
    erro = onmuda(t) || '';
    // Aceito: mostra como o sistema escreve, não como foi digitado.
    if (!erro) queueMicrotask(() => (texto = valor));
  }
</script>

<span class="campo-vivo">
  <input size="1" class={{ dir, forte, borda }} value={texto} inputmode={modo} maxlength={max} placeholder={dica} autocomplete="off" aria-label={nome} aria-invalid={erro ? 'true' : undefined} aria-describedby={erro ? uid : undefined}
    oninput={(e) => { texto = e.currentTarget.value; erro = ''; }} onfocus={(e) => { if (modo !== 'text') e.currentTarget.select(); }} onblur={fim}
    onkeydown={(e) => {
      if (e.key === 'Enter') { e.preventDefault(); const n = e.currentTarget; fim(); queueMicrotask(() => n.select()); }
      else if (e.key === 'Escape' && (texto !== valor || erro)) { e.stopPropagation(); e.preventDefault(); texto = valor; erro = ''; }
      else if (onseta && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) { e.preventDefault(); onseta(e.key === 'ArrowUp' ? 1 : -1); }
    }} />
  {#if erro}<small id={uid} role="alert">{erro}</small>{/if}
</span>

<style>
  .campo-vivo {
    position: relative;
    display: block;
    min-width: 0;
  }
  input {
    width: 100%;
    min-width: 0;
    height: var(--alvo);
    padding: 0 9px;
    border: 1px solid transparent;
    border-radius: var(--r-p);
    background: none;
    text-overflow: ellipsis;
    transition: border-color 140ms, background-color 140ms, box-shadow 140ms;
  }
  .borda {
    border-color: var(--linha-forte);
    background: var(--papel);
  }
  input::placeholder {
    color: var(--tinta-3);
    opacity: 1;
  }
  input:hover {
    border-color: var(--linha-forte);
    background: var(--papel);
  }
  input:focus {
    outline: 0;
    border-color: var(--cor);
    background: var(--papel);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.14);
  }
  input[aria-invalid] {
    border-color: var(--critico);
  }
  .dir {
    text-align: right;
  }
  .forte {
    font-weight: 600;
  }
  small {
    position: absolute;
    z-index: 3;
    top: calc(100% + 4px);
    left: 0;
    width: max-content;
    max-width: 240px;
    padding: 6px 10px;
    border-radius: var(--r-p);
    background: var(--critico);
    color: var(--papel);
    font-size: 12.5px;
    font-weight: 500;
    line-height: 1.35;
    text-align: left;
    white-space: normal;
  }
  @media (pointer: coarse) {
    input {
      font-size: 16px;
    }
  }
</style>
