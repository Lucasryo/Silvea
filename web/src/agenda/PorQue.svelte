<script lang="ts">
  import { onMount } from 'svelte';
  import type { Id } from '../nucleo/tipos';
  import { agenda } from './estado.svelte';

  /** O motivo, da lista que a clínica escreveu em Configurações. Cancelar pede um; a falta pode ficar sem. */
  interface Props { uso: 'cancelamento' | 'falta'; /** A hora marcada ainda não chegou: a falta pede um toque a mais, com isto escrito. */ cedo?: string; onvolta: () => void; onpronto: (m: { motivo_id?: Id; motivo?: string }) => void }
  const { uso, cedo = '', onvolta, onpronto }: Props = $props();
  onMount(() => void agenda.buscaCatalogo());
  const lista = $derived(agenda.catalogo?.motivos.filter((m) => m.ativo && m.uso === uso) ?? []);
  const cancela = $derived(uso === 'cancelamento');
  let id = $state<Id>('');
  let outro = $state('');
</script>

<form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); if (outro.trim()) onpronto({ motivo: outro.trim() }); else if (id) onpronto({ motivo_id: id }); else if (!cancela) onpronto({}); }}>
  {#if cedo}<p class="apoio" role="status"><b>{cedo}</b> Marque a falta agora só se já souber que a pessoa não vem.</p>{/if}
  <p class="rotulo">{cancela ? 'Por que cancelar?' : 'Por que faltou?'}</p>
  {#if lista.length}<div class="linha quebra" role="group" aria-label="Motivos">{#each lista as m (m.id)}<button type="button" class="pilula" aria-pressed={id === m.id && !outro.trim()} onclick={() => { outro = ''; if (cancela || cedo) id = id === m.id ? '' : m.id; else onpronto({ motivo_id: m.id }); }}>{m.nome}</button>{/each}</div>{/if}
  <input class="entrada" aria-label={cancela ? 'Outro motivo de cancelar' : 'Outro motivo da falta'} placeholder={lista.length ? 'Outro motivo' : 'Escreva o motivo'} maxlength="200" bind:value={outro} />
  <div class="linha"><button type="button" class="bt cresce" onclick={onvolta}>Voltar</button><button class="bt critico cresce" disabled={cancela && !id && !outro.trim()}>{cancela ? 'Tirar da agenda' : cedo ? 'Marcar a falta mesmo assim' : outro.trim() ? 'Marcar a falta' : 'Faltou, sem motivo'}</button></div>
  {#if cancela && !id && !outro.trim()}<p class="miudo">Escolha ou escreva um motivo para tirar da agenda.</p>{/if}
</form>
