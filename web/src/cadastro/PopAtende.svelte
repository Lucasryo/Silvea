<script lang="ts">
  import { tick } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Passo from '../pecas/Passo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import type { Atende } from '../primeiro/passos';
  import { CONSELHOS, estadoDosColegas, leRegistro, maiuscula } from './campos';

  /** Alguém passa a ter agenda. Nasce com o horário da clínica e com os serviços da clínica, menos os de outra especialidade. */
  interface Props { livres: PessoaDaEquipe[]; comeca?: PessoaDaEquipe | null; pronto?: { nome: string; registro: string } | null; de: Origem; onfecha: () => void; onpronto: (a: Atende) => void }
  const { livres, comeca = null, pronto = null, de, onfecha, onpronto }: Props = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let quem = $state<Id | ''>(comeca?.id ?? '');
  // svelte-ignore state_referenced_locally
  let nome = $state(pronto?.nome ?? comeca?.nome ?? '');
  // svelte-ignore state_referenced_locally
  const lido = leRegistro(pronto?.registro ?? '');
  // svelte-ignore state_referenced_locally
  let conselho = $state(lido.conselho || (comeca?.cargo === 'Profissional' || (comeca?.cargo === 'Gerencia' && pal.sozinho) ? pal.conselho : ''));
  let numero = $state(lido.numero);
  let uf = $state(lido.uf);
  /** O conselho da profissão da clínica vem na frente: quase sempre é ele. */
  const primeiroODaCasa = [...CONSELHOS].sort((a, b) => Number(b === pal.conselho) - Number(a === pal.conselho));
  // O estado é o dos colegas. Quem veio de outro troca as duas letras.
  if (!lido.uf) void le<{ itens: Atende[] }>('/profissionais').then((r) => (uf ||= estadoDosColegas(r.itens.map((x) => x.conselho))), () => {});
  /** Quem é da gerência só atende com o registro. Aí ninguém ouve que dá para pôr depois. */
  // svelte-ignore state_referenced_locally
  const obrigado = comeca?.cargo === 'Gerencia';
  let dura = $state(0);
  /** A primeira sala sem dono. Com uma só, é ela, e nem se pergunta. */
  let sala = $state<Id | ''>((agenda.salas.find((s) => !agenda.profissionais.some((p) => p.sala_id === s.id)) ?? agenda.salas[0])?.id ?? '');
  let erro = $state('');
  /** Quem receita não fica sem o registro. O servidor é quem sabe: o acesso da pessoa pode fugir do cargo. */
  let falta = $state(false);
  let indo = $state(false);
  // Quem já tem acesso traz o nome junto. Quem não tem atende do mesmo jeito.
  function troca(x: Id | ''): void {
    quem = x;
    const p = livres.find((l) => l.id === x);
    if (p) nome = p.nome;
  }
  let bloco: HTMLElement;
  /** O recado e o foco vão para o primeiro dos três que falta. */
  function aponta(diz: string): void {
    erro = diz;
    void tick().then(() => (bloco.querySelector<HTMLElement>(!conselho ? '.pilula' : !numero.trim() ? '#numero-conselho' : '#uf-conselho')?.focus()));
  }
  async function cria(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    falta = Boolean(conselho) && (!numero.trim() || uf.length !== 2);
    if (falta) return aponta('Falta o número e o estado do registro.');
    indo = true;
    erro = '';
    try {
      const a = await pede<Atende>('POST', '/profissionais', { id, nome: nome.trim(), ...(quem && { usuario_id: quem }), ...(sala && { sala_id: sala }), ...(dura && { duracao_min: dura }), ...(conselho && { conselho, numero: numero.trim(), uf }) }, { repete: true });
      // Quem se pôs na agenda agora lê e escreve prontuário. Se a resposta não vier, a agenda nova já está guardada.
      await sessao.mudou(quem).catch(() => {});
      onpronto(a);
      void agenda.recarrega();
      fecha();
    } catch (x) {
      falta = ehErro(x, 'falta_conselho');
      if (falta) aponta(recado(x));
      else erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="ficha" titulo={pal.sozinho ? 'O seu registro' : 'Quem atende'} sub={pal.sozinho ? 'Abre a sua agenda e o prontuário.' : 'Ganha uma coluna na agenda, no horário da clínica.'} {de} tipo="centro" largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => cria(e, fecha)}>
      {#if livres.length}<label class="campo"><span>Já entra no sistema?</span><select class="entrada" value={quem} onchange={(e) => troca(e.currentTarget.value)}><option value="">Não, só atende</option>{#each livres as l (l.id)}<option value={l.id}>Sim, é {l.nome}</option>{/each}</select></label>{/if}
      {#if obrigado && !pal.sozinho}<p class="apoio">Continua na gerência e passa a ler e escrever prontuário enquanto tiver agenda. Por isso o registro no conselho é obrigatório.</p>{/if}
      <label class="campo"><span>Nome</span><input class="entrada" required minlength="2" maxlength="120" autocomplete="off" data-foco bind:value={nome} placeholder="Como sai no papel" /></label>
      <div class={['campo registro', { falta }]} bind:this={bloco}><span>Conselho</span><div class="opcoes" role="group" aria-label="Conselho">{#each primeiroODaCasa as c (c)}<button type="button" class="pilula" aria-pressed={conselho === c} aria-describedby={falta ? 'falta-conselho' : undefined} onclick={() => (conselho = conselho === c ? '' : c)}>{c}</button>{/each}</div>
      {#if conselho}<div class="dois surge"><label class="campo"><span>Número</span><input id="numero-conselho" class="entrada" aria-invalid={(falta && !numero.trim()) || undefined} aria-describedby={falta ? 'falta-conselho' : undefined} maxlength="20" autocomplete="off" value={numero} oninput={(e) => (numero = e.currentTarget.value = maiuscula(e.currentTarget.value))} /></label><label class="campo"><span>Estado</span><input id="uf-conselho" class="entrada" aria-invalid={(falta && uf.length !== 2) || undefined} aria-describedby={falta ? 'falta-conselho' : undefined} maxlength="2" autocomplete="off" value={uf} oninput={(e) => (uf = e.currentTarget.value = maiuscula(e.currentTarget.value.replace(/[^a-z]/gi, '')))} /></label></div>
        {#if !numero.trim() && !falta && !obrigado && !pal.sozinho}<p class="miudo">Sem o número agora? Toque em {conselho} de novo e ponha depois, em Equipe.</p>{/if}
      {:else if !falta && !obrigado}<p class="miudo">{pal.receita ? 'Quem receita precisa do registro. Quem não receita pode pôr depois, em Equipe.' : 'Quem assina papel precisa do registro. Dá para pôr depois, em Equipe.'}</p>{/if}
      {#if falta}<p id="falta-conselho" class="erro" role="alert">{erro}</p>{/if}</div>
      {#if agenda.salas.length > 1}<label class="campo"><span>Sala</span><select class="entrada" bind:value={sala}><option value="">Sem sala fixa</option>{#each agenda.salas as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></label>{/if}
      <div class="linha larga"><span class="rotulo">Quanto dura a {pal.ato}</span><Passo nome="Duração" texto={dura ? duracao(dura) : 'Como a clínica'} menos={dura > 0} mais={dura < 120} onmenos={() => (dura = dura <= 15 ? 0 : dura - 5)} onmais={() => (dura = dura ? dura + 5 : 15)} /></div>
      {#if erro && !falta}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>Pôr na agenda</button>
    </form>
  {/snippet}
</Pop>

<style>
  .registro {
    display: grid;
    gap: 8px;
  }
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
