<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import Gota from '../pecas/Gota.svelte';

  /** A carteirinha como ela é no bolso, e se escreve nela mesma. A gota enche quando não falta nada. */
  interface Props { convenio: string; pessoa: string; numero: string; validade: string }
  let { convenio, pessoa, numero = $bindable(), validade = $bindable() }: Props = $props();
  const id = $props.id();
  const venceu = $derived(/^\d{4}-/.test(validade) && validade < sessao.hoje);
  const cheia = $derived((numero.trim() ? 1 : 0) + (validade && !venceu ? 1 : 0));
</script>

<fieldset class="cart">
  <legend class="so-leitor">Carteirinha do {convenio}</legend>
  <div class="topo"><b>{convenio}</b><span class="gota" style:--cheia="{cheia * 50}%"><Gota t={24} /></span></div>
  <label class="campo n"><span>Número da carteirinha</span><input class="entrada" maxlength="40" autocomplete="off" spellcheck="false" placeholder="Como está no cartão" bind:value={numero} /></label>
  <label class="campo"><span>Válida até</span><input class="entrada" type="date" aria-describedby={venceu ? `${id}v` : undefined} bind:value={validade} /></label>
  <p class="de corta">{pessoa || 'Nome de quem usa'}</p>
  {#if venceu}<p class="venceu" id="{id}v" role="status">Venceu em {diaCheio(validade)}. Peça a nova antes de atender.</p>{/if}
</fieldset>

<style>
  .cart {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 156px);
    gap: 12px;
    align-items: end;
    padding: 14px 16px 13px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: linear-gradient(118deg, var(--papel), var(--bandeja) 62%);
    box-shadow: var(--sombra-p);
    transform-origin: 50% 0;
    animation: sai 420ms var(--curva);
  }
  .topo {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .topo b {
    font-size: 15px;
    font-weight: 650;
    letter-spacing: -0.015em;
    overflow-wrap: anywhere;
  }
  /* A gota apagada, e por cima a mesma gota até onde já se sabe. */
  .gota {
    --gota: var(--cor);
    --veio: var(--papel);
    flex: none;
    filter: grayscale(1) opacity(0.3);
    transition: filter 420ms var(--curva), scale 420ms var(--curva);
    scale: 0.86;
  }
  .gota[style*='50%'] {
    filter: grayscale(0) opacity(0.45);
  }
  .gota[style*='100%'] {
    filter: none;
    scale: 1;
  }
  .n .entrada {
    font-weight: 600;
    letter-spacing: 0.04em;
  }
  .n .entrada::placeholder {
    font-weight: 400;
    letter-spacing: 0;
  }
  .de {
    grid-column: 1 / -1;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .venceu {
    grid-column: 1 / -1;
    color: var(--critico);
    font-size: 13px;
    font-weight: 550;
  }
  /* Sai do bolso: desce de trás do nome que foi tocado. */
  @keyframes sai {
    from {
      opacity: 0;
      transform: translateY(-14px) scale(0.98);
    }
  }
  @media (max-width: 420px) {
    .cart {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
