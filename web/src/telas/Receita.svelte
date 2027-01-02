<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { untrack } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { ErroApi, le, recado } from '../nucleo/api';
  import { pedidos, type ReceitaPedida } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Receita } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  const id = $derived(rota.pedacos[0] === 'receita' ? rota.pedacos[1] : undefined);
  let r = $state.raw<Receita | null>(null);
  let erro = $state('');
  /** O texto da consulta, quando a receita nasceu dele. */
  let texto = $state.raw<string | undefined>();
  let vez = $state(0);
  let abrindo = $state(false);
  const ORDEM = { atendimento: 0, chegou: 1, finalizado: 2, confirmado: 3, marcado: 4 } as Record<string, number>;
  /** A folha de escrever é outra parte: a lista abre sem esperar por ela. */
  const escreve = import('../receita/Escreve.svelte');
  escreve.catch(() => {});
  let quem = $state.raw<{ p: { id: string; nome: string }; de: Origem } | null>(null);
  let campo = $state<HTMLElement>();
  /** Sem o registro ninguém assina: ele se põe aqui, e o pedido que veio de outra tela espera por ele. */
  const semRegistro = $derived(sessao.eu?.usuario.tem_conselho === false);
  const comecaCom = (p: { id: string; nome: string }): Promise<void> => comeca({ paciente: { id: p.id, nome: p.nome }, atendimento_id: null });
  const JA = { atendimento: { t: 'Com você agora', tom: 'cor' }, chegou: { t: pal.Espera, tom: 'cor' }, finalizado: { t: `${pal.Ato} encerrada`, tom: 'feito' }, confirmado: { t: 'Confirmou', tom: '' }, marcado: { t: 'A confirmar', tom: '' } } as Record<string, { t: string; tom: string }>;
  const deHoje = $derived(
    agenda
      .doDia(sessao.hoje)
      .filter((c) => c.profissional_id === sessao.eu?.usuario.profissional_id && c.situacao in ORDEM)
      .sort((a, b) => ORDEM[a.situacao]! - ORDEM[b.situacao]! || (a.inicio < b.inicio ? -1 : 1))
  );
  $effect(() => {
    void vez;
    const x = id;
    erro = '';
    if (x && untrack(() => r?.id) === x) return;
    r = null;
    if (!x) return;
    le<Receita>(`/receitas/${x}`).then(
      (y) => x === id && (r = y),
      (e) => x === id && (erro = e instanceof ErroApi && e.status === 404 ? 'Esta receita não existe ou é de outra clínica.' : recado(e)),
    );
  });
  // Veio de outra tela já sabendo para quem é.
  $effect(() => {
    const p = pedidos.receita;
    if (id || !p || semRegistro) return;
    untrack(() => {
      pedidos.receita = null;
      void comeca(p);
    });
  });

  async function comeca(p: ReceitaPedida): Promise<void> {
    abrindo = true;
    erro = '';
    try {
      const { receita: n } = await (await import('../receita/cria')).criaReceita(p);
      texto = p.texto;
      r = n;
      rota.vai(`/receita/${n.id}`, true);
    } catch (e) {
      erro = recado(e);
    }
    abrindo = false;
  }
</script>

