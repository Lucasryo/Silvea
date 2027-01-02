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
  import { estadoDosColegas } from './campos';
  import { leRegistro } from './registro';

  /** Alguém passa a ter agenda. Nasce com o horário da clínica e com os serviços da clínica, menos os de outra especialidade. */
  interface Props { livres: PessoaDaEquipe[]; comeca?: PessoaDaEquipe | null; pronto?: { nome: string; registro: string } | null; de: Origem; onfecha: () => void; onpronto: (a: Atende) => void }
  const { livres, comeca = null, pronto = null, de, onfecha, onpronto }: Props = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let quem = $state<Id | ''>(comeca?.id ?? '');
  // svelte-ignore state_referenced_locally
  let nome = $state(pronto?.nome ?? comeca?.nome ?? '');
  // svelte-ignore state_referenced_locally
  let registro = $state(pronto?.registro ?? '');
  let doColega = $state('');
  // Quem não diz o estado é, quase sempre, do estado dos colegas. Ele aparece escrito antes de guardar.
  void le<{ itens: Atende[] }>('/profissionais').then((r) => (doColega = estadoDosColegas(r.itens.map((x) => x.conselho))), () => {});
  /** Enfermagem tem outro conselho: sem a sigla escrita, a tela pergunta. */
  const casa = $derived((livres.find((l) => l.id === quem) ?? comeca)?.cargo === 'Enfermagem' ? '' : pal.conselho);
  const lido = $derived.by(() => {
    const r = leRegistro(registro, casa);
    return r.pede && doColega ? leRegistro(`${registro} ${doColega}`, casa) : r;
  });
  const exemplo = $derived(`${casa || 'COREN'} 000000 ${doColega || 'SP'}`);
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
  /** O recado fica no campo, e o cursor vai para ele. */
  function aponta(diz: string): void {
    erro = diz;
    falta = true;
    void tick().then(() => document.getElementById('registro-de-quem')?.focus());
  }
  async function cria(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    const dito = registro.trim();
    falta = false;
    if (dito && lido.pede) return aponta(lido.pede);
    indo = true;
    erro = '';
    try {
      const a = await pede<Atende>('POST', '/profissionais', { id, nome: nome.trim(), ...(quem && { usuario_id: quem }), ...(sala && { sala_id: sala }), ...(dura && { duracao_min: dura }), ...(dito && { conselho: lido.conselho, numero: lido.numero, uf: lido.uf }) }, { repete: true, porque: 'Passa a atender na clínica' });
      // Quem se pôs na agenda agora lê e escreve prontuário. Se a resposta não vier, a agenda nova já está guardada.
      await sessao.mudou(quem).catch(() => {});
      onpronto(a);
      void agenda.recarrega();
      fecha();
    } catch (x) {
      if (ehErro(x, 'falta_conselho', 'registro_invalido')) aponta(recado(x));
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
      <label class="campo"><span>Registro no conselho</span><input id="registro-de-quem" class="entrada" aria-invalid={falta || undefined} aria-describedby="sai-do-registro" maxlength="60" autocomplete="off" autocapitalize="characters" placeholder={exemplo} bind:value={registro} oninput={() => (falta = false)} />
        {#if falta}<small id="sai-do-registro" class="erro" role="alert">{erro}</small>
        {:else if registro.trim() && !lido.pede}<small id="sai-do-registro" role="status">No papel sai <b>{lido.conselho} {lido.numero} {lido.uf}</b></small>
        {:else if !obrigado}<small id="sai-do-registro">{pal.receita ? 'Quem receita precisa dele. Os outros podem pôr depois, em Equipe.' : 'Quem assina papel precisa dele. Dá para pôr depois, em Equipe.'}</small>{/if}</label>
      {#if agenda.salas.length > 1}<label class="campo"><span>Sala</span><select class="entrada" bind:value={sala}><option value="">Sem sala fixa</option>{#each agenda.salas as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></label>{/if}
      <div class="linha larga"><span class="rotulo">Quanto dura a {pal.ato}</span><Passo nome="Duração" texto={dura ? duracao(dura) : 'Como a clínica'} menos={dura > 0} mais={dura < 120} onmenos={() => (dura = dura <= 15 ? 0 : dura - 5)} onmais={() => (dura = dura ? dura + 5 : 15)} /></div>
      {#if erro && !falta}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>Pôr na agenda</button>
    </form>
  {/snippet}
</Pop>

<style>
  .rotulo {
    margin: 0;
  }
</style>
