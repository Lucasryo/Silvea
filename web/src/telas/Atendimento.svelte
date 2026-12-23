<script lang="ts">
  import { untrack } from 'svelte';
  import Folha from '../atendimento/Folha.svelte';
  import { atendimento } from '../atendimento/linha';
  import { ErroApi, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import type { Atendimento } from '../nucleo/tipos';
  import Vazio from '../pecas/Vazio.svelte';

  const id = $derived(rota.pedacos[0] === 'atendimento' ? rota.pedacos[1] : undefined);
  let a = $state.raw<Atendimento | null>(null);
  let erro = $state('');
  let vez = $state(0);
  $effect(() => {
    void vez;
    const x = id;
    erro = '';
    if (untrack(() => a?.id) === x && x) return;
    a = null;
    if (!x) return;
    atendimento(x).then(
      (r) => x === id && (a = r),
      (e) => x === id && (erro = e instanceof ErroApi && e.status === 404 ? 'Este atendimento não existe ou é de outra clínica.' : recado(e)),
    );
  });
</script>

{#if !id}{#await import('../atendimento/Quem.svelte') then { default: Quem }}<Quem />{/await}
{:else if a}{#key `${a.id}${a.paciente.id}`}<Folha {a} onoutra={async () => void (a = await atendimento(a!.id))} />{/key}
{:else if erro}<Vazio titulo="Não abriu" texto={erro}><div class="linha"><button class="bt" onclick={() => rota.vai('/atendimento')}>Ver quem espera</button><button class="bt tinta" onclick={() => vez++}>Tentar de novo</button></div></Vazio>
{:else}<p class="pagina apoio surge" role="status">Abrindo o atendimento</p>{/if}
