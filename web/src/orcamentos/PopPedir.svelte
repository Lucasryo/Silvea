<script lang="ts">
  import { onMount } from 'svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { tudo } from '../dinheiro/fonte.svelte';
  import Quando from '../dinheiro/Quando.svelte';
  import type { Convenio, Guia } from '../dinheiro/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { somaDias } from '../nucleo/tempo';
  import type { Dia, Procedimento } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  const { de, onfecha, onmudou }: { de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const id = uuid7();
  let convenios = $state.raw<Convenio[]>([]);
  let paciente = $state.raw<{ id: string; nome: string } | null>(null);
  let nova = $state<string | null>(null);
  let convenio = $state<string | null>(null);
  let descricao = $state('');
  let servicos = $state.raw<Procedimento[]>([]);
  let servico = $state('');
  let sessoes = $state(1);
  let dia = $state<Dia | ''>(sessao.hoje);
  let erro = $state('');
  let indo = $state(false);
  onMount(() => void tudo<Procedimento>('/procedimentos').then((r) => (servicos = r.itens.filter((p) => p.ativo !== false)), () => {}));
  onMount(() => void tudo<Convenio>('/convenios').then((r) => (convenios = r.itens.filter((c) => c.ativo)), (e) => (erro = recado(e))));
  /** O convênio da ficha já vem marcado. Trocar é um toque. */
  function escolhe(p: { id: string; nome: string; nome_social: string | null; convenio_id?: string | null } | null): void {
    paciente = p && { id: p.id, nome: p.nome_social ?? p.nome };
    const dela = convenios.find((c) => c.id === p?.convenio_id)?.id;
    if (dela) convenio = dela;
  }
  const vale = $derived(paciente && convenio && descricao.trim().length > 1 && !indo);
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      await pede<Guia>('POST', '/autorizacoes', { id, paciente_id: paciente!.id, convenio_id: convenio, descricao: descricao.trim(), sessoes, pedida_em: dia || null, procedimento_id: servico || null }, { repete: true });
      fecha();
      onmudou();
      avisos.mostra('Pedido anotado. A conta de dias começa agora');
    } catch (x) {
      erro = recado(x);
    } finally {
      indo = false;
    }
  }
</script>

<Pop capa="papel" titulo="Pedir autorização" sub="Aqui fica o acompanhamento. O pedido em si é feito no canal do convênio." tipo="centro" largura={460} {de} {onfecha}>
  {#snippet children(fecha)}
    {#if nova !== null}
      {#await import('../pecas/NovoPaciente.svelte') then { default: NovoPaciente }}<NovoPaciente nome={nova} onpronto={(p) => { escolhe(p); nova = null; }} />{/await}<button class="bt solto todo" onclick={() => (nova = null)}>Voltar</button>
    {:else}<form class="pilha" onsubmit={(e) => manda(e, fecha)}>
      {#key paciente?.id}<AchaPaciente escolhido={paciente} foco={!paciente} onescolhe={escolhe} onnovo={sessao.pode('EditarPaciente') ? (n) => (nova = n) : undefined} />{/key}
      {#if convenios.length}<Chips nome="Convênio" opcoes={convenios.map((c) => ({ v: c.id, t: c.nome }))} valor={convenio} onmuda={(v) => (convenio = v)} />{:else if !erro}<p class="apoio">Nenhum convênio cadastrado. Inclua um em Serviços e preços.</p>{/if}
      {#if servicos.length}<label class="campo"><span>Serviço</span><select class="entrada" bind:value={servico} onchange={() => { if (!descricao.trim()) descricao = servicos.find((p) => p.id === servico)?.nome ?? ''; }}><option value="">Outro, escrito abaixo</option>{#each servicos as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>{/if}
      <label class="campo"><span>O que foi pedido</span><input class="entrada" maxlength="160" placeholder="O nome do procedimento" bind:value={descricao} /></label>
      <div class="campo"><span>Sessões</span><Passo nome="Sessões" texto={String(sessoes)} menos={sessoes > 1} mais={sessoes < 999} onmenos={() => sessoes--} onmais={() => sessoes++} /></div>
      <Quando nome="Pedida em" opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: somaDias(sessao.hoje, -1), t: 'Ontem' }]} valor={dia} max={sessao.hoje} onmuda={(d) => (dia = d)} />
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !vale && !indo}<p class="miudo" role="status">{!paciente ? 'Escolha para quem é.' : !convenio ? 'Escolha o convênio.' : 'Diga o que precisa de autorização.'}</p>{/if}
      <button class="bt tinta todo" disabled={!vale}>Começar a acompanhar</button>
    </form>{/if}
  {/snippet}
</Pop>
