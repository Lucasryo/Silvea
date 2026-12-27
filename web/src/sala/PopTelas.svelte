<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import Chave from '../modulos/Chave.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, partes } from '../nucleo/tempo';
  import type { Id, Instante } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { chamadas } from './chamadas.svelte';

  /** Ligar uma televisão à clínica: ela mostra seis números, a recepção escreve aqui, pronto. */
  interface Tela { id: Id; nome: string; recado: string | null; so_o_primeiro: boolean; ligada_em: Instante; por: string; versao: number }
  const { de, onfecha }: { de: Origem; onfecha: () => void } = $props();
  let telas = $state.raw<Tela[] | null>(null);
  let codigo = $state('');
  let nome = $state('Recepção');
  let nova = $state(false);
  let erro = $state('');
  let indo = $state(false);
  let muda = $state<Tela | null>(null);
  const endereco = `${location.host}/tv`;
  async function busca(): Promise<void> {
    try {
      telas = (await le<{ itens: Tela[] }>('/telas')).itens;
      nova ||= !telas.length;
      chamadas.televisao = telas.length > 0;
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
  async function faz(f: () => Promise<unknown>): Promise<boolean> {
    if (indo) return false;
    indo = true;
    erro = '';
    try {
      await f();
      await busca();
      return true;
    } catch (e) {
      erro = recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  async function liga(): Promise<void> {
    if (await faz(() => pede('POST', '/telas/ligar', { codigo, nome }))) {
      codigo = '';
      nova = false;
      avisos.mostra(`${nome} está ligada`);
    }
  }
</script>

<Pop capa="aparelho" titulo="Tela da sala" sub="Chama pelo nome e mostra o código de chegada" tipo="centro" {de} largura={420} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      {#each telas ?? [] as t (t.id)}
        <section>
          {#if muda?.id === t.id}
            <form class="pilha" onsubmit={async (e) => { e.preventDefault(); const m = muda; if (m && (await faz(() => pede('PATCH', `/telas/${m.id}`, { versao: m.versao, nome: m.nome, recado: m.recado, so_o_primeiro: m.so_o_primeiro })))) muda = null; }}>
              <label class="campo"><span>Nome</span><input class="entrada" maxlength="60" bind:value={muda.nome} /></label>
              <label class="campo"><span>Recado para a sala</span><textarea class="entrada" rows="2" maxlength="160" placeholder="Fique à vontade, tem café na mesa ao lado." bind:value={muda.recado}></textarea></label>
              <div class="linha larga"><span class="cresce"><b>Só o primeiro nome</b><small class="apoio">Sem a inicial do sobrenome.</small></span><Chave nome="Só o primeiro nome" on={muda.so_o_primeiro} onmuda={() => muda && (muda.so_o_primeiro = !muda.so_o_primeiro)} /></div>
              <div class="linha"><button type="button" class="bt cresce" onclick={() => (muda = null)}>Voltar</button><button class="bt tinta cresce" disabled={indo}>Guardar</button></div>
              <button type="button" class="bt critico" disabled={indo} onclick={async () => { if (await faz(() => pede('POST', `/telas/${t.id}/desligar`))) { muda = null; avisos.mostra(`${t.nome} foi desligada`); } }}>Desligar esta tela</button>
            </form>
          {:else}
            <div class="linha"><span class="cresce"><b>{t.nome}</b><small class="apoio">{t.recado ?? `Ligada ${diaFalado(partes(t.ligada_em, sessao.fuso).dia, sessao.hoje).toLowerCase()} por ${t.por.split(' ')[0]}`}</small></span><button class="bt" onclick={() => (muda = { ...t })}>Mudar</button></div>
          {/if}
        </section>
      {/each}
      {#if nova}
        <form class="nova" onsubmit={(e) => { e.preventDefault(); void liga(); }}>
          <ol>
            <li><p>Na televisão, abra <b>{endereco}</b></p></li>
            <li><p>Escreva aqui o número que aparecer</p><!-- svelte-ignore a11y_autofocus --><input class="entrada codigo" aria-label="Número da tela" inputmode="numeric" autocomplete="off" placeholder="000 000" autofocus value={codigo.replace(/(\d{3})(\d)/, '$1 $2')} oninput={(e) => { codigo = e.currentTarget.value.replace(/\D/g, '').slice(0, 6); e.currentTarget.value = codigo.replace(/(\d{3})(\d)/, '$1 $2'); }} /></li>
            <li><label class="campo"><span>Dê um nome a ela</span><input class="entrada" maxlength="60" bind:value={nome} /></label></li>
          </ol>
          <button class="bt tinta todo" disabled={indo || codigo.length < 6 || nome.trim().length < 2}>Ligar a tela</button>
        </form>
      {:else if telas}<button class="bt" onclick={() => (nova = true)}>Ligar outra tela</button>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <p class="apoio">Na sala aparecem só o primeiro nome, a inicial do sobrenome, a sala e quem atende. Nunca o motivo da {pal.ato}.</p>
    </div>
  {/snippet}
</Pop>

<style>
  section {
    padding: 12px 0;
    border-bottom: 1px solid var(--linha);
  }
  section b,
  small {
    display: block;
  }
  ol {
    display: grid;
    gap: 18px;
    margin-bottom: 20px;
    counter-reset: p;
  }
  li {
    display: grid;
    grid-template-columns: 26px 1fr;
    gap: 6px;
    counter-increment: p;
  }
  li::before {
    content: counter(p);
    grid-row: 1 / 9;
    color: var(--link);
    font-weight: 650;
  }
  .codigo {
    font-size: 26px;
    font-weight: 600;
    letter-spacing: 0.06em;
    font-variant-numeric: tabular-nums;
  }
</style>
