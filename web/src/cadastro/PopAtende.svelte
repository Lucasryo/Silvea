<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { duracao } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import type { Atende } from '../primeiro/passos';
  import { CONSELHOS, maiuscula } from './campos';

  /** Alguém passa a ter agenda. Nasce com o horário da clínica e com todos os tipos de atendimento. */
  interface Props { livres: PessoaDaEquipe[]; comeca?: PessoaDaEquipe | null; de: Origem; onfecha: () => void; onpronto: (a: Atende) => void }
  const { livres, comeca = null, de, onfecha, onpronto }: Props = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let quem = $state<Id | ''>(comeca?.id ?? '');
  // svelte-ignore state_referenced_locally
  let nome = $state(comeca?.nome ?? '');
  let conselho = $state('');
  let numero = $state('');
  let uf = $state('');
  let dura = $state(0);
  /** A primeira sala sem dono. Com uma só, é ela, e nem se pergunta. */
  let sala = $state<Id | ''>((agenda.salas.find((s) => !agenda.profissionais.some((p) => p.sala_id === s.id)) ?? agenda.salas[0])?.id ?? '');
  let erro = $state('');
  let indo = $state(false);
  // Quem já tem acesso traz o nome junto. Quem não tem atende do mesmo jeito.
  function troca(x: Id | ''): void {
    quem = x;
    const p = livres.find((l) => l.id === x);
    if (p) nome = p.nome;
  }
  async function cria(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (conselho && (!numero.trim() || uf.length !== 2)) return void (erro = 'Falta o número e o estado do registro.');
    indo = true;
    erro = '';
    try {
      const a = await pede<Atende>('POST', '/profissionais', { id, nome: nome.trim(), ...(quem && { usuario_id: quem }), ...(sala && { sala_id: sala }), ...(dura && { duracao_min: dura }), ...(conselho && { conselho, numero: numero.trim(), uf }) }, { repete: true });
      onpronto(a);
      void agenda.recarrega();
      fecha();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop titulo="Quem atende" sub="Ganha uma coluna na agenda, no horário da clínica." {de} tipo="gaveta" largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => cria(e, fecha)}>
      {#if livres.length}<label class="campo"><span>Já entra no sistema?</span><select class="entrada" value={quem} onchange={(e) => troca(e.currentTarget.value)}><option value="">Não, só atende</option>{#each livres as l (l.id)}<option value={l.id}>Sim, é {l.nome}</option>{/each}</select></label>{/if}
      <label class="campo"><span>Nome</span><input class="entrada" required minlength="2" maxlength="120" autocomplete="off" data-foco bind:value={nome} placeholder="Como sai no papel" /></label>
      <div class="campo"><span>Conselho</span><div class="opcoes" role="group" aria-label="Conselho">{#each CONSELHOS as c (c)}<button type="button" class="pilula" aria-pressed={conselho === c} onclick={() => (conselho = conselho === c ? '' : c)}>{c}</button>{/each}</div></div>
      {#if conselho}<div class="dois surge"><label class="campo"><span>Número</span><input class="entrada" maxlength="20" autocomplete="off" value={numero} oninput={(e) => (numero = e.currentTarget.value = maiuscula(e.currentTarget.value))} /></label><label class="campo"><span>Estado</span><input class="entrada" maxlength="2" autocomplete="off" value={uf} oninput={(e) => (uf = e.currentTarget.value = maiuscula(e.currentTarget.value.replace(/[^a-z]/gi, '')))} /></label></div>
      {:else}<p class="miudo">Sem o registro, receita e atestado saem incompletos. Dá para pôr depois, em Equipe.</p>{/if}
      {#if agenda.salas.length > 1}<label class="campo"><span>Sala</span><select class="entrada" bind:value={sala}><option value="">Sem sala fixa</option>{#each agenda.salas as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></label>{/if}
      <div class="linha larga"><span class="rotulo">Quanto dura a consulta</span><Passo nome="Duração" texto={dura ? duracao(dura) : 'Como a clínica'} menos={dura > 0} mais={dura < 120} onmenos={() => (dura = dura <= 15 ? 0 : dura - 5)} onmais={() => (dura = dura ? dura + 5 : 15)} /></div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>Pôr na agenda</button>
    </form>
  {/snippet}
</Pop>

<style>
  .opcoes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 96px;
    gap: 12px;
  }
  .rotulo {
    margin: 0;
  }
</style>
