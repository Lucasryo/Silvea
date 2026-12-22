<script lang="ts">
  import { tick } from 'svelte';
  import Icone from './Icone.svelte';
  import { recado } from '../nucleo/api';

  /** PIN de quem assina. Um campo só, para teclado, colar e leitor de tela funcionarem sem truque. */
  interface Props {
    acao: string;
    /** De quem é o PIN, quando não é de quem está na tela. */
    rotulo?: string;
    pronto?: boolean;
    foco?: boolean;
    /** Recebe o PIN. Se falhar, o recado do servidor aparece aqui e o campo limpa. */
    onassina: (pin: string) => Promise<void>;
  }
  const { acao, rotulo = 'Seu PIN', pronto = true, foco = false, onassina }: Props = $props();
  let pin = $state('');
  let indo = $state(false);
  let erro = $state('');
  let treme = $state(0);
  let campo = $state<HTMLInputElement>();
  const vale = $derived(pronto && /^\d{4,6}$/.test(pin) && !indo);

  async function manda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      await onassina(pin);
    } catch (x) {
      erro = recado(x);
      treme++;
    }
    pin = '';
    indo = false;
    // O campo renasce para tremer: o foco vai para o novo.
    await tick();
    if (erro) campo?.focus();
  }
</script>

<form onsubmit={manda} class="pilha">
  <label class="campo">
    <span>{rotulo}</span>
    {#key treme}
      <span class={['casas', { treme: treme > 0, apagado: !pronto }]}>
        <input
          bind:this={campo}
          bind:value={pin}
          type="password"
          inputmode="numeric"
          autocomplete="off"
          maxlength="6"
          pattern="[0-9]*"
          disabled={!pronto || indo}
          data-foco={foco || undefined}
          aria-invalid={erro ? 'true' : undefined}
          oninput={() => (pin = pin.replace(/\D/g, ''))}
        />
        {#each Array.from({ length: Math.max(4, pin.length) }, (_, i) => i) as i (i)}<i class={{ cheia: i < pin.length, vez: i === pin.length }}></i>{/each}
      </span>
    {/key}
  </label>
  <p class="erro" role="alert">{erro}</p>
  <button class="bt tinta todo" disabled={!vale}>
    {#if indo}<span class="girando"><Icone nome="historia" t={18} /></span>{/if}{acao}
  </button>
</form>

<style>
  .casas {
    position: relative;
    display: flex;
    gap: 10px;
    min-height: 46px;
  }
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    opacity: 0;
    font-size: 14px;
    z-index: 1;
  }
  i {
    flex: 1;
    display: grid;
    place-items: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--nevoa);
  }
  i::after {
    content: '';
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--tinta);
    transform: scale(0);
    transition: transform 180ms var(--curva);
  }
  i.cheia::after {
    transform: scale(1);
  }
  input:focus ~ i.vez,
  input:focus ~ i:last-of-type.cheia {
    border-color: var(--cor);
    box-shadow: 0 0 0 1px var(--cor);
    background: #fff;
  }
  .apagado {
    opacity: 0.45;
  }
  .erro {
    min-height: 20px;
  }
  .erro:empty {
    display: none;
  }
  .treme {
    animation: treme 320ms var(--curva);
  }
  @keyframes treme {
    25% {
      transform: translateX(-7px);
    }
    65% {
      transform: translateX(5px);
    }
  }
</style>
