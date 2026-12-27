<script lang="ts">
  import { tick } from 'svelte';
  import Icone from '../pecas/Icone.svelte';

  /** Uma linha da ficha que se edita no lugar: tocar abre, Enter guarda, Esc volta. */
  interface Props {
    nome: string;
    valor: string | null;
    mostra?: string;
    vazio?: string;
    tipo?: 'text' | 'tel' | 'date' | 'email';
    maximo?: number;
    pode: boolean;
    ruim?: boolean;
    arruma?: (t: string) => string;
    /** Devolve o recado do erro, ou vazio se guardou. */
    onguarda: (v: string | null) => Promise<string>;
  }
  const { nome, valor, mostra, vazio = 'Completar', tipo = 'text', maximo = 160, pode, ruim = false, arruma, onguarda }: Props = $props();
  let edita = $state(false);
  let texto = $state('');
  let erro = $state('');
  let indo = $state(false);
  let campo = $state<HTMLInputElement>();
  let botao = $state<HTMLButtonElement>();
  const id = $props.id();

  export async function abre(): Promise<void> {
    if (!pode) return;
    texto = valor ? (arruma ? arruma(valor) : valor) : '';
    erro = '';
    edita = true;
    await tick();
    campo?.focus();
    campo?.scrollIntoView({ block: 'nearest' });
    if (tipo !== 'date') campo?.select();
  }
  async function volta(): Promise<void> {
    edita = false;
    await tick();
    botao?.focus();
  }
  async function guarda(e: Event): Promise<void> {
    e.preventDefault();
    if (indo) return;
    const v = texto.trim() || null;
    if (v === valor || (valor && arruma && v === arruma(valor))) return volta();
    indo = true;
    erro = await onguarda(v);
    indo = false;
    if (!erro) await volta();
  }
</script>

{#if edita}
  <form class="edita" onsubmit={guarda}>
    <label for={id}>{nome}</label>
    <span class="linha">
      <input bind:this={campo} {id} class="entrada" type={tipo} maxlength={tipo === 'date' ? undefined : maximo} autocomplete="off" bind:value={texto} aria-invalid={erro ? 'true' : undefined} aria-describedby={erro ? `${id}e` : undefined}
        oninput={() => arruma && (texto = arruma(texto))}
        onkeydown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); void volta(); } }} />
      <button class="bt tinta" disabled={indo}>Guardar</button><button type="button" class="bt solto so" aria-label="Não mudar {nome.toLowerCase()}" onclick={volta}><Icone nome="x" /></button>
    </span>
    {#if erro}<p class="erro" id="{id}e" role="alert">{erro}</p>{/if}
  </form>
{:else if pode}
  <button bind:this={botao} class="ver" onclick={abre}><span>{nome}</span><b class={{ falta: !valor, ruim }}>{valor ? (mostra ?? valor) : vazio}</b></button>
{:else}
  <p class="ver"><span>{nome}</span><b class={{ ruim }}>{valor ? (mostra ?? valor) : 'não informado'}</b></p>
{/if}

<style>
  .ver {
    display: flex;
    align-items: center;
    gap: 10px;
    width: calc(100% + 20px);
    min-height: var(--alvo);
    margin: 0 -10px;
    padding: 4px 10px;
    border-radius: var(--r);
    text-align: left;
  }
  button.ver:hover {
    background: var(--nevoa);
  }
  .ver span {
    flex: none;
    width: 112px;
    color: var(--tinta-2);
  }
  .ver b {
    flex: 1;
    min-width: 0;
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .ver .falta {
    color: var(--link);
    font-weight: 600;
  }
  .ver .ruim {
    color: var(--critico);
  }
  .ver > :global(svg) {
    opacity: 0;
    color: var(--tinta-3);
    transition: opacity 180ms;
  }
  .ver:hover > :global(svg),
  .ver:focus-visible > :global(svg) {
    opacity: 1;
  }
  .edita {
    display: grid;
    gap: 6px;
    padding: 6px 0 10px;
    animation: sobe 220ms var(--curva);
  }
  label {
    font-size: 13px;
    font-weight: 500;
  }
  input {
    flex: 1;
    min-width: 0;
  }
</style>
