<script lang="ts">
  import { recado } from '../../nucleo/api';
  import type { Origem } from '../../pecas/lugar';
  import Abas from '../../pecas/novas/Abas.svelte';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import type { Avaliacao, Ficha } from '../tipos';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { fichasDaClinica } from './estado.svelte';
  import { daProfissao } from './regra';
  import { soCuida } from '../../atendimento/alergia';
  import NoTempo from './NoTempo.svelte';
  import Preenche from './Preenche.svelte';

  /** A ficha é ferramenta: abre por cima do atendimento quando a pessoa quer, e o texto continua onde estava. */
  interface Props { paciente: string; nome: string; atendimento?: string | null; ficha?: string | undefined; leitura?: boolean; de?: Origem | undefined; onfecha: () => void; onpronto?: (a: Avaliacao) => void; /** Uma medida saiu: quem mostra o resumo lê de novo. */ onmudou?: () => void; ontexto?: ((t: string) => void) | undefined }
  const { paciente, nome, atendimento = null, ficha, leitura = false, de, onfecha, onpronto, onmudou, ontexto }: Props = $props();
  let l = $state.raw<Ficha[] | null>(null);
  let erro = $state('');
  // svelte-ignore state_referenced_locally
  let qual = $state(ficha ?? (soCuida() ? 'sinais' : ''));
  /** A enfermagem não escreve no prontuário, e registra sinais, peso e triagem. */
  const escreve = (x: Ficha | undefined): boolean => (soCuida() ? Boolean(x?.enfermagem) : !leitura);
  let quer = $state<'medir' | 'tempo'>('medir');
  fichasDaClinica().then((t) => { const r = daProfissao(t, sessao.areas, qual); l = r; if (!r.some((f) => f.id === qual)) qual = r[0]?.id ?? ''; }, (e: unknown) => (erro = recado(e)));
  const f = $derived(l?.find((x) => x.id === qual));
  const ver = $derived(escreve(f) ? quer : 'tempo');
</script>

<Pop titulo={f?.nome ?? 'Medidas'} sub={nome} {de} tipo="gaveta" largura={ver === 'medir' ? 900 : 760} {onfecha}>
  {#snippet children(fecha)}
    {#if erro}<p class="erro" role="alert">{erro}</p>
    {:else if !l}<Osso n={8} alto={36} />
    {:else if !f}<p class="apoio">Nenhuma ficha para as áreas desta clínica. A gerência escolhe a área em Módulos.</p>
    {:else}
      <div class="alto">
        {#if l.length > 1}<div class="linha quebra" role="group" aria-label="Qual ficha">{#each l as x (x.id)}<button class="pilula" aria-pressed={x.id === qual} onclick={() => (qual = x.id)}>{x.nome}</button>{/each}</div>{/if}
        {#if escreve(f)}<Abas nome="Ver" opcoes={[{ v: 'medir', t: 'Preencher' }, { v: 'tempo', t: 'No tempo' }]} valor={ver} onmuda={(v) => (quer = v)} />{:else if soCuida()}<p class="apoio">Esta ficha é de quem atende. O seu cargo registra sinais, peso e triagem.</p>{/if}
      </div>
      {#key qual}
        {#if ver === 'medir'}<Preenche ficha={f} {paciente} {atendimento} comTexto={Boolean(ontexto)} onpronto={(a, t) => { onpronto?.(a); onmudou?.(); if (t) ontexto?.(t); fecha(); }} />
        {:else}<NoTempo ficha={f} {paciente} {onmudou} />{/if}
      {/key}
    {/if}
  {/snippet}
</Pop>

<style>
  .alto {
    display: grid;
    gap: 10px;
    margin: -8px 0 14px;
  }
  .alto :global(.abas) {
    border-bottom: 1px solid var(--linha);
    margin: 0 -18px;
    padding: 0 8px;
  }
  .alto > .linha {
    padding-top: 8px;
  }
</style>
