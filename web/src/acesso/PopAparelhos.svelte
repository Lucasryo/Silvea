<script lang="ts">
  import Item from '../config/Item.svelte';
  import type { SessaoAberta } from '../gestao/tipos';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /** Onde a pessoa está dentro, aparelho por aparelho. */
  interface Props { sessoes: SessaoAberta[]; visto: Id[]; indo: boolean; dia: (q: string) => string; faz: (q: string) => string; de: Origem; onfecha: () => void; onencerra: (corpo: object, diz: string) => Promise<void> }
  const { sessoes, visto, indo, dia, faz, de, onfecha, onencerra }: Props = $props();
  const p = $derived(sessoes[0]!.pessoa);
  const minha = $derived(sessoes.some((x) => x.minha));
</script>

<Pop titulo={p.nome} sub="Dentro em {plural(sessoes.length, 'aparelho', 'aparelhos')}" {de} tipo="gaveta" largura={500} {onfecha} pe={minha ? undefined : pe}>
  {#snippet children()}
    <div class="caixa">
      {#each sessoes as x (x.id)}
        <Item nome={x.aparelho.nome} diz="{x.minha ? 'É este aqui' : `Usou ${faz(x.visto_em)}`}. Aberto desde {dia(x.desde)}{x.sinais.length && !visto.includes(x.id) ? '. Fora do costume' : ''}" tom={x.sinais.length && !visto.includes(x.id) ? 'atencao' : ''}>
          {#if !x.minha && sessoes.length > 1}<button class="bt" disabled={indo} onclick={() => onencerra({ sessao_id: x.id }, 'Aparelho encerrado.')}>Encerrar</button>{/if}
        </Item>
      {/each}
    </div>
  {/snippet}
</Pop>
{#snippet pe(fecha: () => void)}<button class="bt critico" disabled={indo} onclick={async () => { await onencerra({ usuario_id: p.id }, `${primeiro(p.nome)} saiu de todos os aparelhos.`); fecha(); }}>Encerrar {sessoes.length === 1 ? 'o acesso' : 'todos'}</button>{/snippet}

<style>
  .caixa {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
</style>
