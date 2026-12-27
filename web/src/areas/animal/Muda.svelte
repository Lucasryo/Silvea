<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import type { Animal } from '../tipos';
  import Campos, { paraMandar, type DoAnimal } from './Campos.svelte';

  const { a, nome, onpronto }: { a: Animal; nome: string; onpronto: (a: Animal) => void } = $props();
  // svelte-ignore state_referenced_locally
  let v = $state<DoAnimal>({ nome, especie: a.especie, raca: a.raca ?? '', sexo: a.sexo, castrado: a.castrado, pelagem: a.pelagem ?? '', microchip: a.microchip ?? '', nascimento: a.nascimento ?? '', estimado: a.nascimento_estimado });
  let erro = $state('');
  let indo = $state(false);
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (v.idadeRuim) return void (erro = 'Confira a idade.');
    indo = true;
    try {
      onpronto(await pede<Animal>('PATCH', `/pacientes/${a.paciente_id}/animal`, { versao: a.versao, ...paraMandar(v) }));
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="pilha" onsubmit={guarda}>
  <Campos bind:a={v} completo />
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class="bt tinta todo" disabled={indo}>Guardar</button>
  <p class="miudo">O nome e o convênio mudam em Cadastro, na ficha.</p>
</form>
