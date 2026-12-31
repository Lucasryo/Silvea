<script lang="ts">
  import { untrack } from 'svelte';
  import Boca from '../arcada/Boca.svelte';
  import { Arcada } from '../arcada/estado.svelte';
  import { ErroApi, le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import type { ArcadaApi, Paciente } from '../nucleo/tipos';
  import Vazio from '../pecas/Vazio.svelte';

  const id = $derived(rota.pedacos[0] === 'arcada' ? rota.pedacos[1] : undefined);
  let vez = $state(0);
  let erro = $state('');
  let tudo = $state.raw<{ a: Arcada; p: Paciente } | null>(null);
  $effect(() => {
    void vez;
    const x = id;
    erro = '';
    tudo = null;
    if (!x) return;
    Promise.all([le<ArcadaApi>(`/pacientes/${x}/arcada`), le<Paciente>(`/pacientes/${x}`)]).then(
      ([a, p]) => x === id && untrack(() => (tudo = { a: new Arcada(x, a), p })),
      (e) => x === id && (erro = e instanceof ErroApi && e.status === 404 ? 'Esta pessoa não existe ou é de outra clínica.' : recado(e)),
    );
  });
</script>

{#if tudo && tudo.p.id === id}{#key id}<Boca a={tudo.a} p={tudo.p} ontroca={() => rota.vai('/arcada')} />{/key}
{:else if erro}<Vazio titulo="Não abriu" texto={erro}><div class="linha"><button class="bt" onclick={() => rota.vai('/arcada')}>Outra pessoa</button><button class="bt tinta" onclick={() => vez++}>Tentar de novo</button></div></Vazio>
{:else if id}<p class="pagina apoio surge" role="status">Abrindo a arcada</p>
{:else}{#await import('../pecas/Comeco.svelte') then { default: Comeco }}<Comeco titulo="De quem é a boca?" texto="Marque o que vê, compare caminhos no próprio dente e mostre o plano a cada visita." onescolhe={(p) => rota.vai(`/arcada/${p.id}`)} />{/await}{/if}
