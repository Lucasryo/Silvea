<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /** Ficha que não se usa mais. Nada se apaga: some da frente e volta quando quiser. */
  interface Props { nome: string; ativo: boolean; falecido: string | null; de: Origem; onguarda: (m: Record<string, unknown>, diz: string) => Promise<void>; onfecha: () => void }
  const { nome, ativo, falecido, de, onguarda, onfecha }: Props = $props();
  // svelte-ignore state_referenced_locally
  let dia = $state(falecido ?? '');
  let quer = $state<'parar' | 'falecimento' | null>(null);
  let erro = $state('');
  let indo = $state(false);
  // svelte-ignore state_referenced_locally
  const parada = !ativo || Boolean(falecido);
  async function faz(m: Record<string, unknown>, diz: string, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await onguarda(m, diz);
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={parada ? 'Voltar a usar a ficha?' : `Parar de usar a ficha de ${primeiro(nome)}?`} sub="A história continua inteira, e você pode voltar atrás." {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if parada}<button class="bt tinta todo" data-foco disabled={indo} onclick={() => faz({ ativo: true, falecido_em: null }, 'A ficha voltou a ser usada.', fecha)}>Voltar a usar</button>
      {:else}
        <button class="pilula" aria-pressed={quer === 'parar'} onclick={() => (quer = 'parar')}>Não vem mais à clínica</button>
        {#if pal.bicho}<p class="apoio">Se o animal morreu, registre o óbito no menu da ficha: os horários e os lembretes param juntos.</p>{:else}<button class="pilula" aria-pressed={quer === 'falecimento'} onclick={() => (quer = 'falecimento')}>Faleceu</button>{/if}
        {#if quer === 'falecimento'}<label class="campo surge"><span>Dia do falecimento</span><input class="entrada" type="date" max={sessao.hoje} bind:value={dia} /></label><p class="apoio">As mensagens param. Confira se há horário marcado.</p>{/if}
        <button class="bt tinta todo" disabled={indo} onclick={() => !quer ? (erro = 'Diga primeiro o que aconteceu.') : quer === 'falecimento' && !dia ? (erro = 'Escolha o dia do falecimento.') : faz(quer === 'parar' ? { ativo: false } : { falecido_em: dia }, 'Ficha guardada.', fecha)}>Guardar</button>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {/snippet}
</Pop>
