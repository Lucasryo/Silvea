<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { busca, le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Compromisso } from '../nucleo/tipos';
  import Espia from '../pecas/Espia.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import PopLink from '../pecas/PopLink.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { dizPeriodo, noPeriodo, grupos, mancheteDaOpiniao, periodo } from './leitura';
  import Equipe from './Equipe.svelte';
  import Partes from './Partes.svelte';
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
  /** Nota sozinha já está no desenho: a lista começa por quem escreveu. */
  let quais = $state<'fala' | 'todas'>('fala');
  let texto = $state('');
  let nota = $state<number | null>(null);
  const itens = $derived([...(d?.itens ?? []), ...mais]);
  const falas = $derived.by(() => {
    const t = semAcento(texto).split(/\s+/).filter(Boolean);
    return itens.filter((o) => (nota !== null ? o.nota === nota : quais === 'todas' || o.texto) && t.every((x) => semAcento(`${o.texto ?? ''} ${o.paciente ?? ''} ${o.profissional}`).includes(x)));
  });
  const quando = (q: string): string => alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje));
  const convidar = $derived(agenda.doDia(sessao.hoje).filter((c) => c.situacao === 'finalizado'));
  const convida = $derived(sessao.pode('EditarAgenda') || sessao.pode('MovimentarFila'));
  type Aberto = { q: 'quando' | 'convite' | 'como'; de: Origem } | { q: 'trata'; o: Opiniao; de: Origem } | { q: 'link'; c: Compromisso; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (x: Aberto): void => void (pop === x && (pop = null));
</script>

<Faixa>
  <Partes />
  <span class="cresce"></span>
  {#if ve}<Equipe {quem} onmuda={(k) => { quem = k; tudo(); }} />{/if}
  <button class="bt" aria-label="Período: {dizPeriodo(p, sessao.hoje)}. Mudar" onclick={(e) => (pop = { q: 'quando', de: origemDe(e) })}>{alta(dizPeriodo(p, sessao.hoje))}<Icone nome="baixo" /></button>
  {#if convida}<button class="bt tinta" onclick={(e) => (pop = { q: 'convite', de: origemDe(e) })}>Pedir opinião</button>{/if}
</Faixa>

<div class="pagina">
{#if d?.respostas}
  <div class={['grade', { indo: f.indo, so: d.so_a_nota }]}>
    <section class="bandeja" aria-label="As notas">
      <header><h2 class="cresce">{mancheteDaOpiniao(d.notas)}</h2><span>{plural(d.respostas, 'resposta', 'respostas')}</span></header>
      <div class="miolo notas">
        <button class="nps" onclick={(e) => (pop = { q: 'como', de: origemDe(e) })}><strong>{d.nps}</strong><span>Quanto recomendaria a clínica?<small>De menos 100 a 100. Como contamos</small></span></button>
        <div class="colunas">
          {#each d.notas as n, i (i)}
            <Espia largura={220}>
              <button type="button" class="col" disabled={d.so_a_nota || !n} aria-pressed={nota === i} aria-label="Nota {i}: {plural(n, 'pessoa', 'pessoas')}{d.so_a_nota ? '' : '. Ver só elas'}" onclick={() => (nota = nota === i ? null : i)}><i class={faixa(i)} style:height="{n ? Math.max(5, (n / maior) * 104) : 2}px" style:--i={i}></i><span>{i}</span></button>
              {#snippet cartao()}<h3>Nota {i}</h3><p class="apoio">{plural(n, 'pessoa', 'pessoas')}, {Math.round((n / d.respostas) * 100)}% das respostas</p>{/snippet}
            </Espia>
          {/each}
        </div>
        <ul class="faixas">{#each FAIXAS as x, i (x.k)}<li><i class={x.k} aria-hidden="true"></i><span><b>{g[i]} {x.t.toLowerCase()}</b><small>{x.d}</small></span></li>{/each}</ul>
      </div>
    </section>

    {#if !d.so_a_nota}
      <section class="bandeja" aria-label="Ligar para">
        <header><h2 class="cresce">{tristes.dado?.itens.length ? 'Ligue para eles' : 'Ninguém esperando uma ligação'}</h2>{#if tristes.dado?.itens.length}<span>{tristes.dado.itens.length}{tristes.dado.cursor ? ' ou mais' : ''}</span>{/if}</header>
        {#if tristes.dado?.itens.length}
          <ul class="miolo tristes">{#each tristes.dado.itens as o (o.id)}
            <li><b class="nota">{o.nota}</b><span class="cresce"><b>{o.paciente ?? pal.Dono}</b>{#if o.texto}<span class="fala">{o.texto}</span>{/if}<small>{quando(o.quando)}, com {o.profissional}{#if o.telefone}. <a href="tel:{o.telefone.replace(/\D/g, '')}">{o.telefone}</a>{/if}</small></span><button class="bt" onclick={(e) => (pop = { q: 'trata', o, de: origemDe(e) })}>Já falei</button></li>
          {/each}</ul>
        {:else}<p class="miolo apoio">Nota até 6 aparece aqui na hora e vira uma tarefa da gerência.</p>{/if}
      </section>
    {/if}
  </div>

  {#if !d.so_a_nota}
    <section class="bandeja respostas" aria-label="As respostas">
      <div class="controle">
        {#if nota !== null}<button class="bt ligado" onclick={() => (nota = null)}>Nota {nota}<Icone nome="x" /></button>
        {:else}<Segmento nome="Quais respostas" opcoes={[{ v: 'fala', t: 'Quem escreveu' }, { v: 'todas', t: 'Todas' }]} valor={quais} onmuda={(v) => (quais = v)} />{/if}
        <span class="cresce"></span><Acha nome="Procurar nas respostas" dica="{pal.Um} ou palavra" bind:valor={texto} />
      </div>
      <ul class="miolo falas">
        {#each falas as o (o.id)}
          <li><b class={['nota', faixa(o.nota)]}><span class="so-leitor">Nota{' '}</span>{o.nota}</b><b class="quem">{o.paciente ?? pal.Dono}</b><span class="diz">{#if o.texto}<span class="fala">{o.texto}</span>{:else}<span class="nada">Só a nota</span>{/if}{#if o.tratamento}<span class="feito">{o.tratamento}{o.tratada_por ? ` ${o.tratada_por}.` : ''}</span>{/if}</span><small>{quando(o.quando)}, com {o.profissional}</small></li>
        {:else}<li class="vazia apoio">{texto || nota !== null ? 'Nenhuma resposta assim entre as que já vieram.' : 'Ninguém escreveu, só deram a nota.'}</li>{/each}
      </ul>
      {#if cursor}<div class="pe"><button class="bt" onclick={segue}>Ver mais antigas</button></div>{/if}
    </section>
  {/if}
{:else if d}<Vazio titulo="Ninguém respondeu {noPeriodo(p, sessao.hoje)}" texto="Ao fim da {pal.ato}, mostre o código para o {pal.dono}. Ele responde no próprio celular, em meio minuto." />
{:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={tudo}>Tentar de novo</button></Vazio>
{:else}<Osso n={8} />{/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'quando'}<PopPeriodo {p} de={x.de} onescolhe={(n) => { p = n; tudo(); }} onfecha={() => some(x)} />
    {:else if x.q === 'como'}
      <Pop capa="grafico" titulo="Como contamos a recomendação" de={x.de} onfecha={() => some(x)}>{#snippet children()}<div class="como"><p>A pergunta é uma só: de 0 a 10, quanto você recomendaria a clínica?</p><p><b>Quem deu 9 ou 10</b> recomenda. <b>Quem deu até 6</b> saiu insatisfeito. Quem deu 7 ou 8 não entra na conta.</p><p>O número é quantos em cada cem recomendam, menos quantos saíram insatisfeitos. Vai de menos 100 a 100.</p><p class="apoio">Cada visita responde uma vez, e cada {pal.dono} recebe no máximo um convite por mês.</p></div>{/snippet}</Pop>
    {:else if x.q === 'convite'}
      <Pop titulo="Quem saiu da {pal.ato} hoje" sub="Escolha a pessoa e mostre o código." de={x.de} onfecha={() => some(x)}>{#snippet children()}<div class="lista">{#each convidar as c (c.id)}<button onclick={(e) => (pop = { q: 'link', c, de: origemDe(e) })}><Rosto nome={c.paciente.nome} t={34} /><span class="cresce"><b>{c.paciente.nome}</b><small>{horaDe(c.inicio, sessao.fuso)}</small></span></button>{:else}<p class="apoio vazia">Ninguém terminou a {pal.ato} ainda.</p>{/each}</div>{/snippet}</Pop>
    {:else if x.q === 'link'}<PopLink assunto="opiniao" id={x.c.id} paciente={x.c.paciente.id} nome={x.c.paciente.nome} de={x.de} onfecha={() => some(x)} />
    {:else if x.q === 'trata'}<PopTrata o={x.o} de={x.de} onfecha={() => some(x)} onmudou={tudo} />{/if}
  {/key}
{/if}

<style>
  .grade {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 16px;
    transition: opacity 180ms;
  }
  .grade.so {
    grid-template-columns: minmax(0, 720px);
  }
  .indo {
    opacity: 0.55;
  }
  h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .nps {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    margin: -6px -8px 0;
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
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.04em;
    line-height: 1.1;
  }
  .colunas {
    display: grid;
    grid-template-columns: repeat(11, minmax(0, 1fr));
    align-items: end;
    height: 138px;
    margin: 6px 0 12px;
  }
  .col {
    display: grid;
    justify-items: center;
    align-content: end;
    gap: 5px;
    height: 100%;
    border-radius: var(--r-p);
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .col:disabled {
    cursor: default;
  }
  .col:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .col[aria-pressed='true'] {
    background: var(--suave);
    color: var(--link);
    font-weight: 600;
  }
  .col i {
    width: 24px;
    max-width: 70%;
    border-radius: 5px 5px 2px 2px;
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
    background: var(--fio-2, #b0b1b4);
  }
  i.bom {
    background: var(--cor);
  }
  .faixas {
    display: grid;
    grid-template-columns: repeat(3, auto);
    justify-content: space-between;
    gap: 10px;
    padding-top: 12px;
    border-top: 1px solid var(--linha);
    font-size: 13px;
  }
  .faixas li {
    display: flex;
    gap: 8px;
  }
  .faixas i {
    width: 10px;
    height: 10px;
    margin-top: 5px;
    border-radius: 3px;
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
  .bandeja > .miolo:is(ul) {
    padding: 0;
  }
  ul.miolo > li + li {
    border-top: 1px solid var(--linha);
  }
  .tristes {
    max-height: 268px;
    overflow: auto;
  }
  .tristes li {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 10px 12px;
  }
  .tristes b,
  .fala {
    display: block;
  }
  .nota {
    display: grid;
    place-items: center;
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: var(--r-p);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .tristes .nota {
    display: grid;
  }
  .nota.meio {
    background: var(--bandeja);
    color: var(--tinta-2);
  }
  .nota.bom {
    background: var(--suave);
    color: var(--link);
  }
  .tristes a {
    color: var(--link);
    font-weight: 600;
  }
  .respostas {
    margin-top: 16px;
  }
  .controle {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 5px 0;
  }
  .ligado {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .falas li {
    display: grid;
    grid-template-columns: 30px 180px minmax(0, 1fr) auto;
    align-items: baseline;
    gap: 2px 14px;
    padding: 9px 14px 9px 12px;
  }
  .falas .vazia {
    display: block;
    padding: 18px 14px;
  }
  .falas small {
    text-align: right;
  }
  .nada {
    color: var(--tinta-3);
  }
  .feito {
    display: flex;
    align-items: baseline;
    gap: 6px;
    margin-top: 2px;
    color: var(--feito);
    font-size: 13px;
  }
  .feito :global(svg) {
    flex: none;
    transform: translateY(2px);
  }
  .pe {
    padding: 5px 0 0;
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
  .lista button:hover {
    background: var(--nevoa);
  }
  p.vazia {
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
  @media (max-width: 860px) {
    .falas li {
      grid-template-columns: 30px minmax(0, 1fr);
      gap: 0 12px;
    }
    .falas li > :nth-child(n + 3) {
      grid-column: 2;
      text-align: left;
    }
  }
  /* Onze notas lado a lado no celular mais estreito: a fileira usa a margem para o dedo caber. */
  @media (max-width: 360px) {
    .colunas {
      margin-inline: -14px;
    }
  }
  @media (max-width: 500px) {
    .faixas {
      grid-template-columns: 1fr;
    }
    .tristes li {
      flex-wrap: wrap;
    }
  }
</style>
