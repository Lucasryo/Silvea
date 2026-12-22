<script lang="ts">
  import { ICONES, type NomeIcone } from './icones';
  /** Um tamanho e um traço só. Ícone aparece onde ele é o botão inteiro; onde já há palavra, ele não entra. */
  const { nome }: { nome: NomeIcone } = $props();
</script>

<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
  ><path d={ICONES[nome]} /></svg
>
