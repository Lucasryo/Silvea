<script lang="ts">
  import { ehErro, recado } from '../../nucleo/api';
  import Duvida from '../Duvida.svelte';
  import { leNumero } from '../numero';

  /** O peso de hoje, na hora em que o roteiro pergunta por ele. */
  interface Props { antes: string; onpesa: (kg: number, conferido: boolean) => Promise<void>; onpronto: () => void }
  const { antes, onpesa, onpronto }: Props = $props();
  let t = $state('');
  let erro = $state('');
  let duvida = $state('');
  let indo = $state(false);
  async function guarda(conferido = false): Promise<void> {
    const kg = leNumero(t);
    erro = duvida = '';
    if (!kg || Number.isNaN(kg) || kg < 0) return void (erro = 'Escreva o peso, em quilos.');
    indo = true;
    try {
      await onpesa(kg, conferido);
      onpronto();
    } catch (e) {
      if (ehErro(e, 'confira_medida')) duvida = recado(e);
      else erro = recado(e);
    }
    indo = false;
  }
</script>

<form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(); }}>
  <label class="campo"><span>Peso, kg</span><input class="entrada" inputmode="decimal" autocomplete="off" data-foco bind:value={t} oninput={() => (erro = duvida = '')} />{#if antes}<small class="apoio">O último foi {antes}</small>{/if}</label>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if duvida}<Duvida texto={duvida} sim="O peso é esse" {indo} onsim={() => guarda(true)} />{/if}
  <button class="bt tinta todo" disabled={indo}>Guardar o peso</button>
</form>
