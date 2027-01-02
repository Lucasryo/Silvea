<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { donos, esquece, traz } from '../areas/animal/donos.svelte';
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { NOME } from '../agenda/grade';
  import { pasta } from '../agenda/pasta';
  import { passos } from '../desfazer/passos.svelte';
  import { ehErro, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, diaFalado, horaDe, idadeDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso, Id, Paciente, PacienteDaLista } from '../nucleo/tipos';
  import { faz, telefone } from '../pacientes/diz';
  import Ficha from '../pacientes/Ficha.svelte';
  import { comeco } from '../primeiro/chegada.svelte';
  import { falaDeConvenio } from '../primeiro/enxuto';
  import { pacientes as l, type Quais } from '../pacientes/lista.svelte';
  import { fichas } from '../pecas/fichas.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { ehData, ehNumero } from '../pecas/acha';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Lote from '../pecas/novas/Lote.svelte';
  import { Marca } from '../pecas/novas/marca.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** A lista toda da clínica, e a ficha em página inteira. O telefone toca, três letras, Enter, e a pessoa está na tela. */
  const pedaco = $derived(rota.pedacos[0] === 'pacientes' ? rota.pedacos[1] : undefined);
  const repetidos = $derived(pedaco === 'repetidos');
  const id = $derived(repetidos ? undefined : pedaco);
  const edita = $derived(sessao.pode('EditarPaciente'));

  // A ficha
  let p = $state.raw<Paciente | null>(null);
  let erroFicha = $state('');
  $effect(() => {
    const x = id;
    erroFicha = '';
    if (!x) return void (p = null);
    // Já vista há pouco: aparece na hora e se atualiza por baixo. Sem escutar a memória: a resposta grava nela, e isto pediria de novo sem parar.
    p = untrack(() => fichas.de(x)) ?? null;
    fichas.traz(x).then((r) => x === id && (p = r), (e: unknown) => x === id && !p && (erroFicha = recado(e)));
  });
  // Desfazer a ficha que acabou de nascer: ela não existe mais, e a tela volta para a lista.
  onMount(() => passos.aoVoltar(() => {
    const x = id;
    void l.busca();
    if (x) fichas.traz(x).then((r) => x === id && (p = r), (e: unknown) => {
      if (!ehErro(e, 'nao_encontrado')) return;
      fichas.esquece(x);
      if (x === id) rota.vai('/pacientes', true);
    });
  }));
  function mudou(n: Paciente): void {
    p = n;
    fichas.poe(n);
    l.mudou(n);
  }

  // A lista
  onMount(() => {
    if (!l.buscou) void l.busca();
    if (l.repetidos === null) l.contaRepetidos();
  });
  const marca = new Marca();
  const abas = $derived.by(() => {
    const c = l.contas;
    const a: { v: Quais | 'repetidos'; t: string; n?: number | undefined; ponto?: boolean }[] = [{ v: '', t: 'Todos', n: c?.todos }];
    if (l.deHoje.size) a.push({ v: 'hoje', t: 'De hoje', n: l.deHoje.size });
    if (c?.sumidos) a.push({ v: 'sumidos', t: 'Sumidos', n: c.sumidos });
    if (c?.convenio) a.push({ v: 'convenio', t: 'Convênio vencido', n: c.convenio });
    if (c?.sem_telefone) a.push({ v: 'sem_telefone', t: 'Sem telefone', n: c.sem_telefone });
    if (edita && (l.repetidos || repetidos)) a.push({ v: 'repetidos', t: 'Repetidos', n: l.repetidos ?? undefined });
    return a;
  });
  function troca(v: Quais | 'repetidos'): void {
    marca.limpa();
    if (v === 'repetidos') return rota.vai('/pacientes/repetidos');
    l.troca(v);
    if (repetidos) rota.vai('/pacientes');
  }
  interface Linha { id: Id; nome: string; nascimento: string | null | undefined; falecido_em?: string | null | undefined; telefone: string | null | undefined; convenio: string | null | undefined; validade: string | null | undefined; ultima: string | null | undefined; proximo: string | null | undefined; hoje: Compromisso | undefined }
  const daLista = (x: PacienteDaLista): Linha => ({ id: x.id, nome: x.nome_social ?? x.nome, nascimento: x.nascimento, falecido_em: x.falecido_em, telefone: x.telefone, convenio: x.convenio, validade: x.convenio_validade, ultima: x.ultima, proximo: x.proximo, hoje: l.deHoje.get(x.id) });
  const vista = $derived.by((): Linha[] => {
    if (l.quais !== 'hoje') return l.itens.map(daLista);
    // Os de hoje vêm da agenda. O resto do cadastro chega depois, sem segurar a lista.
    return [...l.deHoje.values()].map((c) => {
      const f = l.itens.find((x) => x.id === c.paciente.id) ?? fichas.de(c.paciente.id);
      return f ? daLista(f as PacienteDaLista) : { id: c.paciente.id, nome: c.paciente.nome, nascimento: null, telefone: undefined, convenio: undefined, validade: null, ultima: null, proximo: null, hoje: c };
    });
  });
  /** Quem só atende particular não tem coluna de convênio, até aparecer alguém com um. */
  const comConvenio = $derived(!pal.bicho && (falaDeConvenio(comeco.recebe, Boolean(sessao.eu?.convenios), null) || vista.some((x) => x.convenio)));
  $effect(() => {
    if (l.quais === 'hoje') for (const c of l.deHoje.values()) if (!fichas.de(c.paciente.id)) fichas.busca(c.paciente.id);
  });
  // Numa clínica de animal, a linha diz de quem ele é. A cada visita à lista pergunta de novo: tutor troca.
  if (pal.bicho) esquece();
  $effect(() => {
    if (pal.bicho && sessao.tem('veterinaria') && vista.length) void traz(vista.map((x) => x.id));
  });
  const comDatas = $derived(l.itens.some((x) => x.ultima !== undefined));
  const vivo = (c: Compromisso): boolean => c.situacao === 'chegou' || c.situacao === 'atendimento';
  const quando = (q: string): string => { const d = partes(q, sessao.fuso).dia; const f = diaFalado(d, sessao.hoje); return `${f.length > 12 ? diaCurto(d) : f}, ${horaDe(q, sessao.fuso)}`; };
  const tomHoje = (c: Compromisso): string => (c.situacao === 'chegou' || c.situacao === 'atendimento' ? 'cor' : c.situacao === 'faltou' ? 'atencao' : '');

  // Teclado: a busca fica à mão, as setas andam, Enter abre, X marca.
  let campo = $state<HTMLInputElement>();
  function anda(d: number): void {
    const o = l.ordem;
    if (!o.length) return;
    const i = o.indexOf(l.vez);
    l.vez = o[Math.max(0, Math.min(o.length - 1, i + d))]!;
    document.querySelector(`tr[data-id="${l.vez}"]`)?.scrollIntoView({ block: 'nearest' });
  }
  function tecla(e: KeyboardEvent): void {
    if (pedaco || e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || document.querySelector('dialog[open]')) return;
    const a = e.target as HTMLElement;
    const naBusca = a === campo;
    if (!naBusca && a.closest?.('input:not([type=checkbox]), textarea, select, [role=tab]')) return;
    if (e.key === 'ArrowDown' || (e.key === 'j' && !naBusca)) anda(1);
    else if (e.key === 'ArrowUp' || (e.key === 'k' && !naBusca)) anda(-1);
    else if (e.key === 'Enter' && l.vez && (naBusca || a === document.body)) rota.vai(`/pacientes/${l.vez}`);
    else if (e.key === 'x' && !naBusca && l.vez) marca.toca(l.vez, l.ordem);
    else if (e.key === '/' && !naBusca) campo?.focus();
    else if (e.key === 'Escape' && naBusca && l.texto) {
      l.texto = '';
      l.digita();
    } else return;
    e.preventDefault();
  }
  // Voltar da ficha encontra a lista na mesma altura.
  let naLista = false;
  $effect.pre(() => {
    if (naLista && pedaco) l.rolagem = scrollY;
    if (pedaco) scrollTo(0, 0);
    else if (!naLista && l.rolagem) void tick().then(() => scrollTo(0, l.rolagem));
    naLista = !pedaco;
  });
  onDestroy(() => void (naLista && (l.rolagem = scrollY)));
  const chega = (n: HTMLElement): (() => void) => {
    const o = new IntersectionObserver((e) => e[0]?.isIntersecting && void l.busca(true), { rootMargin: '600px' });
    o.observe(n);
    return () => o.disconnect();
  };

  const marcados = $derived(vista.filter((x) => marca.ids.has(x.id)));
  async function copia(): Promise<void> {
    const f = marcados.filter((x) => x.telefone);
    try {
      await navigator.clipboard.writeText(f.map((x) => `${x.nome}\t${telefone(x.telefone!)}`).join('\n'));
      avisos.mostra(`${plural(f.length, 'telefone copiado', 'telefones copiados')}.${f.length < marcados.length ? ` ${plural(marcados.length - f.length, 'pessoa não tem', 'pessoas não têm')}.` : ''}`);
    } catch {
      avisos.ruim('O navegador não deixou copiar.');
    }
  }
  type Aberto = { q: 'novo'; de: Origem } | { q: 'horario'; id: Id; de: Origem } | { q: 'celular'; c: Compromisso; de: Origem } | { q: 'mensagem'; quem: { id: Id; nome: string }[]; de: Origem } | { q: 'juntar'; sai: Id; fica: Id; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (x: Aberto): void => void (pop === x && (pop = null));
  const nova = (e: Event): void => void (pop = { q: 'novo', de: origemDe(e) });
</script>

<svelte:window onkeydown={tecla} />
{#if id}
  {#if p && p.id === id}{#key p.id}<Ficha paciente={p} onmudou={mudou} onhorario={(c, de) => { agenda.aplica(c); pop = { q: 'horario', id: c.id, de }; }} />{/key}
  {:else if erroFicha}<div class="pagina"><Vazio titulo="Não abriu" texto={erroFicha}><button class="bt" onclick={() => rota.vai('/pacientes')}>Ver a lista</button></Vazio></div>
  {:else}<div class="pagina"><Osso n={5} alto={64} /></div>{/if}
{:else}
  <Faixa>
    <Abas nome="Quais {pal.uns}" opcoes={abas} valor={repetidos ? 'repetidos' : l.quais} onmuda={troca} naFaixa />
    <span class="cresce"></span>
    {#if !repetidos}
      <label class="acha"><Icone nome="busca" /><input bind:this={campo} class="entrada" type="search" placeholder={pal.bicho ? 'Animal ou tutor' : 'Nome, nascimento, telefone ou CPF'} aria-label="Procurar {pal.um}" autocomplete="off" spellcheck="false" bind:value={l.texto} oninput={() => l.digita()} {@attach (n) => { if (matchMedia('(hover: hover)').matches) n.focus({ preventScroll: true }); }} /><kbd>/</kbd></label>
    {/if}
    {#if edita}<button class="bt tinta" onclick={nova}>{pal.bicho ? 'Novo animal' : 'Nova ficha'}</button>{/if}
  </Faixa>
  {#if repetidos}{#await import('../pacientes/Repetidos.svelte') then { default: Repetidos }}<Repetidos />{/await}
  {:else}
    <div class="pagina">
      {#if sessao.tem('imagens') && (edita || sessao.pode('EditarProntuario'))}{#await import('../imagens/AvisoSemDono.svelte') then { default: AvisoSemDono }}<AvisoSemDono />{/await}{/if}
      {#if l.erro}<p class="erro" role="alert">{l.erro} <button class="bt link" onclick={() => l.busca()}>Tentar de novo</button></p>
      {:else if !l.buscou && l.quais !== 'hoje'}<Osso n={10} alto={47} />
      {:else if !vista.length}
        {#if !l.texto.trim() && !l.quais}{#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="pacientes" titulo="{pal.Uns} começam a entrar aqui" texto="Quem é, quando veio e quando volta, numa linha. A primeira ficha pede só o nome." botao={edita ? 'Criar a primeira ficha' : undefined} onfaz={nova}>{#if sessao.pode('ConfigurarModulos')}<button class="trecho" onclick={() => rota.vai('/importar/mudanca')}>Vim de outro sistema</button>{/if}</Previa>{/await}
        {:else}<Vazio titulo={ehData(l.texto) ? `Ninguém nasceu em ${l.texto.trim()}` : l.texto.trim() ? `Ninguém com "${l.texto.trim()}"` : 'Nenhuma ficha aqui'} texto={l.texto.trim() ? 'Tente o telefone, o CPF ou só o começo do nome.' : 'Ninguém nesta situação.'}>
          {#if edita && !l.quais && !ehData(l.texto)}<button class="bt" onclick={nova}>{ehNumero(l.texto) ? 'Criar a ficha com este número' : `Criar a ficha de ${l.texto.trim()}`}</button>{/if}</Vazio>{/if}
      {:else}
        <Tabela nome={pal.Uns} vez={l.quais}>
          {#snippet alto()}
            <th class="marca"><Caixinha nome="Marcar todos os que aparecem" sim={marcados.length > 0 && marcados.length === vista.length} meio={marcados.length > 0} onmuda={() => marca.tudo(l.ordem)} /></th>
            <th>Nome</th><th class="fone">{pal.bicho ? 'Tutor' : 'Telefone'}</th>{#if comConvenio}<th class="larga conv">Convênio</th>{/if}
            {#if comDatas}<th class="larga">Última vez</th><th>Próximo horário</th>{/if}<th class="hoje">Hoje</th>
          {/snippet}
          {#snippet linhas()}
            {#each vista as x (x.id)}
              {const vencido = $derived(Boolean(x.validade && x.validade < sessao.hoje))}
              <tr data-id={x.id} class={['toca', { sim: marca.ids.has(x.id), vez: l.vez === x.id }]} onclick={naLinha(() => rota.vai(`/pacientes/${x.id}`))}>
                <td class="marca"><Caixinha nome="Marcar {x.nome}" sim={marca.ids.has(x.id)} onmuda={(t) => marca.toca(x.id, l.ordem, t)} /></td>
                <td class="um"><a class="nome" href="/pacientes/{x.id}" {@attach liga}>{x.nome}<span>{[donos.get(x.id)?.especie, idadeDe(x, sessao.hoje)].filter(Boolean).join(', ')}</span></a></td>
                <td class={['tres', { apagado: !x.telefone }]}>{#if donos.get(x.id)}<span class="tutor">{donos.get(x.id)!.tutor}</span>{/if}{#if x.telefone}<span class="disca">{telefone(x.telefone)}</span>{:else if x.telefone === null}Sem telefone{/if}</td>
                {#if comConvenio}<td class="larga">{x.convenio ?? (x.convenio === null ? 'Particular' : '')}{#if vencido}<span class="etiqueta critico vence">vencido</span>{/if}</td>{/if}
                {#if comDatas}<td class="larga apagado">{x.ultima ? faz(partes(x.ultima, sessao.fuso).dia, sessao.hoje) : 'nunca veio'}</td><td>{x.proximo ? quando(x.proximo) : ''}</td>{/if}
                <td class="quatro">{#if x.hoje}<span class={['etiqueta', tomHoje(x.hoje)]} style:--p={pasta(x.hoje.profissional_id)}>{#if vivo(x.hoje)}<i class="aqui"></i>{/if}{horaDe(x.hoje.inicio, sessao.fuso)}, {NOME[x.hoje.situacao].toLowerCase()}</span>{/if}</td>
              </tr>
            {/each}
          {/snippet}
        </Tabela>
        {#if l.cursor && l.quais !== 'hoje'}<p class="mais" {@attach chega}>{l.indo ? 'Buscando mais' : ''}</p>{/if}
        <p class="miudo teclas"><kbd>/</kbd> procura <kbd>↑</kbd> <kbd>↓</kbd> andam <kbd>Enter</kbd> abre <kbd>X</kbd> marca</p>
      {/if}
    </div>
  {/if}
{/if}

{#if marcados.length && !pedaco}
  <Lote diz={pal.bicho ? plural(marcados.length, 'animal marcado', 'animais marcados') : plural(marcados.length, 'pessoa marcada', 'pessoas marcadas')} onlimpa={() => marca.limpa()}>
    {#snippet children()}
      {#if edita && marcados.length === 2}<button class="bt" onclick={(e) => (pop = { q: 'juntar', sai: marcados[1]!.id, fica: marcados[0]!.id, de: origemDe(e) })}>Juntar as duas</button>{/if}
      <button class="bt" onclick={copia}>Copiar telefones</button>
      {#if sessao.pode('GerenciarCampanhas')}<button class="bt" onclick={(e) => (pop = { q: 'mensagem', quem: marcados, de: origemDe(e) })}>Mensagem</button>{/if}
    {/snippet}
  </Lote>
{/if}

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'novo'}
      <Pop capa="paciente" titulo={pal.bicho ? 'Novo animal' : 'Nova ficha'} sub={pal.bicho ? 'O nome do animal e o do tutor já bastam.' : 'O nome já basta para começar.'} de={x.de} tipo="centro" largura={440} onfecha={() => some(x)}>
        {#snippet children(fecha)}{#await import('../pecas/NovoPaciente.svelte') then { default: NovoPaciente }}<NovoPaciente nome={l.texto.trim()} onpronto={(n) => { fecha(); l.texto = ''; void l.busca(); rota.vai(`/pacientes/${n.id}`); }} />{/await}{/snippet}
      </Pop>
    {:else if x.q === 'horario'}{#await import('../agenda/PopCompromisso.svelte') then { default: PopCompromisso }}<PopCompromisso id={x.id} de={x.de} onfecha={() => some(x)} onmuda={(c) => { pedidos.muda = c; rota.vai('/agenda'); }} oncelular={(c) => (pop = { q: 'celular', c, de: x.de })} />{/await}
    {:else if x.q === 'celular'}{#await import('../pecas/PopLink.svelte') then { default: PopLink }}<PopLink assunto="preconsulta" id={x.c.id} paciente={x.c.paciente.id} nome={x.c.paciente.nome} de={x.de} onfecha={() => some(x)} />{/await}
    {:else if x.q === 'mensagem'}{#await import('../pacientes/PopLote.svelte') then { default: PopLote }}<PopLote quem={x.quem} de={x.de} onfecha={() => some(x)} onfoi={() => marca.limpa()} />{/await}
    {:else}{#await import('../pacientes/PopJuntar.svelte') then { default: PopJuntar }}<PopJuntar sai={x.sai} fica={x.fica} de={x.de} onfecha={() => some(x)} onjuntou={(f) => { marca.limpa(); void l.busca(); l.contaRepetidos(); rota.vai(`/pacientes/${f}`); }} />{/await}{/if}
  {/key}
{/if}

<style>
  .acha {
    position: relative;
    flex: 0 1 300px;
    min-width: 0;
  }
  .acha > :global(svg) {
    position: absolute;
    left: 10px;
    top: 50%;
    translate: 0 -50%;
    color: var(--tinta-3);
    pointer-events: none;
  }
  .acha .entrada {
    min-height: var(--alvo);
    padding: 4px 30px 4px 33px;
  }
  .acha kbd {
    position: absolute;
    right: 8px;
    top: 50%;
    translate: 0 -50%;
    pointer-events: none;
  }
  .acha input:placeholder-shown {
    text-overflow: ellipsis;
  }
  .acha:focus-within kbd,
  .acha:has(input:not(:placeholder-shown)) kbd {
    display: none;
  }
  kbd {
    display: inline-block;
    min-width: 19px;
    padding: 0 5px;
    border: 1px solid var(--linha-forte);
    border-radius: 5px;
    background: var(--papel);
    color: var(--tinta-2);
    font: 550 11.5px/17px Inter, sans-serif;
    text-align: center;
  }
  tr.vez {
    background: var(--nevoa);
    box-shadow: inset 3px 0 var(--cor);
  }
  .fone {
    min-width: 170px;
  }
  .tutor {
    margin-right: 10px;
    color: var(--tinta);
  }
  .conv {
    min-width: 200px;
  }
  /* O telefone fica sempre à vista: quem encolhe é o nome do tutor. */
  @media (min-width: 761px) {
    td.tres.tres {
      max-width: 340px;
    }
    .tutor {
      display: inline-block;
      max-width: 170px;
      overflow: hidden;
      text-overflow: ellipsis;
      vertical-align: bottom;
    }
  }
  .hoje {
    min-width: 200px;
  }
  .disca {
    display: inline-block;
    white-space: nowrap;
  }
  .vence {
    margin-left: 8px;
  }
  .aqui {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ambar);
  }
  .mais {
    min-height: 40px;
    padding-top: 12px;
    color: var(--tinta-3);
    text-align: center;
  }
  .teclas {
    margin-top: 14px;
    word-spacing: 1px;
  }
  .teclas kbd:not(:first-child) {
    margin-left: 10px;
  }
  .teclas kbd + kbd {
    margin-left: 0 !important;
  }
  @media (max-width: 760px) {
    /* A idade separa dois nomes iguais: o nome quebra de linha antes de ela sumir. */
    .nome {
      white-space: normal;
    }
    .nome span {
      display: inline !important;
      margin-left: 8px !important;
    }
    /* Nome e idade têm a linha inteira, e o telefone desce antes de ser cortado. */
    tr.toca.toca > td.um {
      grid-column: 2 / -1;
    }
    tr.toca.toca > td.tres {
      white-space: normal;
    }
  }
  @media (hover: none), (max-width: 900px) {
    .teclas,
    .acha kbd {
      display: none;
    }
  }
</style>
