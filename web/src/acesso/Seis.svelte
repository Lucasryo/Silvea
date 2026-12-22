<script lang="ts">
  import { tick } from 'svelte';
  import Icone from '../pecas/Icone.svelte';

  /**
   * Os seis números do aplicativo. O sexto já manda: ninguém procura botão com o código correndo.
   * O nível sobe a cada número, como água. Quem perdeu o celular troca aqui mesmo para o código reserva.
   */
  interface Props {
    indo: boolean;
    erro: string;
    /** Deixa trocar para o código de reserva. Ao ligar ainda não existe nenhum. */
    reserva?: boolean;
    acao?: string;
    onmanda: (codigo: string) => Promise<void>;
  }
  const { indo, erro, reserva = false, acao = 'Continuar', onmanda }: Props = $props();
  let v = $state('');
  let outro = $state(false);
  let vez = $state(0);
  let campo = $state<HTMLInputElement>();
  const vale = $derived(outro ? v.replace(/[\s-]/g, '').length === 10 : v.length === 6);
  async function manda(e?: Event): Promise<void> {
    e?.preventDefault();
    if (!vale || indo) return;
    await onmanda(v);
    v = '';
    vez++;
    await tick();
    campo?.focus();
  }
  function escreve(): void {
    if (outro) {
      const t = v.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 10);
      v = t.length > 5 ? `${t.slice(0, 5)}-${t.slice(5)}` : t;
      return;
    }
    // Colou o código reserva no lugar dos números: entendeu, e troca sozinho.
    const t = v.replace(/[\s-]/g, '');
    if (reserva && t.length === 10 && /[A-Za-z]/.test(t)) {
      outro = true;
      escreve();
      return;
    }
    v = v.replace(/\D/g, '').slice(0, 6);
    if (v.length === 6) void manda();
  }
  async function troca(): Promise<void> {
    outro = !outro;
    v = '';
    await tick();
    campo?.focus();
  }
</script>

<form onsubmit={manda} class="pilha">
  <label class="campo">
    <span>{outro ? 'Código reserva' : 'Os 6 números do aplicativo'}</span>
    {#if outro}<input bind:this={campo} class="entrada reserva" autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="13" placeholder="ABCDE-FGHJK" data-foco disabled={indo} aria-invalid={erro ? 'true' : undefined} bind:value={v} oninput={escreve} />
    {:else}
      {#key vez}
        <span class={['casas', { treme: Boolean(erro) }]}>
          <!-- svelte-ignore a11y_autofocus -->
          <input bind:this={campo} inputmode="numeric" autocomplete="one-time-code" maxlength="20" data-foco autofocus disabled={indo} aria-invalid={erro ? 'true' : undefined} bind:value={v} oninput={escreve} />
          <span class="agua" style:transform="translateY({100 - v.length * 13}%)"></span>
          {#each [0, 1, 2, 3, 4, 5] as i (i)}<i class={{ vez: i === v.length, meio: i === 3 }}>{v[i] ?? ''}</i>{/each}
        </span>
      {/key}
    {/if}
  </label>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if outro || indo}<button class="bt tinta todo" disabled={!vale || indo}>{#if indo}<span class="girando"><Icone nome="historia" t={18} /></span>Conferindo{:else}{acao}{/if}</button>{/if}
  {#if reserva}<button type="button" class="bt link" onclick={troca}>{outro ? 'Usar o aplicativo' : 'Estou sem o celular'}</button>{/if}
</form>

<style>
  .casas {
    position: relative;
    display: flex;
    gap: 8px;
    min-height: 52px;
    border-radius: var(--r);
    background: var(--folha, Canvas);
    overflow: hidden;
  }
  .casas input {
    position: absolute;
    inset: 0;
    z-index: 2;
    width: 100%;
    opacity: 0;
    font-size: 14px;
  }
  .agua {
    position: absolute;
    inset: 0;
    background: color-mix(in srgb, var(--cor) 16%, transparent);
    transition: transform 420ms var(--curva);
  }
  i {
    position: relative;
    z-index: 1;
    flex: 1;
    display: grid;
    place-items: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 20px;
    font-style: normal;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  i.meio {
    margin-left: 10px;
  }
  input:focus ~ i.vez {
    border: 2px solid var(--cor);
  }
  .reserva {
    font-size: 16px;
    font-weight: 600;
    letter-spacing: 0.12em;
  }
  .bt.link {
    justify-self: start;
    margin: -6px 0 -6px -10px;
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
