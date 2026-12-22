<script lang="ts">
  import { ICONES, type NomeIcone } from './icones';
  const { nome, t = 20, peso = 1.8 }: { nome: NomeIcone; t?: number; peso?: number } = $props();
</script>

<svg width={t} height={t} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={peso} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
  ><path d={ICONES[nome]} /></svg
>
