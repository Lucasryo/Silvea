<script lang="ts">
  import { untrack } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { ErroApi, le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { pedidos, type ReceitaPedida } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { semAcento } from '../nucleo/texto';
  import { horaDe } from '../nucleo/tempo';
  import type { ItemReceita, Medicamento, Receita } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Assinar from '../painel/Assinar.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Escreve from '../receita/Escreve.svelte';
  import PopReceitas from '../receita/PopReceitas.svelte';
  import Ultimas from '../receita/Ultimas.svelte';
  import { doTexto, itemDe } from '../receita/leitura';

  const id = $derived(rota.pedacos[0] === 'receita' ? rota.pedacos[1] : undefined);
  let r = $state.raw<Receita | null>(null);
  let erro = $state('');
  let vez = $state(0);
  let abrindo = $state(false);
  const ORDEM = { atendimento: 0, chegou: 1, finalizado: 2, confirmado: 3, marcado: 4 } as Record<string, number>;
  let quem = $state.raw<{ p: { id: string; nome: string }; de: Origem } | null>(null);
  let campo = $state<HTMLElement>();
  const comecaCom = (p: { id: string; nome: string }): Promise<void> => comeca({ paciente: { id: p.id, nome: p.nome }, atendimento_id: null, frases: [] });
  const JA = { atendimento: { t: 'Com você agora', tom: 'cor' }, chegou: { t: 'Na recepção', tom: 'atencao' }, finalizado: { t: 'Consulta encerrada', tom: 'feito' }, confirmado: { t: 'Confirmou', tom: '' }, marcado: { t: 'A confirmar', tom: '' } } as Record<string, { t: string; tom: string }>;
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
    if (id || !p) return;
    untrack(() => {
      pedidos.receita = null;
      void comeca(p);
    });
  });

  /** A frase da evolução vira item. Só casa com o catálogo se o nome começar igual; senão fica como foi escrita. */
  async function itemDaFrase(frase: string): Promise<ItemReceita | null> {
    const t = doTexto(frase);
    if (!t) return null;
    const b = semAcento(t.nome);
    const { itens } = await le<{ itens: Medicamento[] }>(`/medicamentos?busca=${encodeURIComponent(t.nome.split(' ')[0]!)}`).catch(() => ({ itens: [] }));
    const igual = itens.filter((m) => semAcento(m.nome).startsWith(b));
    // Dois tamanhos do mesmo remédio e a frase não disse qual: não escolhe pela pessoa.
    const m = igual.length === 1 ? igual[0] : itens.find((x) => semAcento(x.nome) === b);
    return itemDe(m ?? { id: null, nome: t.nome, unidade: 'comprimido', tipo: 'simples' }, t.como);
  }
  async function comeca(p: ReceitaPedida): Promise<void> {
    abrindo = true;
    erro = '';
    try {
      const itens = (await Promise.all(p.frases.map(itemDaFrase))).filter((x) => x !== null);
      const n = await pede<Receita>('POST', '/receitas', { id: uuid7(), paciente_id: p.paciente.id, atendimento_id: p.atendimento_id, itens }, { repete: true });
      r = n;
      rota.vai(`/receita/${n.id}`, true);
    } catch (e) {
      erro = recado(e);
    }
    abrindo = false;
  }
</script>

{#if r && r.id === id}{#key r.id}<Escreve inicial={r} />{/key}
{:else if erro && id}<Vazio titulo="Não abriu" texto={erro}><div class="linha"><button class="bt" onclick={() => rota.vai('/receita')}>Fazer outra</button><button class="bt tinta" onclick={() => vez++}>Tentar de novo</button></div></Vazio>
{:else if id || abrindo}<p class="pagina apoio surge" role="status">Abrindo a receita</p>
{:else if sessao.eu?.usuario.profissional_id}
  <h1 class="so-leitor">Receitas</h1>
  <div class="pagina duas">
    <section aria-labelledby="t-hoje">
      {#if sessao.pode('Prescrever')}<div class="falta"><Assinar /></div>{/if}
      <h2 id="t-hoje">Suas pessoas de hoje</h2>
      {#if deHoje.length}
        <Tabela nome="Suas pessoas de hoje" vez={deHoje}>
          {#snippet alto()}<th>Paciente</th><th>Horário</th><th class="larga">Consulta</th><th>Situação</th><th class="acao"><span class="so-leitor">Ação</span></th>{/snippet}
          {#snippet linhas()}
            {#each deHoje as c (c.id)}
              {const p = $derived({ id: c.paciente.id, nome: c.paciente.nome })}
              <tr data-id={c.id} class="toca" onclick={naLinha((e) => (quem = { p, de: origemDe(e.target as Element) }))}>
                <td class="um"><button class="nome" aria-label="Ver as receitas de {p.nome}" onclick={(e) => (quem = { p, de: origemDe(e) })}>{p.nome}</button></td>
                <td class="dois hora">{horaDe(c.inicio, sessao.fuso)}</td>
                <td class="larga apagado">{agenda.nomeTipo(c.tipo_id)}</td>
                <td class="tres"><span class={['etiqueta', JA[c.situacao]!.tom]}>{JA[c.situacao]!.t}</span></td>
                <td class="acao quatro"><button class={['bt', { tinta: c === deHoje[0] && c.situacao === 'atendimento' }]} aria-label="Escrever receita para {p.nome}" onclick={() => comecaCom(p)}><Icone nome="receita" t={16} />Escrever</button></td>
              </tr>
            {/each}
          {/snippet}
        </Tabela>
      {:else}<p class="nada">Ninguém na sua agenda hoje. Procure a pessoa pelo nome.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if sessao.pode('VerProntuario')}<Ultimas />{/if}
    </section>
    <aside class="bandeja" aria-labelledby="t-outra">
      <header><h2 id="t-outra">Outra pessoa</h2></header>
      <div class="miolo pilha" bind:this={campo}>
        {#key quem}<AchaPaciente rotulo="Paciente" escolhido={null} onescolhe={(p) => p && (quem = { p: { id: p.id, nome: p.nome_social ?? p.nome }, de: origemDe(campo) })} />{/key}
        <p class="miudo">Abre as receitas que ela já tem. Escreva como fala: a dose, as vezes e os dias se arrumam sozinhos.</p>
      </div>
    </aside>
  </div>
  {#if quem}<PopReceitas p={quem.p} de={quem.de} onfecha={() => (quem = null)} onescreve={comecaCom} />{/if}
{:else}<Vazio titulo="Só quem atende faz receita" texto="O seu usuário não está ligado a um profissional." />{/if}

<style>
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
