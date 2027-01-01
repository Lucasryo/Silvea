<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Canais from './Canais.svelte';
  import { duracaoDe, ha, pode, quando, SITUACOES, type Eu, type Incidente, type Incidentes, type SituacaoNota } from './console';
  import { explica, tituloDe } from './explica';
  import Regras from './Regras.svelte';

  /** O que as regras acharam e o que alguém abriu. Fecha sozinho quando o sinal some; o que uma pessoa abriu, uma pessoa fecha. */
  const { aba, qual, eu, onmudou }: { aba: 'incidentes' | 'regras' | 'canais'; qual: string | null; eu: Eu; onmudou: () => void } = $props();
  let v = $state.raw<Incidentes | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let abre = $state<string | null>(null);
  let novo = $state.raw<Origem | null>(null);
  const manda = $derived(pode(eu, 'operacao'));
  const olha = (): Promise<void> => le<Incidentes>('/plataforma/incidentes').then((r) => void ((v = r), (erro = '')), (e: unknown) => void (erro = recado(e)));
  deTempos(olha, 20_000);
  $effect(() => {
    if (qual) abre = qual;
  });
  onMount(() => () => (abre = null));
  const vivos = $derived((v?.itens ?? []).filter((i) => !i.fechou_em));
  const fechados = $derived((v?.itens ?? []).filter((i) => i.fechou_em));

  async function faz(f: () => Promise<unknown>, disse: string): Promise<boolean> {
    indo = true;
    try {
      await f();
      await olha();
      onmudou();
      avisos.mostra(disse);
      indo = false;
      return true;
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await olha();
    }
    indo = false;
    return false;
  }
  const muda = (i: Incidente, m: { assumir?: boolean; vi?: boolean; publico?: boolean; titulo?: string }, disse: string): Promise<boolean> => faz(() => pede('PATCH', `/plataforma/incidentes/${i.id}`, { versao: i.versao, ...m }, { repete: false }), disse);
  /** Contar às clínicas pede o texto de fora: o título das regras é interno. */
  let conta = $state.raw<{ i: Incidente; de: Origem } | null>(null);
  let paraFora = $state('');
  let nota = $state('');
  let situacao = $state<SituacaoNota>('investigando');
  let publica = $state(false);
  async function anota(e: SubmitEvent, i: Incidente): Promise<void> {
    e.preventDefault();
    if (await faz(() => pede('POST', `/plataforma/incidentes/${i.id}/notas`, { situacao, texto: nota.trim(), publico: publica }, { repete: false }), publica ? 'Escrito, e já aparece na página de situação.' : 'Escrito.')) nota = '';
  }
  let titulo = $state('');
  let texto = $state('');
  let nivel = $state<'mal' | 'olhar'>('mal');
  let publico = $state(false);
  async function cria(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    const id: Id = crypto.randomUUID();
    if (await faz(() => pede('POST', '/plataforma/incidentes', { id, titulo: titulo.trim(), texto: texto.trim(), nivel, publico }), 'Incidente aberto.')) {
      titulo = texto = '';
      fecha();
      abre = id;
      publica = publico;
    }
  }
</script>

