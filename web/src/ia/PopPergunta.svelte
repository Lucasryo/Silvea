<script lang="ts">
  import { onMount } from 'svelte';
  import { recado } from '../nucleo/api';
  import type { Dia } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { decide, pergunta } from './pede.svelte';
  import type { Escolha } from './tipos';

  /** Uma pergunta em palavras abre o relatório que responde. A conta quem faz é o banco. */
  interface Props {
    hoje: Dia;
    relatorios: { id: string; nome: string; diz: string }[];
    pessoas: { id: string; nome: string }[];
    de: Origem;
    onfecha: () => void;
    onabre: (e: Escolha & { relatorio: string }, desfez: () => void) => void;
  }
  const { hoje, relatorios, pessoas, de, onfecha, onabre }: Props = $props();
  const IDEIAS = ['Quem mais faltou no mês passado?', 'Quanto entrou esta semana?', 'Como foi a espera nos últimos 90 dias?'];
  let texto = $state('');
  let indo = $state(false);
  let erro = $state('');
  const corta = new AbortController();
  onMount(() => () => corta.abort());
  async function manda(fecha: () => void): Promise<void> {
    if (texto.trim().length < 3 || indo) return;
    indo = true;
    erro = '';
    try {
      const p = await pergunta<Escolha>('/ia/perguntas', { texto: texto.trim(), hoje, relatorios, pessoas }, corta.signal);
      const e = p.resultado;
      if (e.relatorio) {
        decide(p.id, 1);
        onabre({ ...e, relatorio: e.relatorio }, () => decide(p.id, 0));
        fecha();
      } else erro = `${e.porque || 'Não entendi a pergunta.'} Tente de outro jeito ou escolha na lista.`;
    } catch (x) {
      if (!corta.signal.aborted) erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop titulo="O que você quer saber?" {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void manda(fecha); }}>
      <input class="entrada" data-foco maxlength="300" aria-label="Sua pergunta" placeholder="Pergunte com as suas palavras" bind:value={texto} disabled={indo} />
      {#if indo}<p class="linha" role="status"><Gota t={22} />Procurando o relatório certo</p>
      {:else if erro}<p class="erro" role="alert">{erro}</p>
      {:else if !texto}<div class="ideias">{#each IDEIAS as i, k (i)}<button type="button" class="sobe" style:--i={k} onclick={() => { texto = i; void manda(fecha); }}>{i}</button>{/each}</div>{/if}
      <div class="linha larga"><span class="miudo cresce">Só a pergunta sai daqui. Nenhum número da clínica vai junto.</span><button class="bt tinta" disabled={indo || texto.trim().length < 3}>Perguntar</button></div>
    </form>
  {/snippet}
</Pop>

<style>
  .ideias {
    display: grid;
    margin: 0 -10px;
  }
  .ideias button {
    min-height: var(--alvo);
    padding: 0 10px;
    border-radius: var(--r);
    text-align: left;
    color: var(--tinta-2);
  }
  .ideias button:hover {
    background: var(--nevoa);
    color: var(--tinta);
  }
</style>
