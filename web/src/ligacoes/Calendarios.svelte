<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import Segmento from '../pecas/Segmento.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import { quandoFoi, type CalendarioFora } from './tipos';
  import UmaVez from './UmaVez.svelte';

  /** A agenda no calendário do celular, só para olhar. O endereço é a chave: quem o tem, lê. */
  const { onmudou }: { onmudou: () => void } = $props();
  const f = new Fonte<{ itens: CalendarioFora[] }>(() => '/ligacoes/calendarios');
  onMount(() => void f.olha());
  let quem = $state<Id | ''>('');
  let mostra = $state<'ocupado' | 'iniciais'>('ocupado');
  let feito = $state.raw<CalendarioFora | null>(null);
  let apaga = $state<Id | null>(null);
  let indo = $state(false);
  let erro = $state('');
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  const nome = (c: CalendarioFora): string => c.profissional ?? 'Todo mundo que atende';
  async function vai(q: () => Promise<unknown>): Promise<void> {
    indo = true;
    erro = '';
    try {
      await q();
      onmudou();
      await f.olha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Espera {f} n={2} />
{#if f.v}
  {#if feito?.endereco}
    <UmaVez nome="O endereço de {nome(feito)}" valor={feito.endereco} foco nota="Aparece uma vez só. Mande apenas para quem pode ver esta agenda." />
    <div class="linha quebra"><a class="bt" href={feito.endereco.replace(/^https?:/, 'webcal:')}>Abrir no calendário deste aparelho</a><button class="bt solto" onclick={() => (feito = null)}>Criar outro</button></div>
    <p class="apoio">No Google, abra Outras agendas, Por URL, e cole. Ele olha de novo a cada poucas horas, então uma mudança de última hora pode demorar a aparecer.</p>
  {:else}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void vai(async () => { feito = await pede<CalendarioFora>('POST', '/ligacoes/calendarios', { id: uuid7(), profissional_id: quem || null, mostra }, { repete: true }); }); }}>
      <label class="campo"><span>Agenda de</span><select class="entrada" data-foco bind:value={quem}><option value="">Todo mundo que atende</option>{#each agenda.profissionais as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>
      <div class="campo"><span>Cada horário aparece como</span><Segmento nome="Cada horário aparece como" opcoes={[{ v: 'ocupado', t: 'Ocupado' }, { v: 'iniciais', t: 'Iniciais do paciente' }]} valor={mostra} onmuda={(x) => (mostra = x)} /></div>
      <div class="amostra" aria-hidden="true"><i></i><span><b>{mostra === 'ocupado' ? 'Ocupado' : 'N. C.'}</b>10:20 às 10:50</span></div>
      <button class="bt tinta todo" disabled={indo}>Criar o endereço</button>
    </form>
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if f.v.itens.length}<ul>{#each f.v.itens as c (c.id)}<li><span class="cresce"><b>{nome(c)}</b><small>{#if c.quem_ativo === false}Parado: {c.quem} saiu da equipe. {/if}{c.mostra === 'ocupado' ? 'Mostra só Ocupado' : 'Mostra as iniciais'}. {c.lido_em ? `Lido ${quando(c.lido_em)}` : 'Nenhum calendário leu ainda'}.</small></span>{#if apaga === c.id}<button class="bt critico" disabled={indo} onclick={() => vai(async () => { await pede('DELETE', `/ligacoes/calendarios/${c.id}`, undefined, { repete: false }); if (feito?.id === c.id) feito = null; apaga = null; avisos.mostra('Endereço apagado. Quem o tinha já não vê a agenda.'); })}>Apagar mesmo</button><button class="bt" onclick={() => (apaga = null)}>Deixar</button>{:else}<button class="bt solto" onclick={() => (apaga = c.id)}>Apagar</button>{/if}</li>{/each}</ul>{/if}
{/if}

<style>
  .pilha {
    gap: 16px;
  }
  .amostra {
    display: flex;
    gap: 10px;
    width: 200px;
    padding: 8px 10px 8px 6px;
    border: 1px solid var(--linha);
    border-radius: var(--r-p);
    font-size: 13px;
  }
  .amostra i {
    width: 3px;
    border-radius: 2px;
    background: var(--tinta-2);
  }
  .amostra b {
    display: block;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 56px;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