{#if semRegistro}
  <section class="pagina" aria-labelledby="t-registro"><div class="registro sobe"><h2 id="t-registro">Falta o seu registro no conselho</h2><p>Ele sai em toda receita. Ponha uma vez, e siga daqui mesmo.</p>{#await import('../cadastro/MeuRegistro.svelte') then { default: MeuRegistro }}<MeuRegistro foco />{/await}</div></section>
{/if}
{#if r && r.id === id}{const esta = $derived(r)}{#await escreve}<p class="pagina apoio" role="status">Abrindo a receita</p>{:then { default: Escreve }}{#key esta.id}<Escreve inicial={esta} {texto} />{/key}{:catch}<Vazio titulo="Não abriu" texto="A internet falhou ao abrir a receita."><button class="bt tinta" onclick={() => location.reload()}>Tentar de novo</button></Vazio>{/await}
{:else if erro && id}<Vazio titulo="Não abriu" texto={erro}><div class="linha"><button class="bt" onclick={() => rota.vai('/receita')}>Fazer outra</button><button class="bt tinta" onclick={() => vez++}>Tentar de novo</button></div></Vazio>
{:else if id || abrindo}<p class="pagina apoio surge" role="status">Abrindo a receita</p>
{:else if sessao.eu?.usuario.profissional_id}
  <h1 class="so-leitor">Receitas</h1>
  <div class="pagina duas">
    <section aria-labelledby="t-hoje">
      {#if sessao.pode('Prescrever')}<div class="falta">{#await import('../painel/Assinar.svelte') then { default: Assinar }}<Assinar />{/await}</div>{/if}
      <h2 id="t-hoje">Suas pessoas de hoje</h2>
      {#if deHoje.length}
        <Tabela nome="Suas pessoas de hoje" vez={deHoje}>
          {#snippet alto()}<th>{pal.Um}</th><th>Horário</th><th class="larga">Consulta</th><th>Situação</th><th class="acao"><span class="so-leitor">Ação</span></th>{/snippet}
          {#snippet linhas()}
            {#each deHoje as c (c.id)}
              {const p = $derived({ id: c.paciente.id, nome: c.paciente.nome })}
              <tr data-id={c.id} class="toca" onclick={naLinha((e) => (quem = { p, de: origemDe(e.target as Element) }))}>
                <td class="um"><button class="nome" aria-label="Ver as receitas de {p.nome}" onclick={(e) => (quem = { p, de: origemDe(e) })}>{p.nome}</button></td>
                <td class="dois hora">{horaDe(c.inicio, sessao.fuso)}</td>
                <td class="larga apagado">{agenda.nomeTipo(c.tipo_id)}</td>
                <td class="tres"><span class={['etiqueta', JA[c.situacao]!.tom]}>{JA[c.situacao]!.t}</span></td>
                <td class="acao quatro"><button class={['bt', { tinta: c === deHoje[0] && c.situacao === 'atendimento' }]} aria-label="Escrever receita para {p.nome}" onclick={() => comecaCom(p)}>Escrever</button></td>
              </tr>
            {/each}
          {/snippet}
        </Tabela>
      {:else}<p class="nada">Ninguém na sua agenda hoje. Procure a pessoa pelo nome.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if sessao.pode('VerProntuario')}{#await import('../receita/Ultimas.svelte') then { default: Ultimas }}<Ultimas />{/await}{/if}
    </section>
    <aside class="bandeja" aria-labelledby="t-outra">
      <header><h2 id="t-outra">Outra pessoa</h2></header>
      <div class="miolo pilha" bind:this={campo}>
        {#key quem}<AchaPaciente rotulo={pal.Um} escolhido={null} onescolhe={(p) => p && (quem = { p: { id: p.id, nome: p.nome_social ?? p.nome }, de: origemDe(campo) })} />{/key}
        <p class="miudo">Abre as receitas que ela já tem. Escreva como fala: a dose, as vezes e os dias se arrumam sozinhos.</p>
      </div>
    </aside>
  </div>
  {#if quem}{const x = $derived(quem)}{#await import('../receita/PopReceitas.svelte') then { default: PopReceitas }}<PopReceitas p={x.p} de={x.de} onfecha={() => (quem = null)} onescreve={comecaCom} />{/await}{/if}
{:else if !semRegistro}<Vazio titulo="Só quem atende faz receita" texto="Quem cuida da equipe põe você na agenda, em Equipe." />{/if}

<style>
  .registro {
    max-width: 560px;
    padding: 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
  }
  .registro p {
    margin-bottom: 12px;
    color: var(--tinta-2);
  }
  .falta:not(:empty) {
    margin-bottom: 18px;
  }
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 16px;
    align-items: start;
  }
  h2 {
    margin-bottom: 10px;
    font-size: 16px;
  }
  aside h2 {
    margin: 0;
    color: var(--tinta);
    font-size: 14px;
  }
  .hora {
    font-variant-numeric: tabular-nums;
  }
  .nada {
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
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
