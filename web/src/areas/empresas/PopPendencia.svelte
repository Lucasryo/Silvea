<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import QuemQuando from './QuemQuando.svelte';
  import type { Pendencia } from './tipos';

  /** O que falta, com quem e até quando. Serve para o que veio da visita e para o que se lembrou depois. */
  const { p = null, empresa, nomes = [], de, onfecha, onpronto }: { p?: Pendencia | null; empresa: { id: Id; nome: string }; nomes?: string[]; de: Origem; onfecha: () => void; onpronto: (p: Pendencia) => void } = $props();
  // svelte-ignore state_referenced_locally
  let texto = $state(p?.texto ?? '');
  // svelte-ignore state_referenced_locally
  let quem = $state(p?.quem ?? '');
  // svelte-ignore state_referenced_locally
  let ate = $state<string | null>(p?.ate ?? null);
  let erro = $state('');
  let indo = $state(false);
  const id = uuid7();
  const vale = $derived(texto.trim().length > 1 && quem.trim() && ate);
  async function guarda(fecha: () => void, situacao?: Pendencia['situacao']): Promise<void> {
    indo = true;
    erro = '';
    const corpo = { texto: texto.trim(), quem: quem.trim(), ate };
    try {
      const r = await (p ? pede<Pendencia>('PATCH', `/empresas/pendencias/${p.id}`, { versao: p.versao, ...(situacao ? { situacao } : corpo) }, { repete: true }) : pede<Pendencia>('POST', `/empresas/${empresa.id}/pendencias`, { id, ...corpo }, { repete: true }));
      fecha();
      onpronto(r);
      avisos.mostra(situacao === 'resolvida' ? `Acertado em ${empresa.nome}` : situacao ? 'Voltou para o que falta acertar' : 'Pendência guardada');
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="tarefa" titulo={p ? 'O que falta acertar' : 'Anotar o que falta'} sub={empresa.nome} {de} tipo="centro" largura={440} {onfecha}>
  <div class="pilha">
    <label class="campo"><span>O que falta</span><textarea class="entrada" rows="3" maxlength="500" data-foco={!p || undefined} placeholder="Trocar a borracha da porta da câmara fria" bind:value={texto}></textarea></label>
    <QuemQuando {quem} {ate} {nomes} base={sessao.hoje} onquem={(t) => (quem = t)} onate={(d) => (ate = d)} />
    {#if p?.onde}<p class="miudo">Na norma: {p.onde}.</p>{/if}
    {#if p?.resolvida_em}<p class="apoio">Acertado em {diaCheio(partes(p.resolvida_em, sessao.fuso).dia)}.</p>{/if}
    {#if p?.visita_id}<button class="bt solto visita" onclick={() => rota.vai(`/empresas/visitas/${p.visita_id}`)}>Ver a visita em que apareceu</button>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </div>
  {#snippet pe(fecha)}
    {#if p}<button class="bt" disabled={indo} onclick={() => guarda(fecha, p.situacao === 'aberta' ? 'resolvida' : 'aberta')}>{p.situacao === 'aberta' ? 'Acertou' : 'Voltar para o que falta'}</button><span class="cresce"></span>{/if}
    <button class="bt tinta" disabled={indo || !vale} onclick={() => guarda(fecha)}>Guardar</button>
  {/snippet}
</Pop>

<style>
  textarea {
    resize: vertical;
  }
  .visita {
    justify-self: start;
    margin-left: -13px;
  }
</style>
