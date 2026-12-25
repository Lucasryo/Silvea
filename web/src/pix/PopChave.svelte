<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import { pede } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { adivinha, TIPOS, type ChavePix, type TipoChave } from './chave';

  /** A chave onde a clínica recebe. Trocar pede PIN: é para onde vai o dinheiro. */
  const { atual, nome: sugere, cidade: onde, de, onfecha, onpronto }: { atual: ChavePix | null; nome: string; cidade: string; de: Origem; onfecha: () => void; onpronto: (c: ChavePix) => void } = $props();
  // svelte-ignore state_referenced_locally
  let chave = $state(atual?.chave ?? '');
  // svelte-ignore state_referenced_locally
  let nome = $state(atual?.nome ?? sugere.slice(0, 25));
  // svelte-ignore state_referenced_locally
  let cidade = $state(atual?.cidade ?? onde.slice(0, 15));
  let escolhido = $state<TipoChave | null>(null);
  const tipo = $derived(escolhido ?? adivinha(chave));
  const pronto = $derived(Boolean(tipo && chave.trim() && nome.trim().length > 1 && cidade.trim().length > 1));
</script>

<Pop capa="recebe" titulo={atual ? 'Trocar a chave Pix' : 'Receber por Pix'} sub="O dinheiro cai direto na conta da clínica, sem taxa nossa" {de} largura={430} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <label class="campo"><span>Chave</span><input class="entrada" data-foco autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="77" placeholder="Cole a chave do aplicativo do banco" bind:value={chave} oninput={() => (escolhido = null)} /></label>
      {#if chave.trim()}<div class="sobe"><Chips nome="Tipo da chave" opcoes={TIPOS} valor={tipo} onmuda={(t) => (escolhido = t)} /></div>{/if}
      <div class="dois"><label class="campo"><span>Quem recebe</span><input class="entrada" maxlength="25" bind:value={nome} /></label><label class="campo"><span>Cidade</span><input class="entrada" maxlength="15" bind:value={cidade} /></label></div>
      <p class="miudo">Confira com o banco. Depois de guardar, faça um Pix de um centavo para ver se cai.</p>
      <Pin acao={atual ? 'Trocar a chave' : 'Guardar a chave'} {pronto} onassina={async (pin) => { const c = await pede<ChavePix>('PUT', '/pix', { versao: atual?.versao ?? 0, tipo, chave: chave.trim(), nome, cidade, pin }); fecha(); onpronto(c); avisos.mostra('Chave guardada. O QR já aparece na hora de receber.'); }} />
    </div>
  {/snippet}
</Pop>

<style>
  .dois {
    display: grid;
    grid-template-columns: 1.6fr 1fr;
    gap: 12px;
  }
</style>