<Faixa>
  <Abas nome="Alertas" opcoes={[{ v: 'incidentes', t: 'Incidentes', n: vivos.length || undefined }, { v: 'regras', t: 'Regras' }, { v: 'canais', t: 'Para onde avisa' }]} valor={aba} onmuda={(x) => (location.hash = x === 'incidentes' ? 'alertas' : `alertas/${x}`)} naFaixa />
  <span class="cresce"></span>
  {#if aba === 'incidentes'}<a class="bt solto" href="/situacao" target="_blank" rel="noopener">Ver a página de situação</a>{#if manda}<button class="bt tinta" onclick={(e) => (novo = origemDe(e))}>Abrir incidente</button>{/if}{/if}
</Faixa>
{#if aba === 'canais'}<Canais {manda} />
{:else}<div class="pagina-p">
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
    {#if !v}{#if !erro}<Osso n={5} alto={72} />{/if}
    {:else if aba === 'regras'}<Regras regras={v.regras} {manda} onmudou={olha} />
    {:else}
      {#if !vivos.length}<p class="calmo">Nada pede atenção agora.{#if v.contas.trinta}{' '}Em 30 dias, {plural(v.contas.trinta, 'incidente', 'incidentes')}{v.contas.graves ? `, ${plural(v.contas.graves, 'grave', 'graves')}` : ''}{v.contas.minutos ? `. Metade fechou em até ${plural(v.contas.minutos, 'minuto', 'minutos')}` : ''}.{/if}</p>{/if}
      {#each [vivos, fechados] as l, g (g)}{#if l.length}<section>{#if g}<h3>Já fecharam</h3>{/if}<ul>{#each l as i (i.id)}
        <li class={['inc sobe', { [i.nivel]: !i.fechou_em, sim: abre === i.id }]} id="inc-{i.id}">
          <button class="alto" aria-expanded={abre === i.id} onclick={() => ((abre = abre === i.id ? null : i.id), (nota = ''), (situacao = i.notas[0]?.situacao ?? 'investigando'), (publica = i.publico))}><span class="cresce"><b>{i.erro ? tituloDe(i.erro) : i.titulo}</b><small>{i.erro ? i.titulo : i.texto}</small></span><span class="lado"><b>{i.fechou_em ? duracaoDe(i) : `há ${duracaoDe(i)}`}</b><small>{i.fechou_em ? quando(i.abriu_em) : i.assumido_por ? `Com ${i.assumido_por}` : i.viu_por ? `${i.viu_por} viu` : i.viu_em ? 'Já viram' : 'Ninguém viu ainda'}</small></span></button>
          {#if abre === i.id}<div class="dentro">
              {#if i.erro}{const x = $derived(explica(i.erro))}<p class="diz">{x.efeito} {x.faz}</p><p class="apoio">{i.texto}</p>{#if x.ir}<p><a class="bt" href="#{x.ir.h}">{x.ir.t}</a></p>{/if}{/if}
              {#if manda || i.erro_id || i.recurso}<div class="linha quebra">
                {#if manda && !i.fechou_em}<button class={['bt', { tinta: !i.assumido_por }]} disabled={indo} onclick={() => muda(i, { assumir: !i.assumido_por }, i.assumido_por ? 'Ninguém está com ele agora.' : 'Está com você.')}>{i.assumido_por ? 'Largar' : 'Assumir'}</button>{#if !i.viu_em}<button class="bt" disabled={indo} onclick={() => muda(i, { vi: true }, 'Anotado. Agora ele só lembra de 12 em 12 horas.')}>Já vi</button>{/if}{/if}
                {#if i.erro_id}<a class="bt" href="#erros/{i.erro_id}">Abrir o erro</a>{/if}
                {#if i.recurso}<a class="bt" href="#recursos/{i.recurso}">Abrir o recurso</a>{/if}
                {#if manda}<button class="bt solto" disabled={indo} onclick={(e) => i.publico ? void muda(i, { publico: false }, 'Saiu da página de situação.') : ((paraFora = i.titulo_publico ?? (i.regra === 'manual' ? i.titulo : '')), (conta = { i, de: origemDe(e) }))}>{i.publico ? 'Tirar da página de situação' : 'Contar na página de situação'}</button>{/if}
              </div>{/if}
              <ol class="fio">
                {#if i.fechou_em}<li><time>{quando(i.fechou_em)}</time><b>Fechou{i.regra === 'manual' ? '' : ', o sinal sumiu'}</b></li>{/if}
                {#each i.notas as n (n.id)}<li><time>{quando(n.quando)}</time><b>{SITUACOES[n.situacao]}{#if n.publico}<span class="etiqueta">As clínicas leem</span>{/if}</b><p>{n.texto}</p>{#if n.quem}<small>{n.quem}</small>{/if}</li>{/each}
                {#if i.viu_em && i.viu_em !== i.assumido_em}<li><time>{quando(i.viu_em)}</time><b>{i.viu_por ?? 'Alguém'} viu</b></li>{/if}
                {#if i.assumido_em}<li><time>{quando(i.assumido_em)}</time><b>{i.assumido_por} assumiu</b></li>{/if}
                <li><time>{quando(i.abriu_em)}</time><b>Abriu{i.regra === 'manual' ? '' : ' sozinho'}</b></li>
              </ol>
              {#if manda && !i.fechou_em}<form class="pilha" onsubmit={(e) => anota(e, i)}>
                  <Segmento nome="Em que pé está" opcoes={(Object.keys(SITUACOES) as SituacaoNota[]).filter((s) => i.regra === 'manual' || s !== 'resolvido').map((s) => ({ v: s, t: SITUACOES[s] }))} valor={situacao} onmuda={(s) => (situacao = s)} />
                  <textarea class="entrada" rows="2" required minlength="3" maxlength="600" aria-label="O que se sabe" placeholder={publica ? 'O que a clínica precisa saber, sem jargão' : 'O que se sabe até agora'} bind:value={nota}></textarea>
                  <div class="linha larga quebra"><label class="linha"><input type="checkbox" bind:checked={publica} />{i.publico ? 'As clínicas leem na página de situação' : 'As clínicas leem, quando o incidente for contado lá'}</label><button class="bt tinta" disabled={indo || nota.trim().length < 3}>Escrever</button></div>
                  {#if i.regra !== 'manual'}<p class="miudo">Este fecha sozinho cinco minutos depois de o sinal sumir. Aberto {ha(i.abriu_em)}.</p>{/if}
                </form>{/if}
            </div>{/if}
        </li>{/each}</ul></section>{/if}{/each}
      {#if !v.itens.length}<Vazio titulo="Nenhum incidente" texto="Quando uma regra disparar, o incidente abre sozinho e avisa os canais ligados." />{/if}
    {/if}
  </div>{/if}
{#if conta}{const x = $derived(conta.i)}<Pop titulo="Contar na página de situação" sub="Todas as clínicas leem isto na hora. Diga o que elas sentem, sem jargão." de={conta.de} largura={420} onfecha={() => (conta = null)}>{#snippet children(fecha)}
  <form class="pilha" onsubmit={async (e) => { e.preventDefault(); if (await muda(x, { publico: true, titulo: paraFora.trim() }, 'As clínicas já veem na página de situação.')) fecha(); }}>
    <label class="campo"><span>O que as clínicas vão ler</span><input class="entrada" required minlength="3" maxlength="120" data-foco placeholder="Ex.: A agenda está mais lenta que o normal" bind:value={paraFora} /></label>
    {#if x.regra !== 'manual'}<p class="apoio">Aqui dentro o nome continua: {x.titulo}</p>{/if}
    <button class="bt tinta todo" disabled={indo || paraFora.trim().length < 3}>Contar às clínicas</button>
  </form>{/snippet}</Pop>{/if}
{#if novo}<Pop titulo="Abrir incidente" sub="Para o que as regras não enxergam, como um serviço de fora parado." de={novo} largura={440} onfecha={() => (novo = null)}>{#snippet children(fecha)}
  <form class="pilha" onsubmit={(e) => cria(e, fecha)}>
    <label class="campo"><span>O que está acontecendo</span><input class="entrada" required minlength="3" maxlength="200" data-foco bind:value={titulo} /></label>
    <label class="campo"><span>O que se sabe</span><textarea class="entrada" rows="3" required minlength="3" maxlength="1000" bind:value={texto}></textarea></label>
    <Segmento nome="Gravidade" cheio opcoes={[{ v: 'mal', t: 'Parou algo' }, { v: 'olhar', t: 'Atrapalha' }]} valor={nivel} onmuda={(n) => (nivel = n)} />
    <label class="linha"><input type="checkbox" bind:checked={publico} />Contar às clínicas na página de situação</label>
    <button class="bt tinta todo" disabled={indo}>Abrir incidente</button>
  </form>{/snippet}</Pop>{/if}

<style>
  label.linha {
    min-height: var(--alvo);
  }
  section + section {
    margin-top: 28px;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  .calmo {
    padding: 10px 0 24px;
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.35;
    max-width: 34ch;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  .inc {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: #fff;
    transition: box-shadow 220ms var(--curva);
  }
  .inc.mal {
    background: var(--critico-suave);
    border-color: transparent;
  }
  .inc.olhar {
    background: var(--atencao-suave);
    border-color: transparent;
  }
  .inc.sim {
    box-shadow: var(--sombra);
  }
  .alto {
    display: flex;
    align-items: center;
    gap: 18px;
    width: 100%;
    min-height: 62px;
    padding: 10px 16px;
    border-radius: var(--r-g);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  .mal > .alto b {
    color: var(--critico);
  }
  .olhar > .alto b {
    color: var(--atencao);
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .lado {
    flex: none;
    text-align: right;
  }
  .dentro {
    display: grid;
    gap: 18px;
    margin: 0 5px 5px;
    padding: 16px;
    border-radius: 10px;
    background: #fff;
    animation: surge 220ms ease-out;
  }
  .fio li {
    position: relative;
    display: grid;
    grid-template-columns: 116px minmax(0, 1fr);
    gap: 0 26px;
    padding-bottom: 18px;
  }
  .fio li:last-child {
    padding-bottom: 0;
  }
  .fio li > :not(time) {
    grid-column: 2;
  }
  .fio time {
    color: var(--tinta-2);
    font-size: 13px;
    text-align: right;
  }
  .fio li::before {
    content: '';
    position: absolute;
    left: 125px;
    top: 6px;
    width: 8px;
    height: 8px;
    border-radius: 0 50% 50%;
    background: var(--tinta-3);
    rotate: 45deg;
  }
  .fio li:first-child::before {
    background: var(--cor);
  }
  .fio li:not(:last-child)::after {
    content: '';
    position: absolute;
    left: 128.5px;
    top: 19px;
    bottom: 0;
    width: 1px;
    background: var(--linha-forte);
  }
  .fio .etiqueta {
    margin-left: 8px;
  }
  input[type='checkbox'] {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  @media (max-width: 620px) {
    .alto {
      flex-wrap: wrap;
      gap: 4px;
    }
    .alto .cresce {
      flex-basis: 100%;
    }
    .lado {
      display: flex;
      gap: 10px;
      align-items: baseline;
      text-align: left;
    }
    .fio li {
      grid-template-columns: minmax(0, 1fr);
      padding-left: 22px;
    }
    .fio li > * {
      grid-column: 1 !important;
      text-align: left !important;
    }
    .fio li::before {
      left: 0;
    }
    .fio li:not(:last-child)::after {
      left: 3.5px;
    }
    .dentro :global(.seg) {
      flex-wrap: wrap;
    }
  }
</style>
