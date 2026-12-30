<script lang="ts">
  import { tick } from 'svelte';
  import { pede, recado } from '../nucleo/api';
  import { oCupom, type Conta, type CupomGuardado } from './assinatura';

  /** O código de desconto, antes de assinar. Quem diz se vale, e quanto fica cada plano, é o servidor. */
  interface Props { cupom: CupomGuardado | null; /** Por que ele não mexe no plano escolhido. */ parado: string; preso: boolean; onmudou: (c: Conta) => void }
  const { cupom, parado, preso, onmudou }: Props = $props();
  let aberto = $state(false);
  let codigo = $state('');
  let erro = $state('');
  let indo = $state(false);
  let campo = $state<HTMLInputElement>();
  let abre = $state<HTMLButtonElement>();
  async function manda(tira: boolean): Promise<void> {
    if (indo || (!tira && codigo.trim().length < 3)) return;
    indo = true;
    erro = '';
    try {
      onmudou(await pede<Conta>(tira ? 'DELETE' : 'POST', '/assinatura/cupom', tira ? undefined : { codigo: codigo.trim() }, { repete: tira }));
      aberto = false;
      codigo = '';
      if (tira) void tick().then(() => abre?.focus({ preventScroll: true }));
    } catch (e) {
      erro = recado(e);
      if (!tira) campo?.focus();
    }
    indo = false;
  }
</script>

<div class="cupom">
  {#if cupom}
    <div class="linha quebra posto" role="status"><p class="cresce"><b>{cupom.codigo}</b> {parado || `${oCupom(cupom)}.`}</p><button type="button" class="bt solto" disabled={indo || preso} onclick={() => manda(true)}>Tirar o cupom</button></div>
  {:else if aberto}
    <form class="surge" onsubmit={(e) => { e.preventDefault(); void manda(false); }}>
      <label class="campo"><span>Cupom</span><input bind:this={campo} class="entrada" maxlength="40" autocomplete="off" autocapitalize="characters" spellcheck="false" enterkeyhint="done" aria-invalid={erro ? 'true' : undefined} aria-describedby={erro ? 'erro-cupom' : undefined} bind:value={codigo} oninput={() => (erro = '')} /></label>
      <button class="bt" disabled={indo || preso || codigo.trim().length < 3}>{indo ? 'Conferindo' : 'Usar'}</button>
      <button type="button" class="bt solto" onclick={() => { aberto = false; erro = codigo = ''; void tick().then(() => abre?.focus()); }}>Desistir</button>
    </form>
  {:else}<button bind:this={abre} type="button" class="bt solto tenho" disabled={preso} onclick={() => { aberto = true; void tick().then(() => campo?.focus()); }}>Tenho um cupom</button>{/if}
  {#if erro}<p id="erro-cupom" class="erro" role="alert">{erro}</p>{/if}
</div>

<style>
  .cupom {
    margin-top: 10px;
  }
  .posto {
    padding: 4px 6px 4px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .posto .cresce {
    min-width: 180px;
    padding-block: 6px;
  }
  b {
    font-weight: 600;
    letter-spacing: 0.02em;
  }
  form {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 8px;
  }
  .campo {
    flex: 1 1 180px;
    max-width: 260px;
  }
  .entrada {
    text-transform: uppercase;
  }
  .tenho {
    padding-inline: 0;
  }
  .erro {
    margin-top: 6px;
  }
</style>
