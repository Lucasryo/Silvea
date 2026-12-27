<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { copia } from '../../nucleo/guarda';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../../nucleo/tempo';
  import { lista } from '../../nucleo/texto';
  import type { Id } from '../../nucleo/tipos';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { especie } from '../dados';
  import { escreve } from '../numero';
  import { faltaOuFaz } from '../tempo';
  import Linha from './Linha.svelte';
  import { Mesa } from './mesa.svelte';
  import Pesa from './Pesa.svelte';
  import Prepara from './Prepara.svelte';
  import Rapido from './Rapido.svelte';
  import { dizPonto, faltam, PAPEIS, rascunho, relogio, semMedida, SITUACAO, ultimas, type Cirurgia, type Parada, type Ponto, type Situacao } from './regra';
  import Roteiro from './Roteiro.svelte';
  import Teclado from './Teclado.svelte';

  /** A cirurgia inteira numa página: o roteiro, a linha da anestesia andando com o relógio, e o que se anota ao lado. */
  interface Props { id: Id; leitura?: boolean; /** Altura da barra fixa de quem hospeda, no pé da janela. */ barra?: number; onmudou?: () => void }
  const { id, leitura = false, barra = 0, onmudou = () => {} }: Props = $props();
  // Outra cirurgia é outra peça: quem usa põe `{#key id}`.
  // svelte-ignore state_referenced_locally
  const m = new Mesa(id, onmudou);
  onDestroy(() => m.fecha());
  const c = $derived(m.c);
  const viva = $derived(Boolean(c && c.situacao !== 'encerrada'));
  const manda = $derived(!leitura && viva && sessao.pode('EditarProntuario'));
  const anota = $derived(!leitura && viva && (sessao.pode('EditarProntuario') || sessao.pode('ChecarInfusao')));
  let usados = $state.raw<{ remedios: string[]; eventos: string[] }>({ remedios: [], eventos: [] });
  let pop = $state.raw<{ q: 'muda' | 'papel' | 'encerra' | 'desiste' | 'pesa'; de: Origem } | null>(null);
  onMount(() => {
    // O que a clínica mais usa é conforto: sem a lista, dá para escrever.
    if (!leitura) void le<{ remedios: string[]; eventos: string[] }>('/cirurgias/usados', { tentativas: 1 }).then((r) => (usados = r), () => {});
  });
  const semMaiuscula = (t: string): string => (t.startsWith('Sem ') ? t.toLowerCase() : t);
  const nomePac = $derived(c?.paciente.nome ?? '');
  const quem = $derived(c ? [c.paciente.especie ? especie(c.paciente.especie).toLowerCase() : '', c.paciente.raca && semMaiuscula(c.paciente.raca), c.paciente.tutor && `de ${c.paciente.tutor.nome}`].filter(Boolean).join(', ') : '');
  const peso = $derived(c?.paciente.peso ? `${escreve(c.paciente.peso.kg)} kg, ${faltaOuFaz(partes(c.paciente.peso.em, sessao.fuso).dia, sessao.hoje)}` : '');
  const sem = $derived(c?.situacao === 'andando' ? semMedida(m.linha, c.comecou_em, m.agora) : c?.situacao === 'recuperacao' ? semMedida(m.linha, c.terminou_em, m.agora) : null);
  const diario = $derived([...m.linha].reverse());
  const numeros = $derived(new Map(m.linha.filter((p) => p.tipo === 'remedio').map((p, i) => [p.id, i + 1])));
  const tira = (p: Ponto): boolean => anota && (p.preso || Boolean(p.pode_tirar && m.agora - Date.parse(p.chegou_em ?? p.quando) < 15 * 60_000));
  const passou = $derived(c ? { desde: Date.parse(c.situacao === 'recuperacao' ? (c.terminou_em ?? '') : (c.comecou_em ?? '')), dura: c.comecou_em && c.terminou_em ? Date.parse(c.terminou_em) - Date.parse(c.comecou_em) : 0 } : null);
  /** Até o começo da cirurgia: depois dela, o jejum não cresce mais. */
  const jejum = $derived(c?.jejum_desde ? `${Math.max(0, Math.floor(((c.comecou_em ? Date.parse(c.comecou_em) : m.agora) - Date.parse(c.jejum_desde)) / 3_600_000))} h, desde ${horaDe(c.jejum_desde, sessao.fuso)}` : '');
  const deixou = $derived((c?.roteiro ?? []).filter((e) => faltam(e, m.checagem)).map((e) => `${e.titulo.toLowerCase()} (${faltam(e, m.checagem)})`));
  async function anda(para: Situacao): Promise<void> {
    if (await m.muda({ situacao: para })) onmudou();
  }

  // O texto de quem operou: fica guardado aqui até subir, e sobe ao sair do campo.
  // svelte-ignore state_referenced_locally
  const guarda = copia<string>(`cirurgia.${id}.texto`, () => 0);
  let texto = $state(guarda.le() ?? '');
  let leu = false;
  $effect(() => {
    if (!c || leu) return;
    leu = true;
    texto ||= c.descricao ?? '';
  });
  async function sobeTexto(): Promise<void> {
    // Quem sai do campo para tocar em Encerrar não pode perder o toque: por isso o botão não apaga enquanto o texto sobe.
    if (!c || !manda || m.indo || (texto.trim() || null) === c.descricao) return;
    if (await m.muda({ descricao: texto.trim() || null })) guarda.tira();
  }
  /** "Foi pesado hoje" pede o peso, quando o de hoje não está na ficha: é dele que sai a dose. */
  function marca(q: Parada, i: string, e: Event): void {
    const kg = c?.paciente.peso;
    const pesou = kg && (partes(kg.em, sessao.fuso).dia === sessao.hoje || m.agora - Date.parse(kg.em) < 86_400_000);
    if (q === 'antes' && i === 'peso' && !pesou && !m.checagem.antes.includes('peso') && sessao.tem('modelos_especialidade')) pop = { q: 'pesa', de: origemDe(e) };
    else m.marca(q, i);
  }
  let motivo = $state('');
  let indo = $state(false);
  let falhou = $state('');
  async function encerra(descricao: string, fecha: () => void): Promise<void> {
    indo = true;
    falhou = '';
    try {
      await pede('POST', `/cirurgias/${id}/encerrar`, { versao: m.c!.versao, descricao });
      guarda.tira();
      fecha();
      avisos.mostra(`Ficha de ${nomePac} encerrada`);
      await m.busca();
      onmudou();
    } catch (e) {
      falhou = recado(e);
      void m.busca();
    }
    indo = false;
  }
  /** O painel de anotar é mais alto que a janela em tela baixa: aí ele para com o pé à vista, não com o topo. */
  let alto = $state(0);
  let janela = $state(innerHeight);
  const emCurso = $derived(c?.situacao === 'andando' || c?.situacao === 'recuperacao');
  const PROXIMO: Partial<Record<Situacao, { para: Situacao; t: string }>> = { preparo: { para: 'andando', t: 'Começar a cirurgia' }, andando: { para: 'recuperacao', t: 'Terminou, vai acordar' } };
  const ANTES: Partial<Record<Situacao, { para: Situacao; t: string }>> = { andando: { para: 'preparo', t: 'Voltar ao preparo' }, recuperacao: { para: 'andando', t: 'Voltar à cirurgia' } };
