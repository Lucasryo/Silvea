<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import type { Regra } from '../gestao/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import type { Id } from '../nucleo/tipos';
  import Caminho from './Caminho.svelte';
  import Niveis from './Niveis.svelte';
  import ProvaNoPassado from './Prova.svelte';
  import { cabeNivel, limpa, pedacos, type Catalogo, type Lido, type Nivel, type Passo, type Prova, type Rotina } from './regra';

  /** Onde a rotina se desenha, se prova no passado e só então se liga. */
  interface Props { quando: string; cat: Catalogo; rotina?: Rotina | null; lido?: { texto: string; r: Lido } | null; onpronto: (r: Regra) => void; onvelha: () => void }
  const { quando, cat, rotina = null, lido = null, onpronto, onvelha }: Props = $props();
  const g = $derived(cat.prontas.find((x) => x.id === quando)!);
  // svelte-ignore state_referenced_locally
  let passos = $state.raw<Passo[]>(lido?.r.passos ?? rotina?.passos ?? g.passos.map(({ texto_da_casa: _, ...p }) => p));
  // svelte-ignore state_referenced_locally
  let nivel = $state<Nivel>((lido?.r.trechos.some((x) => x.o_que === 'nivel') ? lido.r.nivel : undefined) ?? rotina?.nivel ?? lido?.r.nivel ?? (cabeNivel('prepara', g.teto) ? 'prepara' : 'mostra'));
  // svelte-ignore state_referenced_locally
  let profissional = $state<Id | null>(rotina ? rotina.profissional_id : (lido?.r.profissional_id ?? null));
  const id = uuid7();
  let indo = $state(false);
  let erro = $state('');
  let prova = $state.raw<Prova | null>(null);
  onMount(() => void agenda.pronta);
  const agora = $derived(JSON.stringify([limpa(passos), nivel, profissional]));
  const mudou = $derived(!rotina || JSON.stringify([limpa(rotina.passos), rotina.nivel, rotina.profissional_id]) !== agora);
  const grande = $derived(prova && prova.exageros.length > 0);

  async function manda(corpo: Record<string, unknown>, disse: string, volta?: Record<string, unknown>): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = rotina ? await pede<Regra>('PATCH', `/regras/${rotina.id}`, { versao: rotina.versao, ...corpo }) : await pede<Regra>('POST', '/regras', { id, quando, acao: 'rotina', ...corpo }, { repete: true });
      onpronto(r);
      avisos.mostra(disse, () => void pede<Regra>('PATCH', `/regras/${r.id}`, { versao: r.versao, ...(volta ?? { ligada: false }) }).then(onpronto, (e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      if (ehErro(e, 'versao_antiga')) onvelha();
      erro = recado(e);
    }
    indo = false;
  }
  const desenho = (): Record<string, unknown> => ({ passos: limpa(passos), nivel, profissional_id: profissional });
  const guarda = (): Promise<void> => (rotina ? manda(desenho(), 'Rotina mudada.', { passos: limpa(rotina.passos), nivel: rotina.nivel, profissional_id: rotina.profissional_id }) : manda(desenho(), 'Rotina ligada. Vale do que acontecer agora em diante.'));
</script>

<div class="oficina">
  <div class="lado">
    {#if lido}
      <div class="disse surge">
        <p>{#each pedacos(lido.texto, lido.r.trechos) as x, i (i)}{#if x.o_que}<mark>{x.t}</mark>{:else}{x.t}{/if}{/each}</p>
        {#each lido.r.faltou as t (t)}<small class="falta">{t}</small>{/each}
        {#each lido.r.avisos as t (t)}<small>{t}</small>{/each}
        {#if lido.r.sobrou.length}<small>Não entendi: {lido.r.sobrou.join(', ')}.</small>{/if}
      </div>
    {/if}
    {#if lido && rotina}<p class="apoio">Você já tem esta rotina. Guardar troca o caminho dela pelo da frase.</p>{/if}
    {#if rotina?.parou}
      <div class="parou"><b>Parou sozinha</b><p>{rotina.parou.porque}</p><div class="linha quebra"><button class="bt" disabled={indo} onclick={() => manda({ segue: true }, 'A rotina segue por hoje.')}>Está certo, pode seguir hoje</button><button class="bt solto" disabled={indo} onclick={() => manda({ ligada: false }, 'Rotina desligada.', { ligada: true })}>Desligar</button></div></div>
    {/if}
    <Caminho {g} {cat} {passos} {profissional} onmuda={(p) => (passos = p)} onquem={(x) => (profissional = x)} />
    <Niveis valor={nivel} {g} whatsapp={cat.whatsapp} onmuda={(n) => (nivel = n)} />
  </div>
  <div class="passado">
    <ProvaNoPassado {quando} {passos} {nivel} {profissional} regra={rotina?.id ?? null} oncontou={(p) => (prova = p)} />
  </div>
  <footer>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if cat.paradas}<p class="apoio">Todas as rotinas estão paradas agora. Esta começa quando você soltar.</p>{/if}
    <div class="linha">
      {#if mudou}<button class="bt tinta cresce" disabled={indo || !prova} onclick={guarda}>{rotina ? 'Guardar a mudança' : grande ? 'Ligar com os freios' : 'Ligar daqui para a frente'}</button>
      {:else}<p class="apoio cresce">{rotina?.ligada ? 'Ligada.' : 'Desligada.'}</p>{/if}
      {#if rotina}<button class="bt" disabled={indo} onclick={() => manda({ ligada: !rotina!.ligada }, rotina!.ligada ? 'Rotina desligada.' : 'Rotina ligada. Vale do que acontecer agora em diante.', { ligada: rotina!.ligada })}>{rotina.ligada ? 'Desligar' : 'Ligar'}</button>{/if}
    </div>
  </footer>
</div>

<style>
  .oficina {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 22px;
  }
  .lado {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
    align-content: start;
  }
  .passado {
    min-width: 0;
    padding-top: 20px;
    border-top: 1px solid var(--linha);
  }
  .disse {
    display: grid;
    gap: 6px;
  }
  .disse p {
    font-size: 16px;
    font-weight: 500;
    line-height: 1.6;
  }
  mark {
    padding-bottom: 1px;
    background: linear-gradient(var(--cor), var(--cor)) 0 100% / 100% 2px no-repeat;
    color: inherit;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .falta {
    color: var(--atencao);
  }
  .parou {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .parou b {
    color: var(--atencao);
    font-weight: 600;
  }
  footer {
    position: sticky;
    bottom: -18px;
    display: grid;
    gap: 8px;
    margin: 0 -18px -18px;
    padding: 12px 18px 18px;
    border-top: 1px solid var(--linha);
    background: #fff;
  }
  @media (min-width: 1000px) {
    .oficina {
      grid-template: minmax(0, 1fr) auto / minmax(0, 5fr) minmax(0, 7fr);
      min-height: calc(100dvh - 124px);
      gap: 28px;
    }
    .passado {
      padding: 0 0 0 28px;
      border-top: 0;
      border-left: 1px solid var(--linha);
    }
    footer {
      grid-column: 1 / -1;
    }
  }
</style>
