<script lang="ts">
  import type { Instante } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { convite } from './marca';

  /** Leva a consulta para o calendário do próprio celular, que lembra na véspera. Nada sai daqui para outro lugar. */
  const { id, inicio, min, titulo, nota }: { id: string; inicio: Instante; min?: number; titulo: string; nota?: string | null } = $props();
  const url = $derived(URL.createObjectURL(new Blob([convite({ id, inicio, ...(min && { min }), titulo, nota: nota ?? null })], { type: 'text/calendar;charset=utf-8' })));
  $effect(() => {
    const u = url;
    return () => URL.revokeObjectURL(u);
  });
</script>

<a class="bt todo guarda" href={url} download="consulta.ics"><Icone nome="agenda" />Guardar no calendário</a>

<style>
  .guarda {
    text-decoration: none;
  }
</style>
