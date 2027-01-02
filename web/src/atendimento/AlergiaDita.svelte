<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { primeiro } from '../nucleo/texto';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { AlergiaEscrita, Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { noDia, registraAlergia, semRepetir } from './alergia';

  /** Um texto diz uma alergia que a ficha não tem: o desta consulta, ou outro de antes. Nada se assina até a pessoa registrar ou dizer que não é dela. */
  interface Props { paciente: Id; nome: string; ditas?: string[]; /** As de outro texto da pessoa, com o dia e a frase. */ escritas?: AlergiaEscrita[] | undefined; onmuda: () => Promise<void>; /** A desta consulta não é desta pessoa: guarda a resposta. */ onoutro?: (s: string) => Promise<void> }
  const { paciente, nome, ditas = [], escritas, onmuda, onoutro }: Props = $props();
  const antigas = $derived(semRepetir(escritas, ditas));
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
    const x = antigas.find((y) => y.substancia === s);
    try {
      if (x) {
        await pede('POST', `/pacientes/${paciente}/alergias-de-outro`, { substancia: s, frases: x.vezes.map((v) => v.id) }, { repete: true });
        await onmuda();
      } else await onoutro?.(s);
    } catch (e) {
      erro = recado(e);
    }
    indo = '';
  }
</script>

{#snippet responde(s: string)}
  {#if registraAlergia()}<div class="linha quebra"><button type="button" class="bt tinta cresce" disabled={Boolean(indo)} onclick={() => void registra(s)}>{indo === s ? 'Registrando' : `Registrar ${s.toLowerCase()} na ficha`}</button>{#if sessao.pode('EditarProntuario')}<button type="button" class="bt" disabled={Boolean(indo)} onclick={() => void naoE(s)}>Não é alergia de {primeiro(nome)}</button>{/if}</div>{/if}
{/snippet}
{#each ditas as s (s)}
  <section class="dita sobe" role="alert">
    <p class="linha"><Icone nome="alerta" /><span class="cresce"><b>Você escreveu alergia a {s.toLowerCase()}.</b> Ainda não está na ficha de {primeiro(nome)}, e a receita só confere com o que está lá.</span></p>
    {@render responde(s)}
  </section>
{/each}
{#each antigas as x (x.substancia)}
  <section class="dita sobe" role="alert">
    <p class="linha"><Icone nome="alerta" /><span class="cresce">{#each x.vezes as v, i (v.id)}{#if v.frase}<span class="vez"><b>{noDia(v.em)} {v.de === 'resposta' ? 'respondeu no celular' : 'está escrito'}:</b> <q>{v.frase}</q></span>{:else if !i}<b>Outro registro desta clínica diz alergia a {x.substancia.toLowerCase()}.</b>{/if}{/each} A ficha de {primeiro(nome)} não tem {x.substancia.toLowerCase()}.</span></p>
    {@render responde(x.substancia)}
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
  .vez {
    display: block;
    margin-bottom: 4px;
    overflow-wrap: anywhere;
  }
</style>
