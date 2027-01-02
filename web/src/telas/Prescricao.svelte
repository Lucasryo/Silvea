<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { untrack } from 'svelte';
  import Cuidado from '../areas/cuidado/Cuidado.svelte';
  import { ErroApi, le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id, Receita } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import DeHoje from '../pecas/DeHoje.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Ultimas from '../receita/Ultimas.svelte';

  /** As prescrições da psicologia. Uma aberta, ou todas as que a pessoa já escreveu. */
  const id = $derived(rota.pedacos[0] === 'prescricao' ? rota.pedacos[1] : undefined);
  let r = $state.raw<Receita | null>(null);
  let erro = $state('');
  let indo = $state(false);
  /** Sem o registro ninguém assina: ele se põe aqui, e o pedido que veio de outra tela espera por ele. */
  const semRegistro = $derived(sessao.eu?.usuario.tem_conselho === false);
  $effect(() => {
    const x = id;
    if (x && untrack(() => r?.id) === x) return;
    r = null;
    erro = '';
    if (x) le<Receita>(`/receitas/${x}`).then((y) => x === id && (r = y), (e: unknown) => x === id && (erro = e instanceof ErroApi && e.status === 404 ? 'Esta prescrição não existe ou é de outra clínica.' : recado(e)));
  });
  $effect(() => {
    const p = pedidos.receita;
    if (id || !p || semRegistro) return;
    untrack(() => {
      pedidos.receita = null;
      void comeca(p.paciente.id, p.atendimento_id);
    });
  });
  async function comeca(paciente: Id, atendimento: Id | null = null): Promise<void> {
    indo = true;
    erro = '';
    try {
      r = await pede<Receita>('POST', '/receitas', { id: uuid7(), paciente_id: paciente, atendimento_id: atendimento, itens: [] }, { repete: true });
      rota.vai(`/prescricao/${r.id}`);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#if semRegistro}
  <section class="pagina" aria-labelledby="t-registro"><div class="registro sobe"><h2 id="t-registro">Falta o seu registro no conselho</h2><p>Ele sai em toda prescrição. Ponha uma vez, e siga daqui mesmo.</p>{#await import('../cadastro/MeuRegistro.svelte') then { default: MeuRegistro }}<MeuRegistro foco />{/await}</div></section>
{/if}
{#if r && r.id === id}
  {const p = $derived(r.paciente)}
  <div class="pagina uma">
    <header class="linha larga quebra"><h1>Prescrição de <Pessoa id={p.id} nome={p.nome_social ?? p.nome} /></h1>{#if r.atendimento_id}<button class="bt" onclick={() => rota.vai(`/atendimento/${r!.atendimento_id}`)}>Ir para a sessão</button>{/if}</header>
    {#key r.id}<Cuidado inicial={r} onmudou={() => {}} onsai={() => rota.vai('/prescricao', true)} onnova={sessao.pode('Prescrever') ? () => void comeca(p.id) : undefined} />{/key}
  </div>
{:else if erro && id}<Vazio titulo="Não abriu" texto={erro}><button class="bt tinta" onclick={() => rota.vai('/prescricao')}>Ver as suas</button></Vazio>
{:else if id || indo}<div class="pagina"><Osso n={5} alto={60} /></div>
{:else if sessao.eu?.usuario.profissional_id}
  <h1 class="so-leitor">Prescrições</h1>
  <div class="pagina duas">
    <section>{#await import('../painel/Assinar.svelte') then { default: Assinar }}<Assinar />{/await}{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<Ultimas cuidado /></section>
    <aside class="bandeja" aria-labelledby="t-nova">
      <header><h2 id="t-nova">Nova prescrição</h2></header>
      <div class="miolo pilha"><AchaPaciente rotulo={pal.Um} escolhido={null} onescolhe={(p) => p && void comeca(p.id)} /><DeHoje onescolhe={(p) => void comeca(p.id)} /><p class="miudo">Prática, orientação ou encaminhamento, em folha assinada com o seu PIN. Remédio não entra.</p></div>
    </aside>
  </div>
{:else if !semRegistro}<Vazio titulo="Só quem atende prescreve" texto="Quem cuida da equipe põe você na agenda, em Equipe." />{/if}

<style>
  .registro {
    max-width: 560px;
    padding: 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
  }
  .registro h2 {
    font-size: 16px;
  }
  .registro p {
    margin-bottom: 12px;
    color: var(--tinta-2);
  }
  .uma {
    display: grid;
    gap: 18px;
  }
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 16px;
    align-items: start;
  }
  aside h2 {
    font-size: 14px;
  }
  @media (max-width: 1000px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      order: -1;
    }
  }
</style>
