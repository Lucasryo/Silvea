<script lang="ts">
  import { recado } from '../nucleo/api';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { gravador } from './gravador.svelte';

  /** A pergunta ao paciente vem escrita. Sem o sim dele, o microfone não abre. */
  interface Props { atendimento: Id; nome: string; de: Origem; onfecha: () => void }
  const { atendimento, nome, de, onfecha }: Props = $props();
  let indo = $state(false);
  let erro = $state('');
  async function comeca(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await gravador.comeca(atendimento, nome);
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo="Pergunte a {nome}" {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <blockquote class="sobe">Posso deixar o computador ouvir a consulta e escrever as anotações por mim? O som não fica guardado, e você pode pedir para parar quando quiser.</blockquote>
      <ul>
        <li class="sobe" style:--i={1}><Icone nome="escudo" t={18} />O som vira texto neste servidor e some na hora.</li>
        <li class="sobe" style:--i={2}><Icone nome="lixo" t={18} />O texto da conversa some sete dias depois da consulta.</li>
        <li class="sobe" style:--i={3}><Icone nome="lapis" t={18} />Nada entra na ficha sem você escolher.</li>
      </ul>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <div class="linha">
        <button class="bt tinta cresce" data-foco disabled={indo} onclick={() => void comeca(fecha)}>{indo ? 'Abrindo o microfone' : 'Disse que sim'}</button>
        <button class="bt" onclick={fecha}>Não quis</button>
      </div>
    </div>
  {/snippet}
</Pop>

<style>
  blockquote {
    margin: 0;
    padding: 16px 18px;
    border-radius: 6px var(--r-g) var(--r-g) var(--r-g);
    background: var(--suave);
    font-size: 15px;
    line-height: 1.5;
  }
  ul {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
    color: var(--tinta-2);
  }
  li {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .cresce {
    justify-content: center;
  }
</style>
