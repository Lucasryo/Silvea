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
  import { alta, diaFalado, horaDe, somaDias } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Documento, DocumentoCurto, Lista, ModeloDocumento } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  const id = $derived(rota.pedacos[0] === 'documentos' ? rota.pedacos[1] : undefined);
  let aberto = $state.raw<Documento | null>(null);
  let erro = $state('');
  let vez = $state(0);
  let modelos = $state.raw<ModeloDocumento[] | null>(null);
  let dia = $state(sessao.hoje);
  let lista = $state.raw<DocumentoCurto[] | null>(null);
  let mais = $state<string | null>(null);
  let falhou = $state('');
  let filtro = $state<'todos' | 'rascunho' | 'espera' | 'pronto'>('todos');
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
  async function busca_(cursor: string | null = null): Promise<void> {
    const q = dia;
    try {
      const l = await le<Lista<DocumentoCurto>>(`/documentos${busca({ dia: q, cursor })}`);
      if (q !== dia) return;
      lista = cursor ? [...(lista ?? []), ...l.itens] : l.itens;
      mais = l.cursor ?? null;
      falhou = '';
    } catch (e) {
      if (q === dia) falhou = recado(e);
    }
  }
  const lerModelos = (): Promise<void> => le<{ itens: ModeloDocumento[] }>('/documentos/modelos').then((l) => void (modelos = l.itens), (e) => void (falhou = recado(e)));
  $effect(() => {
    void dia;
    if (id) return;
    untrack(() => {
      if (lista?.length && !lista[0]!.quando.startsWith(dia)) lista = null;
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
  const GRUPO = { rascunho: ['rascunho'], espera: ['aguarda_paciente'], pronto: ['emitido', 'assinado'] };
  const no = (g: keyof typeof GRUPO): DocumentoCurto[] => (lista ?? []).filter((d) => GRUPO[g].includes(d.situacao));
  const vistos = $derived.by(() => {
    const b = semAcento(procura.trim());
    return (filtro === 'todos' ? (lista ?? []) : no(filtro)).filter((d) => !b || semAcento(`${d.paciente.nome} ${d.titulo}`).includes(b));
  });
  const n = (g: keyof typeof GRUPO): string => (no(g).length ? ` ${no(g).length}` : '');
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
  <div class="pagina lista">
    <header class="linha larga quebra">
      <div><h1>Documentos</h1><p class="apoio" aria-live="polite">{lista ? `${plural(lista.length, 'documento', 'documentos')}${mais ? ' ou mais' : ''} ${dia === sessao.hoje ? 'hoje' : `em ${alta(diaFalado(dia, sessao.hoje)).toLowerCase()}`}.${no('espera').length ? ` ${plural(no('espera').length, 'espera', 'esperam')} a assinatura do paciente.` : ''}` : 'Buscando'}</p></div>
      <label class="procura"><span class="so-leitor">Procurar na lista</span><Icone nome="busca" /><input class="entrada" placeholder="Paciente ou documento" bind:value={procura} /></label>
    </header>
    <Recebidos />
    {#if usaveis.length || arruma}
      <section aria-labelledby="t-novo">
        <h2 id="t-novo">Começar de um modelo</h2>
        <div class="modelos">
          {#each usaveis as m, i (m.id)}
            <div class={['modelo sobe', { apagado: !m.ativo }]} style:--i={i}>
              <button class="mod" onclick={(e) => { if (pode(m) && m.ativo) { naoCriou = ''; novo = { m, de: origemDe(e) }; } else edita = { m, de: origemDe(e) }; }}>
                <span class="fundo" aria-hidden="true"><span class="folhinha"><i class="topo"></i>{#each tracos(m.texto) as l, k (k)}<span>{#each l as t, j (j)}<i class={t.tom} style:width="{t.w}%"></i>{/each}</span>{/each}</span></span>
                <b>{m.nome}</b><small>{!m.ativo ? 'Fora de uso' : m.perguntas.length ? `Pergunta ${plural(m.perguntas.length, 'coisa', 'coisas')}` : 'Preenche sozinho'}</small>
              </button>
              {#if arruma}<button class="bt solto so lapis" aria-label="Mudar o modelo {m.nome}" onclick={(e) => (edita = { m, de: origemDe(e) })}><Icone nome="lapis" t={18} /></button>{/if}
            </div>
          {/each}
          {#if arruma}<button class="mod outro sobe" style:--i={usaveis.length} onclick={(e) => (edita = { m: emBranco(), de: origemDe(e) })}><span class="fundo"><Icone nome="mais" t={26} /></span><b>Outro modelo</b><small>Com o texto da clínica</small></button>{/if}
        </div>
      </section>
    {/if}
    <section aria-labelledby="t-dia">
      <div class="linha larga quebra">
        <div class="linha dia">
          <button class="bt solto so" aria-label="Dia anterior" onclick={() => (dia = somaDias(dia, -1))}><Icone nome="esq" /></button>
          <h2 id="t-dia">{alta(diaFalado(dia, sessao.hoje))}</h2>
          <button class="bt solto so" aria-label="Dia seguinte" disabled={dia >= sessao.hoje} onclick={() => (dia = somaDias(dia, 1))}><Icone nome="dir" /></button>
        </div>
        <div class="rolagem"><Segmento nome="Mostrar" opcoes={[{ v: 'todos', t: 'Todos' }, { v: 'rascunho', t: `Rascunhos${n('rascunho')}` }, { v: 'espera', t: `Espera o paciente${n('espera')}` }, { v: 'pronto', t: `Prontos${n('pronto')}` }]} valor={filtro} onmuda={(v) => (filtro = v)} /></div>
      </div>
      {#if falhou}<p class="erro linha" role="alert">{falhou}<button class="bt" onclick={() => { void busca_(); void lerModelos(); }}>Tentar de novo</button></p>
      {:else if lista && !vistos.length}<p class="nada">{lista.length ? 'Nada com este filtro.' : dia === sessao.hoje ? 'Nenhum documento hoje. Escolha um modelo para começar.' : 'Nenhum documento neste dia.'}</p>
      {:else}
        <ul>
          {#each vistos as d, i (d.id)}
            {const s = $derived(situacao(d, h))}
            <li class="sobe" style:--i={Math.min(i, 9)}>
              <a href="/documentos/{d.id}" onclick={(e) => { if (e.ctrlKey || e.metaKey) return; e.preventDefault(); rota.vai(`/documentos/${d.id}`); }}>
                <time>{h(d.quando)}</time><span class="cresce"><b>{d.paciente.nome}</b><small>{d.titulo}</small></span><span class="por">{d.por}</span><span class={['etiqueta', s.tom]}><Icone nome={s.icone} t={14} />{s.t}</span><Icone nome="dir" t={18} />
              </a>
            </li>
          {/each}
        </ul>
        {#if mais}<button class="bt" onclick={() => busca_(mais)}>Ver mais</button>{/if}
      {/if}
    </section>
  </div>
{/if}

{#if novo}
  <Pop titulo={novo.m.nome} sub="Para quem é?" de={novo.de} largura={400} onfecha={() => (novo = null)}>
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
  .lista {
    display: grid;
    gap: 28px;
    align-content: start;
    max-width: 1240px;
  }
  .lista > :global(*) {
    min-width: 0;
  }
  h1 {
    margin-bottom: 4px;
  }
  .procura {
    position: relative;
    width: min(320px, 100%);
  }
  .procura > :global(svg) {
    position: absolute;
    left: 14px;
    top: 14px;
    color: var(--tinta-2);
  }
  .procura .entrada {
    padding-left: 44px;
  }
  .modelos {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: 14px;
    margin-top: 12px;
  }
  .modelo {
    position: relative;
  }
  .mod {
    display: block;
    width: 100%;
    border-radius: var(--r-g);
  }
  .fundo {
    display: grid;
    place-items: end center;
    height: 138px;
    margin-bottom: 10px;
    border-radius: var(--r-g);
    background: var(--nevoa);
    overflow: hidden;
    transition: background-color 220ms;
  }
  .outro .fundo {
    place-items: center;
    border: 1.5px dashed var(--linha-forte);
    background: none;
    color: var(--tinta-2);
  }
  .mod:hover .fundo {
    background: var(--suave);
  }
  .folhinha {
    display: grid;
    align-content: start;
    gap: 6px;
    width: 78%;
    height: 118px;
    padding: 14px;
    border: 1px solid var(--linha-forte);
    border-bottom: 0;
    border-radius: 5px 5px 0 0;
    background: #fff;
    transform: translateY(6px);
    transition: transform 280ms var(--curva), box-shadow 280ms;
  }
  .mod:hover .folhinha {
    transform: none;
    box-shadow: var(--sombra);
  }
  .folhinha span {
    display: flex;
    gap: 4%;
    min-height: 4px;
  }
  .folhinha i {
    height: 4px;
    border-radius: 2px;
    background: var(--linha-forte);
  }
  .folhinha .cor {
    background: var(--cor);
  }
  .folhinha .ambar {
    background: var(--ambar);
  }
  .folhinha .topo {
    height: 9px;
    margin-bottom: 4px;
    border-radius: 0;
    border-bottom: 1.5px solid var(--cor);
    background: linear-gradient(90deg, var(--cor) 34%, transparent 34%) no-repeat 0 0 / 100% 4px;
  }
  .lapis {
    position: absolute;
    right: 0;
    bottom: 0;
  }
  .apagado .fundo {
    opacity: 0.5;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .dia {
    gap: 2px;
    margin-left: -12px;
  }
  .rolagem {
    max-width: 100%;
    overflow-x: auto;
    scrollbar-width: none;
  }
  ul {
    margin: 12px 0;
    border-top: 1px solid var(--linha);
  }
  li {
    border-bottom: 1px solid var(--linha);
  }
  li a {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 50px;
    padding: 6px 10px;
    margin: 0 -10px;
    border-radius: var(--r);
    transition: background-color 180ms;
  }
  li a:hover {
    background: var(--nevoa);
  }
  time {
    width: var(--alvo);
    font-variant-numeric: tabular-nums;
    color: var(--tinta-2);
  }
  .por {
    width: 200px;
    color: var(--tinta-2);
  }
  li .etiqueta {
    min-width: 0;
  }
  li a > :global(svg) {
    color: var(--tinta-3);
  }
  .nada {
    padding: 26px 0;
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
  @media (max-width: 760px) {
    .por,
    li a > :global(svg) {
      display: none;
    }
    li a {
      gap: 10px;
    }
    time {
      width: auto;
    }
    .modelos {
      display: flex;
      margin-inline: -16px;
      padding: 0 16px 4px;
      overflow-x: auto;
      scrollbar-width: none;
    }
    .modelo,
    .outro {
      width: 150px;
      flex: none;
    }
  }
</style>
