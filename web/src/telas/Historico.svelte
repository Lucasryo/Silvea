<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import { detalhes, escolhas, frase, linhas, mudou, olhar, sobreO, sujeito, tipo, TIPOS, type Tipo } from '../acesso/historico';
  import PopPeca from '../config/PopPeca.svelte';
  import type { PessoaDaEquipe, Registro } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** Quem fez o quê, a que horas e com quem. Só se lê: ninguém edita nem apaga. */
  let v = $state.raw<Registro[]>([]);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let indo = $state(true);
  let gente = $state.raw<{ id: Id; nome: string }[]>([]);
  let quem = $state<Id | null>(null);
  let sobre = $state<{ id: Id; nome: string } | null>(null);
  let que = $state<Tipo | null>(null);
  /** Uma ação só, escolhida entre as que já aconteceram. O servidor procura; o assunto é esta tela que separa. */
  let acao = $state<string | null>(null);
  let acoes = $state.raw<string[]>([]);
  const exatas = $derived(escolhas(acoes));
  let pop = $state.raw<{ q: 'que' | 'quem' | 'sobre'; de: Origem } | { q: 'ver'; r: Registro; de: Origem } | null>(null);
  let vez = 0;
  async function busca(mais = false): Promise<void> {
    const meu = ++vez;
    indo = true;
    const p = new URLSearchParams();
    if (quem) p.set('usuario_id', quem);
    if (sobre) p.set('paciente_id', sobre.id);
    if (acao) p.set('acao', acao);
    try {
      let juntos = mais ? v : [];
      let c = mais ? cursor : null;
      // O assunto se escolhe aqui na tela: se a página veio sem nenhum, busca as próximas, até cinco.
      for (let i = 0; i < 5; i++) {
        if (c) p.set('cursor', c);
        const l = await le<Lista<Registro>>(`/auditoria?${p}`);
        if (meu !== vez) return;
        juntos = [...juntos, ...l.itens];
        c = l.cursor ?? null;
        if (!c || !que || l.itens.some((r) => tipo(r) === que)) break;
      }
      v = juntos;
      cursor = c;
      erro = '';
    } catch (e) {
      if (meu === vez) erro = recado(e);
    }
    if (meu === vez) indo = false;
  }
  $effect(() => {
    void [quem, sobre, que, acao];
    untrack(() => void busca());
  });
  onMount(() => {
    void le<{ itens: string[] }>('/auditoria/acoes').then((r) => (acoes = r.itens), () => {});
    if (sessao.pode('GerenciarUsuarios')) void le<{ itens: PessoaDaEquipe[] }>('/equipe').then((r) => (gente = r.itens), () => {});
  });
  const min = (r: Registro): number => partes(r.quando, sessao.fuso).min;
  const dia = (r: Registro): string => partes(r.quando, sessao.fuso).dia;
  let aba = $state<'tudo' | 'olhar'>('tudo');
  const doTipo = $derived(que ? v.filter((r) => tipo(r) === que) : v);
  const olhares = $derived(doTipo.filter((r) => olhar(r, min(r))));
  const vista = $derived(aba === 'olhar' ? olhares : doTipo);
  const vistas = $derived(linhas(vista, dia));
  const contas = $derived.by(() => {
    const m = new Map<string, { id: Id | null; n: number }>();
    for (const r of v) m.set(sujeito(r), { id: r.usuario?.id ?? null, n: (m.get(sujeito(r))?.n ?? 0) + 1 });
    return [...m].map(([nome, c]) => ({ nome, ...c })).sort((a, b) => b.n - a.n).slice(0, 7);
  });
  const lista = $derived(gente.length ? gente : contas.flatMap((c) => (c.id ? [{ id: c.id, nome: c.nome }] : [])));
  const abre = (q: 'que' | 'quem' | 'sobre') => (e: Event): void => void (pop = { q, de: origemDe(e) });
</script>

