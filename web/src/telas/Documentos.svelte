<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Escreve from '../documentos/Escreve.svelte';
  import PopModelo from '../documentos/PopModelo.svelte';
  import Recebidos from '../documentos/Recebidos.svelte';
  import { clinico, situacao, tracos } from '../documentos/texto';
  import { agenda } from '../agenda/estado.svelte';
  import { busca, ErroApi, le, pede, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Dia, Documento, DocumentoCurto, Lista, ModeloDocumento } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Data from '../pecas/novas/Data.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  const id = $derived(rota.pedacos[0] === 'documentos' ? rota.pedacos[1] : undefined);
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
  let novo = $state<{ m: ModeloDocumento; de: Origem } | null>(null);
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
  const pode = (m: ModeloDocumento): boolean => (clinico(m) ? sessao.pode('Prescrever') && Boolean(sessao.eu?.usuario.profissional_id) : sessao.pode('ColherAssinaturaPaciente'));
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
  const quantos = (k: 'rascunho' | 'espera'): number | undefined => listas?.[k].itens.length || undefined;
  const OPCOES = $derived([{ v: 'todos' as const, t: 'Todos' }, { v: 'rascunho' as const, t: 'Rascunhos', n: quantos('rascunho') }, { v: 'espera' as const, t: 'Espera o paciente', n: quantos('espera') }, { v: 'pronto' as const, t: 'Prontos' }]);
  const doDia = (q: string): Dia => partes(q, sessao.fuso).dia;
  /** Em ordem de dia, com o nome do dia uma vez só. */
  const dias = $derived.by(() => {
    const m = new Map<Dia, DocumentoCurto[]>();
    for (const d of vistos) m.set(doDia(d.quando), [...(m.get(doDia(d.quando)) ?? []), d]);
    return [...m];
  });
  const abre = (d: DocumentoCurto): void => rota.vai(`/documentos/${d.id}`);
  const h = (q: string): string => horaDe(q, sessao.fuso);
  const deHoje = $derived(agenda.doDia(sessao.hoje).filter((c) => ['atendimento', 'chegou', 'finalizado'].includes(c.situacao)).sort((a, b) => (a.situacao === 'atendimento' ? -1 : b.situacao === 'atendimento' ? 1 : a.inicio < b.inicio ? 1 : -1)).slice(0, 5));

  async function cria(p: { id: string }, fecha: () => void): Promise<void> {
    criando = true;
    naoCriou = '';
    try {
      const d = await pede<Documento>('POST', '/documentos', { id: uuid7(), paciente_id: p.id, modelo_id: novo!.m.id, campos: {} }, { repete: true });
      aberto = d;
      fecha();
      rota.vai(`/documentos/${d.id}`);
    } catch (e) {
      naoCriou = recado(e);
    }
    criando = false;
  }
  const emBranco = (): ModeloDocumento => ({ id: uuid7(), tipo: 'termo', nome: '', texto: 'Eu, [nome do paciente], ', assina: 'paciente', ativo: true, sozinhos: [], perguntas: [], mudado_em: null, mudado_por: null, versao: 0 });
</script>

