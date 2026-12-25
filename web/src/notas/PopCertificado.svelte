<script lang="ts">
  import Certificado from '../certificado/Certificado.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  const { de, onfecha }: { de: Origem | undefined; onfecha: () => void } = $props();
</script>

<Pop capa="assina" titulo="Certificado da empresa" sub="É ele que assina as notas. É o A1 do CNPJ, e não o de quem atende." tipo="centro" {de} largura={440} {onfecha}>
  <Certificado base="/clinica/certificado" />
</Pop>
