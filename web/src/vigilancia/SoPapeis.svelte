<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import Validades from './Validades.svelte';

  /** Quem atende sem sala de procedimento tem só os papéis: sem geladeira, lote nem roteiro. */
  let vez = $state(0);
  const d = { get vez() { return vez; }, busca: () => void vez++ };
  onMount(() => vigia(['vigilancia'], d.busca));
</script>

<h1 class="so-leitor">Papéis em dia</h1>
<div class="pagina"><Validades {d} /></div>
