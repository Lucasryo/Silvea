<script lang="ts">
  import { untrack } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { instante, partes } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { COSTUMA, PRONTOS, PRONTOS_BICHO, TIPOS } from './regra';
  import type { Pedido } from './tipos';

  /** Pedir é escolher duas palavras. O nome vai sozinho para a lista do aparelho, e a imagem volta para cá. */
  interface Props { paciente: string; nome: string; atendimento: string | null; de: Origem; onpediu: (p: Pedido) => void; onfecha: () => void }
  const { paciente, nome, atendimento, de, onpediu, onfecha }: Props = $props();
  const primeiros = sessao.areas.flatMap((a) => COSTUMA[a] ?? []);
  const tipos = [...TIPOS].sort((x, y) => (primeiros.indexOf(x[0]) + 99) % 100 - ((primeiros.indexOf(y[0]) + 99) % 100)).filter(([m]) => (m !== 'IO' && m !== 'PX') || sessao.areas.includes('odonto') || primeiros.includes(m));
  let modalidade = $state(tipos[0]![0]);
  let descricao = $state('');
  let indicacao = $state('');
  let porque = $state(false);
  let marcado = $state(false);
  let dia = $state(untrack(() => sessao.hoje));
  let hora = $state(untrack(() => `${String(Math.min(23, Math.floor(partes(sessao.agora, sessao.fuso).min / 60) + 1)).padStart(2, '0')}:00`));
  let indo = $state(false);
  let erro = $state('');
  const id = uuid7();
  const prontos = $derived((pal.bicho ? PRONTOS_BICHO : PRONTOS)[modalidade] ?? []);
  async function manda(fecha: () => void): Promise<void> {
    if (!descricao.trim() || indo) return;
    indo = true;
    erro = '';
    const [h, m] = hora.split(':').map(Number);
    try {
      const p = await pede<Pedido>('POST', `/pacientes/${paciente}/imagens/pedidos`, { id, atendimento_id: atendimento, modalidade, descricao: descricao.trim(), indicacao: indicacao.trim() || null, comeca_em: marcado ? instante(dia, (h ?? 0) * 60 + (m ?? 0), sessao.fuso) : null });
      avisos.mostra(`${p.descricao} pedido. ${nome.split(' ')[0]} já está na lista do aparelho.`);
      onpediu(p);
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo="Pedir exame de imagem" sub={nome} {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <form onsubmit={(e) => { e.preventDefault(); void manda(fecha); }}>
      <div class="grupo" role="radiogroup" aria-label="Tipo de exame">{#each tipos as [m, t] (m)}<button type="button" class="pilula" role="radio" aria-checked={modalidade === m} onclick={() => { modalidade = m; descricao = ''; }}>{t}</button>{/each}</div>
      <label class="campo"><span>De quê</span><input class="entrada" bind:value={descricao} maxlength="64" placeholder={prontos[0] ?? 'Exame'} data-foco autocomplete="off" /></label>
      {#if prontos.length}<div class="grupo">{#each prontos as x (x)}<button type="button" class="pilula" aria-pressed={descricao === x} onclick={() => (descricao = x)}>{x}</button>{/each}</div>{/if}
      {#if porque}<label class="campo"><span>Por que pedir</span><textarea class="entrada" rows="2" maxlength="500" bind:value={indicacao}></textarea><small class="apoio">Fica no prontuário. Não vai para o aparelho.</small></label>{/if}
      {#if marcado}<div class="linha"><Data nome="Dia" valor={dia} min={sessao.hoje} onmuda={(d) => (dia = d)} /><input class="entrada hora" type="time" bind:value={hora} aria-label="Hora" /></div>{/if}
      {#if !porque || !marcado}<p class="mais">{#if !porque}<button type="button" class="bt solto" onclick={() => (porque = true)}>Dizer por quê</button>{/if}{#if !marcado}<button type="button" class="bt solto" onclick={() => (marcado = true)}>Para outro dia</button>{/if}</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!descricao.trim() || indo}>{marcado ? 'Marcar o exame' : 'Pedir agora'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  form {
    display: grid;
    gap: 14px;
  }
  .grupo {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .hora {
    width: 110px;
  }
  .mais {
    display: flex;
    gap: 4px;
    margin-left: -10px;
  }
</style>
