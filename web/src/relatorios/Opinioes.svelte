<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { busca, le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso } from '../nucleo/tipos';
  import Espia from '../pecas/Espia.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import PopLink from '../pecas/PopLink.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { dizPeriodo, grupos, mancheteDaOpiniao, periodo } from './leitura';
  import PopPeriodo from './PopPeriodo.svelte';
  import PopTrata from './PopTrata.svelte';
  import type { Opiniao, Opinioes, Periodo } from './tipos';

  /** A nota de 0 a 10, quem precisa de uma ligação e o que foi dito. Quem atende vê só as contas. */
  let p = $state.raw<Periodo>(periodo('noventa', sessao.hoje));
  let quem = $state('');
  const ve = sessao.pode('VerIndicadores');
  const filtro = (mais: Record<string, string> = {}): string => busca({ ...p, profissional_id: quem, ...mais });
  const f = new Fonte(() => le<Opinioes>(`/opinioes${filtro()}`));
  const tristes = new Fonte(() => le<Opinioes>(`/opinioes${filtro({ abertas: 'true' })}`));
  let mais = $state.raw<Opiniao[]>([]);
  let cursor = $state<string | null>(null);
  function tudo(): void {
    void f.busca().then(() => {
      mais = [];
      cursor = f.dado?.cursor ?? null;
    });
    if (ve) void tristes.busca();
  }
  onMount(() => {
    tudo();
    return vigia(['opiniao'], tudo);
  });
  async function segue(): Promise<void> {
    if (!cursor) return;
    const r = await le<Opinioes>(`/opinioes${filtro({ cursor })}`).catch(() => null);
    if (!r) return;
    mais = [...mais, ...r.itens];
    cursor = r.cursor;
  }
  const d = $derived(f.dado);
  const maior = $derived(Math.max(1, ...(d?.notas ?? [])));
  const g = $derived(grupos(d?.notas ?? []));
  const faixa = (n: number): string => (n <= 6 ? 'ruim' : n <= 8 ? 'meio' : 'bom');
  const FAIXAS = [{ k: 'ruim', t: 'Insatisfeitos', d: 'de 0 a 6' }, { k: 'meio', t: 'Neutros', d: '7 e 8' }, { k: 'bom', t: 'Recomendam', d: '9 e 10' }];
  /** No mural entra quem escreveu: nota sozinha já está no desenho. */
  const falas = $derived([...(d?.itens ?? []), ...mais].filter((o) => o.texto));
  const quando = (q: string): string => alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje));
  const convidar = $derived(agenda.doDia(sessao.hoje).filter((c) => c.situacao === 'finalizado'));
  const convida = $derived(sessao.pode('EditarAgenda') || sessao.pode('MovimentarFila'));
  type Aberto = { q: 'quando' | 'quem' | 'convite' | 'como'; de: Origem } | { q: 'trata'; o: Opiniao; de: Origem } | { q: 'link'; c: Compromisso; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (x: Aberto): void => void (pop === x && (pop = null));
  const nomeDe = $derived(agenda.profissionais.find((x) => x.id === quem)?.nome);
</script>

<header class="linha larga quebra">
  <div class="cresce titulo">
    <h1>{d ? mancheteDaOpiniao(d.notas) : 'Opinião'}</h1>
    <p class="apoio">{d ? plural(d.respostas, 'resposta', 'respostas') : 'Respostas'}, <button class="trecho" onclick={(e) => (pop = { q: 'quando', de: origemDe(e) })}>{dizPeriodo(p, sessao.hoje)}</button>{#if ve && agenda.profissionais.length > 1}, <button class="trecho" onclick={(e) => (pop = { q: 'quem', de: origemDe(e) })}>{nomeDe ? `só ${nomeDe}` : 'toda a equipe'}</button>{/if}.</p>
  </div>
  {#if convida}<button class="bt tinta sem-papel" onclick={(e) => (pop = { q: 'convite', de: origemDe(e) })}><Icone nome="celular" t={18} />Pedir opinião</button>{/if}
</header>

{#if d?.respostas}
  <div class={['grade', { indo: f.indo, so: d.so_a_nota }]}>
    <section class="cartao notas sobe">
      <button class="nps" onclick={(e) => (pop = { q: 'como', de: origemDe(e) })}><strong>{d.nps}</strong><span>NPS<small>Como contamos</small></span></button>
      <div class="colunas">
        {#each d.notas as n, i (i)}
          <Espia largura={220}>
            <button type="button" class="col" aria-label="Nota {i}: {plural(n, 'pessoa', 'pessoas')}"><i class={faixa(i)} style:height="{n ? Math.max(5, (n / maior) * 150) : 2}px" style:--i={i}></i><span>{i}</span></button>
            {#snippet cartao()}<h3>Nota {i}</h3><p class="apoio">{plural(n, 'pessoa', 'pessoas')}, {Math.round((n / d.respostas) * 100)}% das respostas</p>{/snippet}
          </Espia>
        {/each}
      </div>
      <ul class="faixas">{#each FAIXAS as x, i (x.k)}<li><i class={x.k} aria-hidden="true"></i><span><b>{g[i]} {x.t.toLowerCase()}</b><small>{x.d}</small></span></li>{/each}</ul>
    </section>

    {#if !d.so_a_nota}
      <section class="sobe" style:--i={1}>
        <h2>{tristes.dado?.itens.length ? 'Ligue para eles' : 'Ninguém esperando uma ligação'}</h2>
        {#if tristes.dado?.itens.length}
          <ul class="tristes">{#each tristes.dado.itens as o, i (o.id)}
            <li class="cartao sobe" style:--i={i}><b class="nota">{o.nota}</b><span class="cresce"><b>{o.paciente ?? 'Paciente'}</b>{#if o.texto}<span class="fala">{o.texto}</span>{/if}<small>{quando(o.quando)}, com {o.profissional}{#if o.telefone}. <a href="tel:{o.telefone.replace(/\D/g, '')}">{o.telefone}</a>{/if}</small></span><button class="bt" onclick={(e) => (pop = { q: 'trata', o, de: origemDe(e) })}>Já falei</button></li>
          {/each}</ul>
        {:else}<p class="apoio">Nota até 6 aparece aqui na hora e vira uma tarefa da gerência.</p>{/if}
      </section>
    {/if}
  </div>
  {#if !d.so_a_nota && falas.length}
    <section>
      <h2>Nas palavras deles</h2>
      <div class="mural">
        {#each falas as o, i (o.id)}
          <article class="cartao sobe" style:--i={Math.min(i, 12)}><p>{o.texto}</p><footer class="linha"><Rosto nome={o.paciente ?? '?'} t={30} /><span class="cresce"><b class="corta">{o.paciente ?? 'Paciente'}</b><small>Nota {o.nota}, {o.profissional}. {quando(o.quando)}</small></span></footer>{#if o.tratamento}<p class="feito linha"><Icone nome="certo" t={16} /><span>{o.tratamento}</span></p>{/if}</article>
        {/each}
      </div>
      {#if cursor}<button class="bt todo mais" onclick={segue}>Ver mais antigas</button>{/if}
    </section>
  {/if}
{:else if d}<Vazio titulo="Ninguém respondeu {dizPeriodo(p, sessao.hoje)}" texto="Ao fim da consulta, mostre o código para o paciente. Ele responde no próprio celular, em meio minuto." />
{:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={tudo}>Tentar de novo</button></Vazio>{/if}

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'quando'}<PopPeriodo {p} de={x.de} onescolhe={(n) => { p = n; tudo(); }} onfecha={() => some(x)} />
    {:else if x.q === 'quem'}
      <Pop titulo="De quem?" largura={300} de={x.de} onfecha={() => some(x)}>{#snippet children(fecha)}<div class="lista">{#each [{ id: '', nome: 'Toda a equipe' }, ...agenda.profissionais] as k (k.id)}<button aria-pressed={k.id === quem} onclick={() => { quem = k.id; tudo(); fecha(); }}>{k.nome}{#if k.id === quem}<Icone nome="certo" t={18} />{/if}</button>{/each}</div>{/snippet}</Pop>
    {:else if x.q === 'como'}
      <Pop titulo="O que é o NPS" de={x.de} onfecha={() => some(x)}>{#snippet children()}<div class="como"><p>A pergunta é uma só: de 0 a 10, quanto você recomendaria a clínica?</p><p><b>Quem deu 9 ou 10</b> recomenda. <b>Quem deu até 6</b> saiu insatisfeito. Quem deu 7 ou 8 não entra na conta.</p><p>O NPS é quantos em cada cem recomendam, menos quantos saíram insatisfeitos. Vai de menos 100 a 100.</p><p class="apoio">Cada visita responde uma vez, e cada paciente recebe no máximo um convite por mês.</p></div>{/snippet}</Pop>
    {:else if x.q === 'convite'}
      <Pop titulo="Quem saiu da consulta hoje" sub="Escolha a pessoa e mostre o código." de={x.de} onfecha={() => some(x)}>{#snippet children()}<div class="lista">{#each convidar as c (c.id)}<button onclick={(e) => (pop = { q: 'link', c, de: origemDe(e) })}><Rosto nome={c.paciente.nome} t={34} /><span class="cresce"><b>{c.paciente.nome}</b><small>{horaDe(c.inicio, sessao.fuso)}</small></span><Icone nome="dir" t={18} /></button>{:else}<p class="apoio vazia">Ninguém terminou a consulta ainda.</p>{/each}</div>{/snippet}</Pop>
    {:else if x.q === 'link'}<PopLink assunto="opiniao" id={x.c.id} nome={x.c.paciente.nome} de={x.de} onfecha={() => some(x)} />
    {:else if x.q === 'trata'}<PopTrata o={x.o} de={x.de} onfecha={() => some(x)} onmudou={tudo} />{/if}
  {/key}
{/if}

<style>
  .titulo {
    min-width: min(360px, 100%);
  }
  h1 + p {
    margin-top: 6px;
    font-size: 14px;
  }
  .grade {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 24px;
    align-items: start;
    transition: opacity 180ms;
  }
  .grade.so {
    grid-template-columns: minmax(0, 720px);
  }
  .indo {
    opacity: 0.55;
  }
  .notas {
    padding: 18px 22px 20px;
  }
  .nps {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: -4px -8px 0;
    padding: 4px 8px;
    border-radius: var(--r);
    font-weight: 600;
    line-height: 1.3;
  }
  .nps:hover {
    background: var(--nevoa);
  }
  .nps small {
    color: var(--link);
  }
  strong {
    font-size: 34px;
    font-weight: 600;
    letter-spacing: -0.04em;
    line-height: 1.1;
  }
  .colunas {
    display: grid;
    grid-template-columns: repeat(11, minmax(0, 1fr));
    align-items: end;
    height: 190px;
    margin: 10px 0 14px;
  }
  .col {
    display: grid;
    justify-items: center;
    align-content: end;
    gap: 6px;
    height: 100%;
    border-radius: var(--r-p);
    cursor: default;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .col:hover {
    background: var(--nevoa);
  }
  .col i {
    width: 24px;
    max-width: 70%;
    border-radius: 6px 6px 3px 3px;
    transform-origin: bottom;
    animation: cresce 620ms var(--curva) calc(var(--i) * 35ms) backwards;
    transition: height 420ms var(--curva);
  }
  @keyframes cresce {
    from {
      transform: scaleY(0);
    }
  }
  i.ruim {
    background: var(--atencao);
  }
  i.meio {
    background: #aeb6b1;
  }
  i.bom {
    background: var(--cor);
  }
  .faixas {
    display: grid;
    grid-template-columns: repeat(3, auto);
    justify-content: space-between;
    gap: 10px;
    padding-top: 14px;
    border-top: 1px solid var(--linha);
    font-size: 13px;
  }
  .faixas li {
    display: flex;
    gap: 8px;
  }
  .faixas i {
    width: 12px;
    height: 12px;
    margin-top: 4px;
    border-radius: 4px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  h2 + * {
    margin-top: 12px;
  }
  .tristes {
    display: grid;
    gap: 10px;
    max-height: 380px;
    overflow: auto;
  }
  .tristes li {
    display: flex;
    align-items: flex-start;
    gap: 14px;
    padding: 14px 16px;
  }
  .tristes b,
  .fala {
    display: block;
  }
  .fala {
    margin: 2px 0 4px;
  }
  .tristes .nota {
    display: grid;
    place-items: center;
    flex: none;
    width: 38px;
    height: 38px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 15px;
  }
  .tristes a {
    color: var(--link);
    font-weight: 600;
  }
  .mural {
    columns: 3 280px;
    column-gap: 14px;
  }
  article {
    margin-bottom: 14px;
    padding: 16px 18px;
    break-inside: avoid;
  }
  article footer {
    margin-top: 12px;
  }
  article b {
    display: block;
  }
  .feito {
    align-items: flex-start;
    margin-top: 12px;
    padding: 8px 12px;
    border-radius: var(--r);
    background: var(--feito-suave);
    color: var(--feito);
    font-size: 13px;
  }
  .mais {
    margin-top: 6px;
  }
  .lista {
    display: grid;
    gap: 2px;
    margin: 0 -10px;
  }
  .lista button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: var(--alvo-g);
    padding: 6px 10px;
    border-radius: var(--r);
    font-weight: 500;
  }
  .lista button:hover,
  .lista [aria-pressed='true'] {
    background: var(--nevoa);
  }
  .vazia {
    padding: 0 10px;
  }
  .como {
    display: grid;
    gap: 12px;
  }
  @media (max-width: 1100px) {
    .grade {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 500px) {
    .notas {
      padding: 16px;
    }
    .faixas {
      grid-template-columns: 1fr;
    }
    .tristes li {
      flex-wrap: wrap;
    }
  }
</style>
