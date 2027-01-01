<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';

  /** Ninguém perguntou de alergia ainda. A resposta entra aqui mesmo, na janela em que ela faz falta. */
  interface Props { paciente: Id; nome: string; /** O texto da consulta diz que não tem: falta só guardar. */ nega?: boolean; onmuda: () => Promise<void> }
  const { paciente, nome, nega = false, onmuda }: Props = $props();
  let sub = $state('');
  let indo = $state(false);
  let erro = $state('');
  async function faz(f: () => Promise<unknown>, diz: string): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await f();
      await onmuda();
      avisos.mostra(diz);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<form class="aqui sobe" onsubmit={(e) => { e.preventDefault(); const s = sub.trim(); if (s.length > 1) void faz(() => pede('POST', `/pacientes/${paciente}/alergias`, { id: uuid7(), substancia: s, reacao: null, gravidade: 'desconhecida' }, { repete: true }), `Alergia a ${s.toLowerCase()} registrada`); }}>
  {#if nega}<p><b>Você escreveu que {primeiro(nome)} nega alergia.</b> Guarde na ficha, e a receita passa a saber.</p>
  {:else}<p><b>Ninguém perguntou de alergia a {primeiro(nome)}.</b> Pergunte agora e guarde aqui.</p>{/if}
  <div class="linha">
    <input class="entrada cresce" aria-label="Tem alergia a" placeholder="Tem alergia a" maxlength="120" bind:value={sub} />
    {#if sub.trim().length > 1}<button class="bt tinta" disabled={indo}>Registrar</button>
    {:else}<button type="button" class={['bt', { tinta: nega }]} disabled={indo} onclick={() => void faz(() => pede('POST', `/pacientes/${paciente}/alergias/nenhuma`), 'Guardado: perguntei, e não tem alergia')}>{nega ? 'Guardar que não tem' : 'Não tem'}</button>{/if}
  </div>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</form>

<style>
  .aqui {
    display: grid;
    gap: 10px;
    padding: 14px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13.5px;
  }
  b {
    font-weight: 600;
  }
  .entrada {
    min-width: 0;
    background: var(--papel);
    color: var(--tinta);
  }
</style>
