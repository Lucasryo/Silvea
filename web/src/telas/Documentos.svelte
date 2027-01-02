<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import Escreve from '../documentos/Escreve.svelte';
  import Folhinha from '../documentos/Folhinha.svelte';
  import Novo from '../documentos/Novo.svelte';
  import Recebidos from '../documentos/Recebidos.svelte';
  import { assino } from '../documentos/faz.svelte';
  import { grupos, pedeQuanto, situacao } from '../documentos/texto';
  import { agenda } from '../agenda/estado.svelte';
  import { busca, ErroApi, le, pede, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Compromisso, Dia, Documento, DocumentoCurto, Lista, ModeloDocumento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Data from '../pecas/novas/Data.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  const novo = $derived(rota.pedacos[0] === 'documentos' && rota.pedacos[1] === 'novo');
  const id = $derived(rota.pedacos[0] === 'documentos' && !novo ? rota.pedacos[1] : undefined);
  let aberto = $state.raw<Documento | null>(null);
  let erro = $state('');
  let vez = $state(0);
  let modelos = $state.raw<ModeloDocumento[] | null>(null);
  /** Sem dia, os últimos de qualquer dia: a tela nunca abre vazia numa manhã sem documento. */
  let dia = $state<Dia | null>(null);
  type Filtro = 'todos' | 'rascunho' | 'espera' | 'pronto';
  type Pagina = Lista<DocumentoCurto>;
  /** Rascunho e espera vêm inteiros do servidor: o que falta fazer não pode ficar escondido na segunda página. */
  let listas = $state.raw<Record<'todos' | 'rascunho' | 'espera', Pagina> | null>(null);
  let falhou = $state('');
  let filtro = $state<Filtro>('todos');
  let procura = $state('');
  let edita = $state<{ m: ModeloDocumento; de: Origem } | null>(null);
  let criando = $state(false);
  let naoCriou = $state('');
  const arruma = $derived(sessao.pode('ConfigurarModulos'));

  $effect(() => {
    void vez;
    const x = id;
    erro = '';
    if (x && untrack(() => aberto?.id) === x) return;
    aberto = null;
    if (x) le<Documento>(`/documentos/${x}`).then((d) => x === id && (aberto = d), (e) => x === id && (erro = e instanceof ErroApi && e.status === 404 ? 'Este documento não existe, é de outra clínica ou é do prontuário.' : recado(e)));
  });
  const SITUACAO = { todos: undefined, rascunho: 'rascunho', espera: 'aguarda_paciente' };
  const pede_ = (k: keyof typeof SITUACAO, cursor: string | null = null): Promise<Pagina> => le<Pagina>(`/documentos${busca({ dia, situacao: SITUACAO[k], cursor })}`);
  async function busca_(): Promise<void> {
    const q = dia;
    try {
      const [todos, rascunho, espera] = await Promise.all([pede_('todos'), pede_('rascunho'), pede_('espera')]);
      if (q !== dia) return;
      listas = { todos, rascunho, espera };
      falhou = '';
    } catch (e) {
      if (q === dia) falhou = recado(e);
    }
  }
  async function busca_mais(): Promise<void> {
    const k = filtro === 'pronto' ? 'todos' : filtro;
    const q = dia;
    try {
      const l = await pede_(k, listas![k].cursor);
      if (q === dia) listas = { ...listas!, [k]: { itens: [...listas![k].itens, ...l.itens], cursor: l.cursor } };
    } catch (e) {
      falhou = recado(e);
    }
  }
  const lerModelos = (): Promise<void> => le<{ itens: ModeloDocumento[] }>('/documentos/modelos').then((l) => void (modelos = l.itens), (e) => void (falhou = recado(e)));
  $effect(() => {
    void dia;
    if (id) return;
    untrack(() => {
      listas = null;
      void busca_();
    });
  });
  onMount(() => {
    void lerModelos();
    let t: ReturnType<typeof setTimeout>;
    // Vários avisos juntos viram uma busca só.
    const denovo = (): void => {
      clearTimeout(t);
      t = setTimeout(() => !id && void busca_(), 400);
    };
    const a = aoVivo.ouve('mudou', (x) => (x as Mudou).tipo === 'documento' && denovo());
    const b = aoVivo.ouve('recarregue', denovo);
    return () => {
      clearTimeout(t);
      a();
      b();
    };
  });

  /** Quem não assina este tipo não começa: o servidor recusaria. */
  const pode = assino;
  const emGrupos = (l: ModeloDocumento[]): ReturnType<typeof grupos> => grupos(l, sessao.areas, sessao.sistemas!.SISTEMAS);
  const usaveis = $derived((modelos ?? []).filter((m) => arruma || (m.ativo && pode(m))));
  const deles = $derived.by((): DocumentoCurto[] => {
    if (!listas) return [];
    return filtro === 'pronto' ? listas.todos.itens.filter((d) => d.situacao === 'emitido' || d.situacao === 'assinado') : listas[filtro].itens;
  });
  const vistos = $derived.by(() => {
    const b = semAcento(procura.trim());
    return deles.filter((d) => !b || semAcento(`${d.paciente.nome} ${d.titulo}`).includes(b));
  });
  const mais = $derived(listas?.[filtro === 'pronto' ? 'todos' : filtro].cursor);
  // A lista vem aos poucos: enquanto há mais para buscar, o número diz que passa.
  const quantos = (k: 'rascunho' | 'espera'): string | undefined => (listas?.[k].itens.length ? `${listas[k].itens.length}${listas[k].cursor ? '+' : ''}` : undefined);
  const OPCOES = $derived([{ v: 'todos' as const, t: 'Todos' }, { v: 'rascunho' as const, t: 'Rascunhos', n: quantos('rascunho') }, { v: 'espera' as const, t: `Espera o ${pal.dono}`, n: quantos('espera') }, { v: 'pronto' as const, t: 'Prontos' }]);
  const doDia = (q: string): Dia => partes(q, sessao.fuso).dia;
  /** Em ordem de dia, com o nome do dia uma vez só. */
  const dias = $derived.by(() => {
    const m = new Map<Dia, DocumentoCurto[]>();
    for (const d of vistos) m.set(doDia(d.quando), [...(m.get(doDia(d.quando)) ?? []), d]);
    return [...m];
  });
  const abre = (d: DocumentoCurto): void => rota.vai(`/documentos/${d.id}`);
  const h = (q: string): string => horaDe(q, sessao.fuso);
  /** Quem está na clínica agora, os meus primeiro: é para eles que se faz documento. */
  const PERTO: Record<string, number> = { atendimento: 0, chegou: 1, finalizado: 2 };
  const meu = (c: Compromisso): number => (sessao.eu?.usuario.profissional_id && c.profissional_id !== sessao.eu.usuario.profissional_id ? 1 : 0);
  const deHoje = $derived(agenda.doDia(sessao.hoje).filter((c) => c.situacao in PERTO).sort((a, b) => meu(a) - meu(b) || PERTO[a.situacao]! - PERTO[b.situacao]! || (a.inicio < b.inicio ? 1 : -1)).filter((c, i, l) => l.findIndex((x) => x.paciente.id === c.paciente.id) === i));
  /** Os que mais saem nesta clínica vêm primeiro. No empate, os da profissão. */
  const porUso = $derived.by(() => {
    const n = new Map<string, number>();
    for (const d of listas?.todos.itens ?? []) n.set(d.titulo, (n.get(d.titulo) ?? 0) + 1);
    return modelos && emGrupos(modelos.filter((m) => m.ativo && pode(m))).flatMap((g) => g.itens).sort((a, b) => (n.get(b.nome) ?? 0) - (n.get(a.nome) ?? 0));
  });

  /** Nome comprido ocupa a linha toda: os de um toque cabem em duas, e sempre há pelo menos dois. */
  const deUmToque = $derived((porUso ?? []).slice(0, 3).filter((_, i, l) => i < 2 || l.reduce((n, m) => n + m.nome.length, 0) <= 45));

  async function cria(p: { id: string }, m: ModeloDocumento): Promise<void> {
    if (criando) return;
    criando = true;
    naoCriou = '';
    try {
      const d = await pede<Documento>('POST', '/documentos', { id: uuid7(), paciente_id: p.id, modelo_id: m.id, campos: {} }, { repete: true });
      aberto = d;
      // Voltar do documento leva à lista, não à escolha que já foi feita.
      rota.vai(`/documentos/${d.id}`, novo);
    } catch (e) {
      naoCriou = recado(e);
    }
    criando = false;
  }
  const emBranco = (): ModeloDocumento => ({ id: uuid7(), tipo: 'termo', nome: '', texto: pal.bicho ? 'Eu, [nome do tutor], responsável por [nome do animal], ' : 'Eu, [nome do paciente], ', assina: 'paciente', ativo: true, sozinhos: [], perguntas: [], areas: [], normas: [], conferir: false, mudado_em: null, mudado_por: null, versao: 0 });
</script>

{#if aberto && aberto.id === id}{#key aberto.id}<Escreve inicial={aberto} modelo={modelos?.find((m) => m.id === aberto?.modelo_id)} />{/key}
{:else if id && erro}<Vazio titulo="Não abriu" texto={erro}><div class="linha"><button class="bt" onclick={() => rota.vai('/documentos')}>Ver os do dia</button><button class="bt tinta" onclick={() => vez++}>Tentar de novo</button></div></Vazio>
{:else if novo}<Novo modelos={porUso ?? null} hoje={deHoje} {criando} erro={naoCriou} oncria={cria} />
{:else if id}<p class="pagina apoio surge" role="status">Abrindo o documento</p>
{:else}
  <h1 class="so-leitor">Documentos</h1>
  <Faixa>
    <Abas naFaixa nome="Mostrar" opcoes={OPCOES} valor={filtro} onmuda={(v) => (filtro = v)} />
    <span class="cresce"></span>
    <Acha nome="Achar na lista" dica="{pal.Um} ou documento" bind:valor={procura} />
    <Data nome="Dia" curto valor={dia} max={sessao.hoje} dica="Todos os dias" onmuda={(d) => (dia = d)} />
    {#if dia}<button class="bt solto so" aria-label="Ver todos os dias" onclick={() => (dia = null)}><Icone nome="x" /></button>{/if}
    {#if porUso?.length}<button class="bt tinta" onclick={() => rota.vai('/documentos/novo')}>Novo documento</button>{/if}
  </Faixa>
  <div class="pagina duas">
    <div class="lista">
      {#if sessao.pode('Prescrever') && sessao.eu?.usuario.profissional_id}{#await import('../painel/Assinar.svelte') then { default: Assinar }}<Assinar />{/await}{/if}
      <Recebidos />
      {#if falhou}<p class="erro linha" role="alert">{falhou}<button class="bt" onclick={() => { void busca_(); void lerModelos(); }}>Tentar de novo</button></p>{/if}
      {#if !listas}{#if !falhou}<Osso n={7} />{/if}
      {:else if !listas.todos.itens.length && !procura && filtro === 'todos' && !dia && usaveis.length}
        {#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="documentos" titulo="O papel sai pronto e assinado" texto="Escolha um modelo e a pessoa: o resto se preenche. Tudo o que sair fica guardado aqui." botao={porUso?.length ? 'Fazer o primeiro' : undefined} onfaz={() => rota.vai('/documentos/novo')} />{/await}
      {:else if !vistos.length}
        <div class="nada"><p>{procura || filtro !== 'todos' ? 'Nenhum documento com este filtro.' : dia ? `Nenhum documento em ${diaFalado(dia, sessao.hoje).toLowerCase()}.` : !sessao.pode('VerProntuario') ? 'Nenhum documento da recepção ainda. Os de quem atende só aparecem para quem vê o prontuário.' : usaveis.length ? 'Nenhum documento ainda. Escolha um modelo e a pessoa: o resto se preenche.' : 'Nenhum documento ainda.'}</p>{#if procura || filtro !== 'todos' || dia}<button class="bt" onclick={() => { procura = ''; filtro = 'todos'; dia = null; }}>Ver todos</button>{/if}</div>
      {:else}
        <Tabela nome="Documentos" vez={vistos}>
          {#snippet alto()}<th>{pal.Um}</th><th>Documento</th><th class="larga">Quem fez</th><th>Hora</th><th>Situação</th>{/snippet}
          {#snippet linhas()}
            {#each dias as [q, v] (q)}
              <tr class="dia"><th colspan="5">{alta(diaFalado(q, sessao.hoje))}</th></tr>
              {#each v as d (d.id)}
                {const s = $derived(situacao(d, h))}
                <tr data-id={d.id} class="toca" onclick={naLinha(() => abre(d))}>
                  <td class="um"><a class="nome" href="/documentos/{d.id}" onclick={(e) => { if (e.ctrlKey || e.metaKey) return; e.preventDefault(); abre(d); }}>{d.paciente.nome}</a></td>
                  <td class="tres">{d.titulo}</td>
                  <td class="larga apagado">{d.por}</td>
                  <td class="dois apagado hora">{h(d.quando)}</td>
                  <td class="quatro"><span class={['etiqueta', s.tom]}>{s.t}</span></td>
                </tr>
              {/each}
            {/each}
          {/snippet}
        </Tabela>
        {#if mais}<button class="bt solto" onclick={busca_mais}>Ver mais antigos</button>{/if}
      {/if}
    </div>
    {#if usaveis.length || arruma}
      <aside class="pilha">
        {#if deHoje.length && porUso?.length}
          <section class="bandeja" aria-labelledby="t-toque">
            <header><h2 id="t-toque">Em um toque</h2></header>
            <ul class="miolo gente">
              {#each deHoje.slice(0, 3) as c, i (c.id)}
                <li class="sobe" style:--i={i}>
                  <p class="linha"><Rosto nome={c.paciente.nome} t={26} /><b class="cresce corta">{c.paciente.nome}</b><small>{c.situacao === 'atendimento' ? 'Agora' : c.situacao === 'chegou' ? pal.Espera : `Saiu ${h(c.terminou_em ?? c.fim)}`}</small></p>
                  <p class="linha quebra">{#each deUmToque as m (m.id)}<button class="bt pequeno" disabled={criando} aria-label="{m.nome} para {c.paciente.nome}" onclick={() => cria(c.paciente, m)}>{m.nome}</button>{/each}</p>
                </li>
              {/each}
            </ul>
            {#if naoCriou}<p class="erro miolo" role="alert">{naoCriou}</p>{/if}
          </section>
        {/if}
        <section class={['bandeja', { sobra: !arruma }]} aria-labelledby="t-novo">
          <header><h2 id="t-novo" class="cresce">Modelos</h2>{#if arruma}<button class="bt solto so" aria-label="Criar outro modelo" title="Outro modelo" onclick={(e) => (edita = { m: emBranco(), de: origemDe(e) })}><Icone nome="mais" /></button>{/if}</header>
          <ul class="miolo modelos">
            {#each emGrupos(usaveis) as g (g.nome)}
            {#if g.nome}<li class="grupo"><h3>{g.nome}</h3></li>{/if}
            {#each g.itens as m, i (m.id)}
              <li class={['sobe', { apagado: !m.ativo }]} style:--i={i}>
                <button class="mod" onclick={(e) => { if (pode(m) && m.ativo) rota.vai(`/documentos/novo?modelo=${m.id}`); else edita = { m, de: origemDe(e) }; }}>
                  <Folhinha texto={m.texto} />
                  <span class="cresce"><b>{m.nome}</b><small>{!m.ativo ? 'Fora de uso' : pedeQuanto(m)}</small></span>
                </button>
                {#if arruma}<button class="bt solto so" aria-label="Mudar o modelo {m.nome}" onclick={(e) => (edita = { m, de: origemDe(e) })}><Icone nome="lapis" /></button>{/if}
              </li>
            {/each}
            {/each}
          </ul>
        </section>
      </aside>
    {/if}
  </div>
{/if}

{#if edita}{const e = $derived(edita)}{#await import('../documentos/PopModelo.svelte') then { default: PopModelo }}<PopModelo m={e.m} de={e.de} onfecha={() => (edita = null)} onsalvo={() => void lerModelos()} />{/await}{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 16px;
    align-items: start;
  }
  .duas:not(:has(> aside)) {
    grid-template-columns: minmax(0, 1fr);
  }
  .lista {
    display: grid;
    gap: 14px;
    justify-items: start;
    min-width: 0;
  }
  .lista > :global(*) {
    min-width: 0;
    width: 100%;
  }
  .lista > .bt {
    width: auto;
  }
  .dia th {
    height: 32px;
    padding: 9px 14px 4px;
    background: var(--papel);
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 600;
    text-align: left;
  }
  .hora {
    font-variant-numeric: tabular-nums;
  }
  .nada {
    display: grid;
    justify-items: start;
    gap: 12px;
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
  aside h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .modelos {
    padding: 5px;
  }
  .modelos li {
    display: flex;
    align-items: center;
  }
  .grupo {
    padding: 10px 8px 4px;
  }
  h3 {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .mod {
    display: flex;
    align-items: center;
    gap: 13px;
    flex: 1;
    min-width: 0;
    min-height: 66px;
    padding: 6px 8px;
    border-radius: var(--r);
    text-align: left;
  }
  .mod:hover {
    background: var(--nevoa);
  }
  .apagado .mod {
    opacity: 0.55;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
    line-height: 1.3;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .gente li {
    display: grid;
    gap: 7px;
  }
  .gente li + li {
    margin-top: 11px;
    padding-top: 11px;
    border-top: 1px solid var(--linha);
  }
  .gente p {
    gap: 8px;
  }
  .gente .quebra {
    gap: 6px;
  }
  /* Ao lado dos modelos sobra pouco: a soma das colunas cabe, e a situação nunca fica escondida. */
  @media (min-width: 761px) {
    td.tres.tres {
      max-width: 230px;
    }
    td.larga.larga {
      max-width: 160px;
    }
  }
  @media (max-width: 1080px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
    /* Começar um documento é o que mais se faz com o telefone na mão: os modelos sobem. */
    aside {
      order: -1;
    }
    .modelos {
      display: flex;
      gap: 4px;
      overflow-x: auto;
      scrollbar-width: none;
    }
    /* No telefone, só quem está com a pessoa agora; o resto mora em Novo documento. */
    .sobra,
    .gente li + li {
      display: none;
    }
    .modelos .grupo {
      display: none;
    }
    .modelos li {
      flex: none;
      width: 250px;
    }
  }
  @media (max-width: 760px) {
    tr.dia.dia {
      display: block;
      padding: 0;
    }
    .dia th {
      display: block;
      height: auto;
      padding: 10px 12px 5px;
      border: 0;
    }
  }
</style>