{#if aberto && aberto.id === id}{#key aberto.id}<Escreve inicial={aberto} />{/key}
{:else if id && erro}<Vazio titulo="Não abriu" texto={erro}><div class="linha"><button class="bt" onclick={() => rota.vai('/documentos')}>Ver os do dia</button><button class="bt tinta" onclick={() => vez++}>Tentar de novo</button></div></Vazio>
{:else if id}<p class="pagina apoio surge" role="status">Abrindo o documento</p>
{:else}
  <h1 class="so-leitor">Documentos</h1>
  <Faixa>
    <Abas naFaixa nome="Mostrar" opcoes={OPCOES} valor={filtro} onmuda={(v) => (filtro = v)} />
    <span class="cresce"></span>
    <Acha nome="Achar na lista" dica="Paciente ou documento" bind:valor={procura} />
    <Data nome="Dia" curto valor={dia} max={sessao.hoje} dica="Todos os dias" onmuda={(d) => (dia = d)} />
    {#if dia}<button class="bt solto so" aria-label="Ver todos os dias" onclick={() => (dia = null)}><Icone nome="x" t={17} /></button>{/if}
  </Faixa>
  <div class="pagina duas">
    <div class="lista">
      <Recebidos />
      {#if falhou}<p class="erro linha" role="alert">{falhou}<button class="bt" onclick={() => { void busca_(); void lerModelos(); }}>Tentar de novo</button></p>{/if}
      {#if !listas}{#if !falhou}<Osso n={7} />{/if}
      {:else if !vistos.length}
        <div class="nada"><p>{procura || filtro !== 'todos' ? 'Nenhum documento com este filtro.' : dia ? `Nenhum documento em ${diaFalado(dia, sessao.hoje).toLowerCase()}.` : usaveis.length ? 'Nenhum documento ainda. Escolha um modelo e a pessoa: o resto se preenche.' : 'Nenhum documento ainda.'}</p>{#if procura || filtro !== 'todos' || dia}<button class="bt" onclick={() => { procura = ''; filtro = 'todos'; dia = null; }}>Ver todos</button>{/if}</div>
      {:else}
        <Tabela nome="Documentos" vez={vistos}>
          {#snippet alto()}<th>Paciente</th><th>Documento</th><th class="larga">Quem fez</th><th>Hora</th><th>Situação</th>{/snippet}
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
                  <td class="quatro"><span class={['etiqueta', s.tom]}><Icone nome={s.icone} t={14} />{s.t}</span></td>
                </tr>
              {/each}
            {/each}
          {/snippet}
        </Tabela>
        {#if mais}<button class="bt solto" onclick={busca_mais}>Ver mais antigos</button>{/if}
      {/if}
    </div>
    {#if usaveis.length || arruma}
      <aside class="bandeja" aria-labelledby="t-novo">
        <header><h2 id="t-novo" class="cresce">Começar de um modelo</h2>{#if arruma}<button class="bt solto so" aria-label="Criar outro modelo" title="Outro modelo" onclick={(e) => (edita = { m: emBranco(), de: origemDe(e) })}><Icone nome="mais" t={17} /></button>{/if}</header>
        <ul class="miolo">
          {#each usaveis as m, i (m.id)}
            <li class={['sobe', { apagado: !m.ativo }]} style:--i={i}>
              <button class="mod" onclick={(e) => { if (pode(m) && m.ativo) { naoCriou = ''; novo = { m, de: origemDe(e) }; } else edita = { m, de: origemDe(e) }; }}>
                <span class="folhinha" aria-hidden="true"><i class="topo"></i>{#each tracos(m.texto, 4) as l, k (k)}<span>{#each l as t, j (j)}<i class={t.tom} style:width="{t.w}%"></i>{/each}</span>{/each}</span>
                <span class="cresce"><b>{m.nome}</b><small>{!m.ativo ? 'Fora de uso' : m.perguntas.length ? `Pergunta ${plural(m.perguntas.length, 'coisa', 'coisas')}` : 'Preenche sozinho'}</small></span>
              </button>
              {#if arruma}<button class="bt solto so" aria-label="Mudar o modelo {m.nome}" onclick={(e) => (edita = { m, de: origemDe(e) })}><Icone nome="lapis" t={16} /></button>{/if}
            </li>
          {/each}
        </ul>
      </aside>
    {/if}
  </div>
{/if}

{#if novo}
  <Pop titulo={novo.m.nome} sub="Para quem é?" tipo="gaveta" de={novo.de} largura={420} onfecha={() => (novo = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <AchaPaciente foco escolhido={null} onescolhe={(p) => p && !criando && cria(p, fecha)} />
        {#if naoCriou}<p class="erro" role="alert">{naoCriou}</p>{/if}
        {#if deHoje.length}<div class="hoje">{#each deHoje as c, i (c.id)}<button class="linha sobe" style:--i={i} disabled={criando} onclick={() => cria(c.paciente, fecha)}><Rosto nome={c.paciente.nome} t={36} /><span class="cresce"><b class="corta">{c.paciente.nome}</b><small>{c.situacao === 'atendimento' ? 'Em atendimento agora' : c.situacao === 'chegou' ? 'Na recepção' : `Atendimento feito, ${h(c.inicio)}`}</small></span></button>{/each}</div>{/if}
      </div>
    {/snippet}
  </Pop>
{/if}
{#if edita}<PopModelo m={edita.m} de={edita.de} onfecha={() => (edita = null)} onsalvo={() => void lerModelos()} />{/if}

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
    background: #fff;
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
  ul.miolo {
    padding: 5px;
  }
  .miolo li {
    display: flex;
    align-items: center;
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
  .folhinha {
    display: grid;
    align-content: start;
    gap: 4px;
    flex: none;
    width: 46px;
    height: 54px;
    padding: 7px 6px;
    border: 1px solid var(--linha-forte);
    border-radius: 4px;
    background: #fff;
    overflow: hidden;
    transition: transform 280ms var(--curva), box-shadow 280ms;
  }
  .mod:hover .folhinha {
    transform: translateY(-2px) rotate(-1.5deg);
    box-shadow: var(--sombra);
  }
  .folhinha span {
    display: flex;
    gap: 4%;
    min-height: 3px;
  }
  .folhinha i {
    height: 3px;
    border-radius: 1px;
    background: var(--linha-forte);
  }
  .folhinha .cor {
    background: var(--cor);
  }
  .folhinha .ambar {
    background: color-mix(in srgb, var(--atencao) 55%, #fff);
  }
  .folhinha .topo {
    width: 40%;
    margin-bottom: 2px;
    background: var(--cor);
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
  .hoje {
    display: grid;
  }
  .hoje button {
    min-height: 46px;
    padding: 4px 8px;
    border-radius: var(--r);
  }
  .hoje button:hover {
    background: var(--nevoa);
  }
  @media (max-width: 1080px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
    /* Começar um documento é o que mais se faz com o telefone na mão: os modelos sobem. */
    aside {
      order: -1;
    }
    ul.miolo {
      display: flex;
      gap: 4px;
      overflow-x: auto;
      scrollbar-width: none;
    }
    .miolo li {
      flex: none;
      width: 218px;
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