<Faixa>
  <Abas nome="Quais registros" opcoes={[{ v: 'tudo', t: 'Tudo' }, { v: 'olhar', t: 'Merece um olhar', n: olhares.length }]} valor={aba} onmuda={(x) => (aba = x)} naFaixa />
  <span class="cresce"></span>
  <button class={['bt', { posto: que || acao }]} onclick={abre('que')}>{acao ? exatas.find((x) => x.id === acao)?.texto : que ? alta(TIPOS.find((t) => t.v === que)!.t) : 'O que fez'}<Icone nome="baixo" /></button>
  <button class={['bt', { posto: quem }]} onclick={abre('quem')}>{quem ? (lista.find((g) => g.id === quem)?.nome ?? 'Uma pessoa') : 'Pessoa'}<Icone nome="baixo" /></button>
  <button class={['bt', { posto: sobre }]} onclick={abre('sobre')}>{sobre?.nome ?? pal.Um}<Icone nome="baixo" /></button>
  {#if que || acao || quem || sobre}<button class="bt solto" onclick={() => { que = acao = null; quem = null; sobre = null; }}>Limpar</button>{/if}
</Faixa>
<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
  {#if !vistas.length && indo}<Osso n={12} />
  {:else if !vistas.length && !erro}<Vazio titulo={aba === 'olhar' ? 'Nada fora do comum' : 'Nada com estes filtros'} texto={aba === 'olhar' ? 'Aqui entra o que foi cancelado depois de assinado, planilha que saiu do sistema, prontuário aberto fora do horário e mudança de acesso.' : 'Tire um dos filtros ou procure mais cedo.'} />
  {:else if vistas.length}
    <div aria-busy={indo}>
      <Tabela nome="Histórico">
        {#snippet alto()}<th>Hora</th><th>Quem</th><th>O que fez</th><th class="sobre">Sobre</th><th><span class="so-leitor">Aviso</span></th>{/snippet}
        {#snippet linhas()}
          {#each vistas as { r, n, quem: q }, i (r.id)}
            {const porque = $derived(olhar(r, min(r)))}
            {const f = $derived(alta(q === sujeito(r) ? frase(r) : 'entraram no sistema'))}
            {#if i === 0 || dia(r) !== dia(vistas[i - 1]!.r)}<tr class="dia"><td class="inteira" colspan="5">{alta(diaFalado(dia(r), sessao.hoje))}</td></tr>{/if}
            <tr class="toca" onclick={naLinha((e) => (pop = { q: 'ver', r, de: origemDe(e) }))}>
              <td class="dois apagado">{horaDe(r.quando, sessao.fuso)}</td>
              <td class="tres pessoa">{q}{#if sobreO(r)}<span class="cel">{' sobre '}{sobreO(r)}</span>{/if}</td>
              <td class="um"><button class="nome" onclick={(e) => (pop = { q: 'ver', r, de: origemDe(e) })}>{f}{#if n > 1}<span>{n} vezes</span>{/if}</button>{#if mudou(r)}<small class="mudou">{mudou(r)}</small>{/if}</td>
              <td class="sobre">{#if r.paciente}<Pessoa id={r.paciente.id} nome={r.paciente.nome} />{:else}{sobreO(r)}{/if}</td>
              <td class="quatro aviso">{#if porque}<span class="etiqueta atencao">{porque}</span>{/if}</td>
            </tr>
          {/each}
        {/snippet}
      </Tabela>
    </div>
  {/if}
  {#if cursor}<button class="bt mais" disabled={indo} onclick={() => busca(true)}>{indo ? 'Buscando' : 'Ver mais cedo'}</button>{/if}
  <p class="miudo pe">Tudo que acontece fica escrito aqui. Ninguém muda nem apaga, nem a direção.{aba === 'olhar' ? ' São lembretes, não acusações: quase sempre existe uma boa explicação.' : ''}</p>
</div>

{#if pop?.q === 'que'}<PopPeca titulo="Mostrar" de={pop.de} valor={acao ?? que} opcoes={[{ id: null, texto: 'Tudo' }, ...TIPOS.map((t) => ({ id: t.v, texto: alta(t.t), grupo: 'Um assunto' })), ...exatas.map((x) => ({ ...x, grupo: 'Uma ação só' }))]} onfecha={() => (pop = null)} onescolhe={(x) => { const t = TIPOS.find((y) => y.v === x); que = t?.v ?? null; acao = t ? null : x; }} />
{:else if pop?.q === 'quem'}<PopPeca titulo="De quem" de={pop.de} valor={quem} opcoes={[{ id: null, texto: 'Todo mundo' }, ...lista.map((g) => ({ id: g.id, texto: g.nome }))]} onfecha={() => (pop = null)} onescolhe={(x) => (quem = x)} />
{:else if pop?.q === 'sobre'}<Pop titulo="Sobre qual {pal.um}" de={pop.de} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="alto"><AchaPaciente foco onescolhe={(p) => { if (p) { sobre = { id: p.id, nome: p.nome_social ?? p.nome }; fecha(); } }} />{#if sobre}<button class="bt solto" onclick={() => { sobre = null; fecha(); }}>Qualquer {pal.um}</button>{/if}</div>{/snippet}</Pop>
{:else if pop?.q === 'ver'}
  {const r = $derived(pop.r)}
  {const alvo = $derived(r.paciente ?? (r.alvo_id && r.alvo_nome && r.alvo_id !== r.usuario?.id ? { id: r.alvo_id, nome: r.alvo_nome } : null))}
  <Pop titulo="{sujeito(r)} {frase(r)}" sub="{alta(diaFalado(dia(r), sessao.hoje))}, {horaDe(r.quando, sessao.fuso)}" de={pop.de} tipo="gaveta" largura={440} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <dl>{#if r.paciente}<dt>{pal.Um}</dt><dd>{r.paciente.nome}</dd>{/if}{#if r.alvo_nome && r.alvo_nome !== r.paciente?.nome && r.alvo_nome !== r.usuario?.nome}<dt>Sobre</dt><dd>{r.alvo_nome}</dd>{/if}{#if mudou(r)}<dt>O que mudou</dt><dd>{mudou(r)}</dd>{/if}{#each detalhes(r.detalhe, { fuso: sessao.fuso, mudanca: r.mudanca }) as d (d.nome)}<dt>{d.nome}</dt><dd>{d.valor}</dd>{/each}<dt>Registro</dt><dd class="miudo">{r.id}</dd></dl>
      <div class="linha quebra">{#if r.usuario}<button class="bt" onclick={() => { quem = r.usuario!.id; fecha(); }}>Tudo de {r.usuario.nome}</button>{/if}{#if alvo}<button class="bt" onclick={() => { sobre = alvo; fecha(); }}>Tudo sobre {alvo.nome}</button>{/if}</div>
    {/snippet}
  </Pop>
{/if}

<style>
  .posto {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .bt {
    max-width: 210px;
    overflow: hidden;
    white-space: nowrap;
  }
  .nome {
    text-align: left;
    white-space: nowrap;
  }
  td.um .nome {
    font-weight: 500;
  }
  .pessoa {
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mudou {
    display: block;
    max-width: 460px;
    color: var(--tinta-2);
    line-height: 1.35;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .cel {
    display: none;
  }
  @media (max-width: 760px) {
    .cel {
      display: inline;
    }
    .pessoa {
      max-width: none;
    }
    /* Quem e sobre o quê vão até o fim: cortado no meio, o registro não diz de quem é. */
    td.pessoa.tres {
      white-space: normal;
    }
    /* No telefone o aviso desce para a linha dele: do lado, ele espremia o que mudou. */
    tr.toca td.quatro.aviso {
      grid-area: 3 / 2 / 4 / 4;
      justify-self: start;
    }
  }
  .sobre {
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Com os dois menus abertos a coluna "Sobre" não cabe: ela entra em "Quem", como no telefone, e o que a pessoa fez fica. */
  @media (min-width: 761px) and (max-width: 1180px) {
    .cel {
      display: inline;
    }
    .sobre {
      display: none;
    }
    td.pessoa.tres {
      min-width: 150px;
      max-width: 190px;
      white-space: normal;
    }
    .nome,
    .aviso .etiqueta {
      white-space: normal;
    }
    .aviso .etiqueta {
      min-width: 82px;
    }
  }
  .mais {
    display: flex;
    margin: 14px auto 0;
  }
  .pe {
    margin-top: 14px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 10px 20px;
    margin-bottom: 20px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .alto {
    min-height: 260px;
  }
</style>
