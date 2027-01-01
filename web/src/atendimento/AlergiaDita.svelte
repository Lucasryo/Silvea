<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';

  /** O texto da consulta diz uma alergia que a ficha não tem. Nada se assina até a pessoa registrar ou dizer que não é dela. */
  interface Props { paciente: Id; nome: string; ditas: string[]; onmuda: () => Promise<void>; /** Não é desta pessoa: guarda a resposta. */ onoutro: (s: string) => Promise<void> }
  const { paciente, nome, ditas, onmuda, onoutro }: Props = $props();
  let indo = $state('');
  let erro = $state('');
  async function registra(substancia: string): Promise<void> {
    if (indo) return;
    indo = substancia;
    erro = '';
    try {
      await pede('POST', `/pacientes/${paciente}/alergias`, { id: uuid7(), substancia, reacao: null, gravidade: 'desconhecida' }, { repete: true });
      await onmuda();
      avisos.mostra(`Alergia a ${substancia.toLowerCase()} registrada`);
    } catch (e) {
      erro = recado(e);
    }
    indo = '';
  }
  async function naoE(s: string): Promise<void> {
    if (indo) return;
    indo = `de outro ${s}`;
    erro = '';
    await onoutro(s).catch((e: unknown) => (erro = recado(e)));
    indo = '';
  }
</script>

{#each ditas as s (s)}
  <section class="dita sobe" role="alert">
    <p class="linha"><Icone nome="alerta" /><span class="cresce"><b>Você escreveu alergia a {s.toLowerCase()}.</b> Ainda não está na ficha de {primeiro(nome)}, e a receita só confere com o que está lá.</span></p>
    <div class="linha quebra"><button type="button" class="bt tinta cresce" disabled={Boolean(indo)} onclick={() => void registra(s)}>{indo === s ? 'Registrando' : `Registrar ${s.toLowerCase()} na ficha`}</button><button type="button" class="bt" disabled={Boolean(indo)} onclick={() => void naoE(s)}>Não é alergia de {primeiro(nome)}</button></div>
  </section>
{/each}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

<style>
  .dita {
    display: grid;
    gap: 10px;
    padding: 14px;
    border-radius: var(--r-g);
    background: var(--critico-suave);
    color: var(--critico);
    font-size: 13.5px;
  }
  p {
    align-items: flex-start;
  }
  b {
    font-weight: 600;
  }
</style>
