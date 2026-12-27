<script lang="ts">
  import { ehErro, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { lista, primeiro } from '../nucleo/texto';
  import type { Id, Paciente } from '../nucleo/tipos';
  import { cpf } from '../pacientes/diz';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { deLugar, type FichaBase, lugarVazio } from './campos';
  import { grava } from './grava';
  import Lugar from './Lugar.svelte';

  /** Só o que falta para o papel sair completo, sem sair de onde a pessoa está. */
  interface Props { id: Id; nome: string; ficha: FichaBase; cpfFalta: boolean; lugarFalta: boolean; de: Origem; onfecha: () => void; onpronto: () => void }
  const { id, nome, ficha, cpfFalta, lugarFalta, de, onfecha, onpronto }: Props = $props();
  let numero = $state('');
  // svelte-ignore state_referenced_locally
  let v = $state(lugarVazio(ficha));
  let erro = $state('');
  let indo = $state(false);
  const mudaLugar = $derived(deLugar(v, ficha));
  const tem = $derived(Boolean(numero.trim()) || Object.keys(mudaLugar).length > 0);
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (!tem) return void (erro = `Escreva ${lista([...(cpfFalta ? ['o CPF'] : []), ...(lugarFalta ? ['o endereço'] : [])]).replace(' e ', ' ou ')} para guardar.`);
    indo = true;
    erro = '';
    try {
      if (numero.trim()) {
        const p = await le<Paciente>(`/pacientes/${id}`);
        await grava(`/pacientes/${id}`, p as unknown as FichaBase, { cpf: numero });
        numero = '';
      }
      if (Object.keys(mudaLugar).length) await grava(`/pacientes/${id}/ficha`, ficha, mudaLugar);
      onpronto();
      fecha();
      avisos.mostra(`Ficha de ${primeiro(nome)} completa`);
    } catch (x) {
      erro = ehErro(x, 'versao_antiga') ? 'Outra pessoa mudou isto agora. Feche, confira e tente de novo.' : recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="ficha" titulo="Completar a ficha" sub="Falta {lista([...(cpfFalta ? ['o CPF'] : []), ...(lugarFalta ? ['o endereço'] : [])])} de {primeiro(nome)}." {de} tipo="centro" largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      {#if cpfFalta}<label class="campo"><span>CPF</span><input class="entrada" type="tel" autocomplete="off" maxlength="14" data-foco bind:value={numero} oninput={() => (numero = cpf(numero))} /></label>{/if}
      {#if lugarFalta}<Lugar {v} foco={!cpfFalta} />{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>{#if indo}<span class="girando"></span>{/if}Guardar na ficha</button>
    </form>
  {/snippet}
</Pop>