</script>

<svelte:window bind:innerHeight={janela} />
{#snippet linhaViva()}<section class="cartao grafico" aria-label="Linha da anestesia"><Linha c={c!} linha={m.linha} agora={m.agora} /></section>{/snippet}
{#if m.erro}<p class="erro" role="alert">{m.erro} {#if !c}<button class="bt link" onclick={m.busca}>Tentar de novo</button>{/if}</p>{/if}
{#if !c}{#if !m.erro}<Osso n={6} alto={56} />{/if}
{:else}
  {const p = $derived(PROXIMO[c.situacao])}{const v = $derived(ANTES[c.situacao])}
  <div class="mesa">
    <header>
      <div class="quem">
        <h2>{c.procedimento}</h2>
        <p><b>{nomePac}</b>, {quem}</p>
        {#if c.paciente.alergias.length}<p class="alergia"><Icone nome="alerta" /> Alergia a {lista(c.paciente.alergias).toLowerCase()}</p>{/if}
      </div>
      <div class="tempo">
        {#if c.situacao === 'andando' && passou}<b class="relogio" role="timer" aria-label="Tempo de cirurgia">{relogio(m.agora - passou.desde)}</b><small>em cirurgia desde {horaDe(c.comecou_em!, sessao.fuso)}</small>
        {:else if c.situacao === 'recuperacao' && passou}<b class="relogio" role="timer" aria-label="Tempo de recuperação">{relogio(m.agora - passou.desde)}</b><small>acordando. A cirurgia durou {Math.round(passou.dura / 60_000)} min</small>
        {:else}<span class={['etiqueta', { feito: !viva }]}>{SITUACAO[c.situacao]}</span>{#if c.marcada_para && viva}<small>marcada para {diaFalado(partes(c.marcada_para, sessao.fuso).dia, sessao.hoje)}, {horaDe(c.marcada_para, sessao.fuso)}</small>{:else if c.encerrada}<small>por {c.encerrada.por}{c.encerrada.conselho ? `, ${c.encerrada.conselho}` : ''}</small>{/if}{/if}
      </div>
      {#if manda || anota}<div class="passo">
        {#if p}<button class="bt tinta grande" disabled={m.indo} onclick={() => anda(p.para)}>{p.t}</button>
        {:else if manda}<button class="bt tinta grande" disabled={indo} onclick={(e) => { falhou = ''; pop = { q: 'encerra', de: origemDe(e) }; }}>Encerrar a ficha</button>{/if}
        {#if v}<button class="bt solto" onclick={() => m.indo || anda(v.para)}>{v.t}</button>{:else if manda}<button class="bt solto" onclick={(e) => { falhou = ''; pop = { q: 'desiste', de: origemDe(e) }; }}>Não vai acontecer</button>{/if}
      </div>{/if}
    </header>

    {#if m.semRede}<p class="rede surge" role="status"><b>Sem internet.</b> {m.presas === 1 ? 'Uma anotação está guardada' : `${m.presas} anotações estão guardadas`} neste aparelho e {m.presas === 1 ? 'sobe sozinha' : 'sobem sozinhas'}, com a hora certa.</p>{/if}
    {#each m.caderno.recusados as r (r.p.id)}<p class="rede recusa" role="alert"><span class="cresce"><b>Não entrou: {dizPonto(r.p)}, às {horaDe(r.p.quando, sessao.fuso)}.</b> {r.motivo}</span><button class="bt" onclick={() => m.caderno.viu(r.p.id)}>Entendi</button></p>{/each}

    <div class={['corpo', { so: !anota }]}>
      {#if c.roteiro}<div class="roteiro"><Roteiro roteiro={c.roteiro} checagem={m.checagem} situacao={c.situacao} edita={anota} onmarca={marca} /></div>{/if}
      <div class="meio">
        {#if emCurso}{@render linhaViva()}{/if}
        <dl>
          <div><dt>Peso</dt><dd class={{ falta: !peso && viva }}>{peso || 'Sem peso na ficha'}</dd></div>
          <div><dt>Jejum</dt><dd>{jejum || 'Ninguém disse'}</dd></div>
          <div><dt>Risco</dt><dd>{c.risco ? `ASA ${c.risco}` : 'Ninguém disse'}</dd></div>
          <div class="sala"><dt>Na sala</dt><dd>{#if c.equipe.length}{#each c.equipe as g, i (i)}<span>{g.nome}<small>{PAPEIS.find((x) => x.v === g.papel)?.t.toLowerCase()}</small></span>{/each}{:else}Ninguém disse{/if}</dd></div>
          {#if anota}<button class="bt solto" onclick={(e) => (pop = { q: 'muda', de: origemDe(e) })}>Mudar</button>{/if}
        </dl>
        {#if !emCurso && (viva || m.linha.length)}{@render linhaViva()}{/if}
        {#if c.situacao === 'recuperacao' && manda}
          <section class="texto"><div class="linha larga"><label for="{id}-t">Como foi a cirurgia</label>{#if !texto.trim()}<button class="bt solto" onclick={() => { texto = rascunho(c, m.linha, sessao.fuso); guarda.poe(texto); }}>Começar pelo que foi anotado</button>{/if}</div>
            <textarea id="{id}-t" class="entrada" rows="7" maxlength="20000" bind:value={texto} oninput={() => guarda.poe(texto)} onblur={sobeTexto}></textarea></section>
        {:else if c.descricao && c.situacao !== 'preparo'}<section class="texto"><h3>Como foi a cirurgia</h3><p>{c.descricao}</p></section>{/if}
      </div>
      {#if anota}<aside aria-label="Anotar" bind:clientHeight={alto} style:top="{Math.min(76, janela - barra - alto - 14)}px"><Teclado ultimas={ultimas(m.linha)} agora={m.agora} {sem} faixas={c.faixas} onanota={(x, conferido) => m.anota({ tipo: 'medida', ...x, ...(conferido && { conferido }) })} /><Rapido {c} linha={m.linha} {usados} onanota={(x) => m.anota(x)} /></aside>{/if}
      <section class="diario" aria-label="Tudo o que foi anotado">
        <div class="linha larga"><h3>{!m.linha.length ? 'Nada anotado ainda' : m.linha.length === 1 ? '1 anotação' : `${m.linha.length} anotações`}</h3>{#if m.linha.length}<button class="bt" onclick={(e) => (pop = { q: 'papel', de: origemDe(e) })}>Ver a ficha em papel</button>{/if}</div>
        <ol>{#each diario as x (x.id)}<li class={{ preso: x.preso }}><time>{horaDe(x.quando, sessao.fuso)}</time>{#if x.tipo === 'remedio'}<span class="n">{numeros.get(x.id)}</span>{:else}<span class={['ponto', { ev: x.tipo === 'evento' }]}></span>{/if}<span class="cresce">{dizPonto(x)}{#if x.nota && x.tipo !== 'evento'}<small>{x.nota}</small>{/if}</span><small class="por">{x.preso ? 'subindo' : (x.por ?? '')}</small>{#if tira(x)}<button class="bt solto" aria-label="Tirar: {dizPonto(x)}, {horaDe(x.quando, sessao.fuso)}" onclick={() => m.tira(x)}>Tirar</button>{/if}</li>{/each}</ol>
      </section>
    </div>
  </div>

  {#if pop?.q === 'muda'}<Pop titulo="Antes da cirurgia" sub={nomePac} de={pop.de} tipo="gaveta" largura={500} onfecha={() => (pop = null)}>{#snippet children(fecha)}<Prepara paciente={c!.paciente} c={c!} onpronto={(n: Cirurgia) => { m.c = n; onmudou(); fecha(); }} />{/snippet}</Pop>
  {:else if pop?.q === 'pesa'}<Pop titulo="Quanto {nomePac} pesa hoje?" sub="O peso entra na ficha, e as doses passam a usar este." de={pop.de} onfecha={() => (pop = null)}>{#snippet children(fecha)}<Pesa antes={peso} onpesa={(kg, ok) => m.pesa(kg, ok)} onpronto={() => { fecha(); onmudou(); }} />{/snippet}</Pop>
  {:else if pop?.q === 'papel'}{#await import('../../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Ficha anestésica de {nomePac}" folhas={[{ nome: 'Ficha', caminho: `/cirurgias/${id}/papel` }]} de={pop!.de} onfecha={() => (pop = null)} />{/await}
  {:else if pop?.q === 'encerra'}<Pop capa="assina" titulo="Encerrar a ficha?" sub="Depois disso ela não muda mais, e sai com o seu conselho." de={pop.de} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="pilha">
      {#if !texto.trim()}<p>Falta escrever como foi a cirurgia.</p>{/if}
      {#if deixou.length}<p>Sem marcar no roteiro: {lista(deixou)}. Vai assim no papel.</p>{/if}
      {#if m.presas}<p>{m.presas === 1 ? 'Uma anotação ainda está' : `${m.presas} anotações ainda estão`} subindo. Espere um instante.</p>{/if}
      {#if falhou}<p class="erro" role="alert">{falhou}</p>{/if}
      <div class="linha"><button class="bt cresce" onclick={fecha}>Ainda não</button><button class="bt tinta cresce" disabled={indo || m.indo || m.presas > 0 || !texto.trim()} onclick={() => encerra(texto.trim(), fecha)}>Encerrar</button></div></div>{/snippet}</Pop>
  {:else if pop?.q === 'desiste'}<Pop titulo="A cirurgia não vai acontecer" sub="A ficha fica guardada, com o motivo." de={pop.de} onfecha={() => (pop = null)}>{#snippet children(fecha)}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void encerra(motivo.trim(), fecha); }}>
      <label class="campo"><span>Por quê</span><textarea class="entrada" rows="3" data-foco maxlength="4000" bind:value={motivo}></textarea></label>
      {#if falhou}<p class="erro" role="alert">{falhou}</p>{/if}
      <button class="bt tinta todo" disabled={indo || !motivo.trim()}>Guardar e encerrar</button></form>{/snippet}</Pop>{/if}
{/if}

<style>
  .mesa {
    container: mesa / inline-size;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 12px 28px;
    padding-bottom: 16px;
  }
  .quem {
    flex: 1 1 280px;
    min-width: 0;
  }
  h2 {
    font-size: 19px;
  }
  .quem p {
    margin-top: 2px;
    color: var(--tinta-2);
  }
  .quem b {
    color: var(--tinta);
    font-weight: 600;
  }
  .quem .alergia {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
    padding: 4px 10px 4px 8px;
    border-radius: var(--r-p);
    background: var(--critico-suave);
    color: var(--critico);
    font-weight: 600;
  }
  .tempo {
    display: grid;
    justify-items: end;
    gap: 2px;
    text-align: right;
  }
  .relogio {
    font-size: 30px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.1;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .passo {
    display: grid;
    gap: 2px;
  }
  .grande {
    min-height: 46px;
    padding-inline: 20px;
    font-size: 15px;
  }
  .rede {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    margin-bottom: 14px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .rede b {
    font-weight: 600;
  }
  .corpo {
    display: grid;
    grid-template: 'roteiro aside' auto 'meio aside' auto 'diario aside' 1fr / minmax(0, 1fr) 340px;
    gap: 16px 28px;
    align-items: start;
  }
  .corpo.so {
    grid-template: 'roteiro' 'meio' 'diario' / minmax(0, 1fr);
  }
  .roteiro {
    grid-area: roteiro;
  }
  .meio {
    display: grid;
    grid-area: meio;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  aside {
    position: sticky;
    display: grid;
    grid-area: aside;
    gap: 20px;
    padding: 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra-p);
  }
  .diario {
    grid-area: diario;
  }
  .grafico {
    padding: 12px 16px 6px;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 6px 26px;
  }
  dl .bt {
    margin: -2px -12px 0 auto;
  }
  dt {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .sala dd {
    display: flex;
    flex-wrap: wrap;
    gap: 0 16px;
  }
  .sala small {
    margin-left: 5px;
  }
  .falta {
    color: var(--atencao);
    font-weight: 600;
  }
  .texto {
    display: grid;
    gap: 6px;
  }
  .texto label {
    font-weight: 600;
  }
  .texto textarea {
    line-height: 1.55;
  }
  .texto p {
    white-space: pre-line;
  }
  ol {
    margin-top: 6px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 42px;
    padding: 5px 0;
    border-top: 1px solid var(--linha);
  }
  li .cresce small {
    display: block;
  }
  li.preso {
    color: var(--tinta-2);
  }
  time {
    flex: none;
    width: 40px;
    color: var(--tinta-2);
  }
  .n,
  .ponto {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
  }
  .n {
    border: 1px solid var(--linha-forte);
    border-radius: 6px;
    background: var(--bandeja);
    font-size: 12px;
    font-weight: 600;
  }
  .ponto::before {
    content: '';
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--linha-forte);
  }
  .ponto.ev::before {
    background: var(--tinta-3);
  }
  .por {
    flex: none;
  }
  @container mesa (max-width: 960px) {
    .por {
      display: none;
    }
  }
  /* Numa coluna só, o que se anota vem antes do que se lê: é o que a mão procura. */
  @container mesa (max-width: 720px) {
    .corpo {
      grid-template: 'roteiro' 'aside' 'meio' 'diario' / minmax(0, 1fr);
    }
    .corpo.so {
      grid-template: 'roteiro' 'meio' 'diario' / minmax(0, 1fr);
    }
    aside {
      position: static;
    }
  }
  @container mesa (max-width: 480px) {
    .passo {
      flex: 1 1 100%;
    }
    .tempo {
      justify-items: start;
      text-align: left;
    }
    .grafico {
      margin-inline: -4px;
      padding: 10px 10px 4px;
    }
  }
</style>
