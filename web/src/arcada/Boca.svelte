<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { idadeDe } from '../nucleo/tempo';
  import { lista, primeiro } from '../nucleo/texto';
  import type { FaceDente, Paciente, TipoCaminho } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import PessoaNome from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Logo from '../pecas/Logo.svelte';
  import type { Vista } from './cena';
  import { alta, aplica, bocaDe, conversa, DIZ, faceNome, gravidade, manchete, nomeVisita, nVisitas, preco, queixa, resumo, simples, sinal, TRAT, type Boca } from './dados';
  import Ditado from './Ditado.svelte';
  import { junta, type Achado } from './ditado';
  import type { Arcada } from './estado.svelte';
  import Fileira from './Fileira.svelte';
  import Palco, { type Rotulo } from './Palco.svelte';
  import PopDente from './PopDente.svelte';
  import PopOrcamento from './PopOrcamento.svelte';
  import Tempo from './Tempo.svelte';

  const { a, p, ontroca, folha = false }: { a: Arcada; p: Paciente; ontroca: () => void; /** Dentro da consulta, que já diz de quem é. */ folha?: boolean } = $props();
  const nome = $derived(p.nome_social ?? p.nome);
  let palco = $state<Palco>();
  let raiz: HTMLDivElement;
  let aberto = $state<number | null>(null);
  let dentro = $state(false);
  let preve = $state<TipoCaminho | null>(null);
  let raizes = $state(false);
  let vista = $state<Vista>('aberta');
  let k = $state(0);
  let mostra = $state(false);
  let tocando = $state(false);
  let lidos = $state.raw<Achado[]>([]);
  let brilha = $state.raw(new Set<number>());
  let orc = $state<Origem | null>(null);
  let tb: ReturnType<typeof setTimeout>;
  let tf: ReturnType<typeof setTimeout>[] = [];

  const V = $derived(a.visitas);
  const passo = $derived(Math.min(k, V.length));
  /** A boca que se vê: a de hoje, a de depois de cada visita, a do ditado ou a do caminho espiado. */
  const boca = $derived.by((): Boca => {
    const b = bocaDe(lidos.length ? junta(a.dentes, lidos) : a.dentes);
    if (aberto) {
      if (preve) TRAT[preve].etapas.forEach((_, j) => aplica(b, aberto!, preve!, j));
    } else for (const v of V.slice(0, passo)) for (const x of v.it) aplica(b, x.n, x.k, x.j);
    return b;
  });
  const noPlano = $derived(new Set(passo ? [] : a.plano.map((x) => x.n)));
  const rotulos = $derived.by((): Rotulo[] => {
    if (passo) return V[passo - 1]!.it.map((x) => ({ n: x.n, texto: mostra ? 'pronto' : x.nome.toLowerCase(), tom: 'feito', falta: x.k === 'impl' && !x.j }));
    if (lidos.length) return [...new Set(lidos.map((x) => x.n))].slice(0, 8).map((n) => {
      const dele = lidos.filter((x) => x.n === n);
      return { n, texto: dele.map((x) => `${DIZ[x.e]}${x.f.length ? ` ${lista(x.f.map((f) => faceNome(f, n)))}` : ''}`).join(', '), tom: 'atencao', falta: dele.some((x) => x.e === 'falta') };
    });
    return a.pedem.slice(0, 8).map((n) => {
      const t = a.dentes[n]!;
      const tom = gravidade(t);
      return { n, texto: mostra ? queixa(t).toLowerCase().replace(/^um |^o |^tem uma /, '') : resumo(n, t), tom, falta: Boolean(t.falta) };
    });
  });
  const titulo = $derived(passo ? (passo === V.length ? 'É assim que a boca fica.' : `Depois da ${nomeVisita(passo).toLowerCase()}.`) : manchete(a.pedem.length));
  const frases = $derived(passo ? V[passo - 1]!.it.map((x) => ({ t: conversa(x, a.dentes[x.n]), o: simples(x.n) })) : a.pedem.slice(0, 5).map((n) => ({ t: queixa(a.dentes[n]!), o: simples(n) })));

  function acende(l: number[], ms = 1500): void {
    brilha = new Set(l);
    clearTimeout(tb);
    tb = setTimeout(() => (brilha = new Set()), ms);
  }
  function abre(n: number): void {
    para();
    if (aberto === n) return fecha();
    k = 0;
    preve = null;
    dentro = false;
    aberto = n;
  }
  function fecha(): void {
    if (!aberto) return;
    const n = aberto;
    aberto = null;
    preve = null;
    document.getElementById(`dente-${n}`)?.focus({ preventScroll: true });
  }
  function face(n: number, f: FaceDente): void {
    const t = a.dentes[n] ?? {};
    if (t.falta || !a.podeMarcar) return;
    const fs = { ...t.f };
    if (!fs[f]) fs[f] = 'carie';
    else if (fs[f] === 'carie') fs[f] = 'rest';
    else delete fs[f];
    a.marca(n, { ...t, f: fs });
  }
  function vai(q: number): void {
    aberto = null;
    k = q;
    if (q) acende(V[q - 1]!.it.map((x) => x.n));
    // Implante e canal só aparecem com a gengiva transparente.
    raizes = V.slice(0, q).some((v) => v.it.some((x) => x.k === 'impl' || x.k === 'canal'));
  }
  function para(): void {
    tf.forEach(clearTimeout);
    tf = [];
    tocando = false;
  }
  function filme(): void {
    if (tocando) return para();
    tocando = true;
    vista = 'aberta';
    vai(0);
    palco?.deLado(-V.flatMap((v) => v.it).reduce((s, x) => s + sinal(x.n), 0));
    tf = V.map((_, i) => setTimeout(() => vai(i + 1), 1300 + i * 2100));
    tf.push(setTimeout(() => (tocando = false), 1300 + V.length * 2100));
  }
  /** A tela vira para a pessoa: some o que é da equipe, e o resto do sistema não recebe foco nem toque. */
  async function paraPaciente(sim: boolean): Promise<void> {
    para();
    aberto = null;
    mostra = sim;
    vai(0);
    for (let e: Element | null = raiz; e && e !== document.body; e = e.parentElement) for (const x of e.parentElement?.children ?? []) if (x !== e && x instanceof HTMLElement && !x.querySelector('[role="status"]')) x.inert = sim;
    await tick();
    document.getElementById(sim ? 'sai' : 'mostra')?.focus({ preventScroll: true });
    if (sim && V.length) setTimeout(filme, 500);
  }
  onMount(() => {
    const volta = (): void => a.acorda();
    const some = (): void => void (document.hidden && a.despede());
    addEventListener('online', volta);
    document.addEventListener('visibilitychange', some);
    addEventListener('pagehide', some);
    return () => {
      removeEventListener('online', volta);
      document.removeEventListener('visibilitychange', some);
      removeEventListener('pagehide', some);
      para();
      clearTimeout(tb);
      a.larga();
    };
  });
  const ESTADO = $derived({ salvo: a.podeMarcar ? 'Salvo' : 'Só leitura', salvando: 'Salvando', sem_conexao: 'Sem conexão, guardado aqui', conflito: 'Mudou em outro lugar', recusado: a.recusa || 'Não salvou' }[a.estado]);
</script>

<svelte:window onkeydown={(e) => { if (e.key !== 'Escape' || document.querySelector('dialog[open]')) return; if (aberto) fecha(); else if (mostra) void paraPaciente(false); }} />
<div class={['arcada', { mostra, folha }]} bind:this={raiz}>
  <div class="esq">
    <header class="linha">
      {#if mostra && sessao.clinica}<Logo t={18} />{/if}
      <div class="cresce">
        {#if mostra}<p class="apoio">{passo ? nomeVisita(passo) : 'Como está hoje'}</p>
        {:else if folha}<p class="apoio"><span class={['estado', a.estado]} role="status">{ESTADO}</span></p>
        {:else}<p class="apoio"><b><PessoaNome id={p.id} {nome} /></b>{p.nascimento ? idadeDe(p, sessao.hoje) : ''}<span class={['estado', a.estado]} role="status">{ESTADO}</span></p>{/if}
        {#key titulo}<svelte:element this={folha ? 'h2' : 'h1'} class="manchete surge">{titulo}</svelte:element>{/key}
      </div>
      {#if mostra}<button class="bt" id="sai" onclick={() => paraPaciente(false)}>Voltar</button>
      {:else}
        {#if folha}{:else if pedidos.consulta?.paciente === p.id}{const c = $derived(pedidos.consulta.id)}<button class="bt solto troca" onclick={() => rota.vai(`/atendimento/${c}`)}><Icone nome="esq" />Voltar ao atendimento</button>
        {:else}<button class="bt solto troca" onclick={ontroca}>Outra pessoa</button>{/if}
        <button class="bt" id="mostra" onclick={() => paraPaciente(true)}>Mostrar a {primeiro(nome)}</button>
      {/if}
    </header>
    <Palco bind:this={palco} {boca} {aberto} {dentro} raizes={raizes || (Boolean(preve) && (preve === 'impl' || preve === 'canal'))} {brilha} {rotulos} simples={mostra} {vista} onvista={(v) => { para(); fecha(); vista = v; }} onraizes={() => (raizes = !raizes)} onabre={(n) => !mostra && abre(n)} onface={face} onfecha={fecha}>
      {#if aberto}
        {const n = $derived(aberto)}
        <PopDente {a} {n} {dentro} {preve} ondentro={() => (dentro = !dentro)} onpreve={(q) => { preve = q; if (q) dentro = q === 'canal'; }} onface={(f) => face(n, f)} onespiaface={(f) => palco?.espiaFace(f)} onfecha={fecha} />
      {/if}
    </Palco>
    {#if V.length}<Tempo visitas={V} k={passo} total={a.total} dinheiro={!mostra && a.vePreco && !a.semPreco} {tocando} onmuda={(q) => { para(); vai(q); }} onfilme={filme} />{/if}
    {#if mostra}
      {#key passo}<ul class="frases">{#each frases as f, i (i)}<li class="sobe" style:--i={i}><b>{f.t}</b><span>{alta(f.o)}</span></li>{/each}</ul>{/key}
    {:else}<Fileira {boca} dentes={a.dentes} {aberto} {noPlano} onabre={abre} onespia={(n) => palco?.espiaDente(n)} />{/if}
    <p class="credito">Dentes: <a href="https://lifesciencedb.jp/bp3d/" target="_blank" rel="noreferrer">BodyParts3D</a>, © DBCLS, CC BY-SA 2.1 JP. Sisos, gengiva e canais são ilustração.</p>
  </div>

  {#if !mostra}
    <aside aria-label="Exame e plano">
      {#if a.podeMarcar}<Ditado {a} onle={(l) => { if (l.length && !lidos.length) { fecha(); k = 0; vista = 'mapa'; } lidos = l; if (l.length) acende(l.map((x) => x.n)); }} />{/if}
      {#if !lidos.length}
        {#each a.semCaminho as n, i (n)}
          {const c = $derived(a.caminhos(n)[0])}
          {#if c}
            {const v = $derived(preco({ k: c.k }, a.tabela).total)}
            <article class={['cartao carta sobe', { vivo: i === 0 }]} style:--i={i}>
              <h3 class="linha larga"><span class="corta">{n} espera uma escolha</span><small>{alta(resumo(n, a.dentes[n]).split(',')[0]!)}</small></h3>
              {#if i === 0}<p class="linha porque"><Gota t={20} /><span><b>{TRAT[c.k].nome}{v ? `, ${reais(v)}` : ''}.</b> {c.porque}{c.certeza ? ` Certeza ${c.certeza}.` : ''}</span></p>{/if}
              <div class="linha">
                <button class="bt cresce" onclick={() => abre(n)}>Ver caminhos</button>
                {#if i === 0 && c.certeza === 'alta' && a.podeMarcar}<button class="bt tinta cresce" onclick={() => { a.escolhe(n, c.k); acende([n]); }}>Pôr no plano</button>{/if}
              </div>
            </article>
          {/if}
        {/each}
      {/if}
      <div class="linha larga"><h2>O plano</h2>{#if V.length}<span class="apoio">{nVisitas(V.length)}</span>{/if}</div>
      {#if !a.plano.length}<p class="apoio">Toque num dente que pede cuidado e escolha um caminho. Ele aparece no dente antes de você decidir.</p>{/if}
      {#each V as v, i (i)}
        <button class={['cartao carta visita sobe', { aqui: passo === i + 1, feito: passo > i }]} style:--i={i} aria-pressed={passo === i + 1} onclick={() => { para(); vai(passo === i + 1 ? 0 : i + 1); }}>
          <svg width="20" height="24" viewBox="0 0 20 24" aria-hidden="true"><path d="M10 22C10 22 18.5 15 18.5 9.5a8.5 8.5 0 0 0-17 0C1.5 15 10 22 10 22Z" /></svg>
          <span class="cresce"><span class="linha larga"><b>{nomeVisita(i + 1)}</b>{#if a.vePreco && v.val}<b>{reais(v.val)}</b>{/if}</span>{#each v.it as x (x.n + x.nome)}<small>{x.n}, {x.nome.toLowerCase()}{x.nota ? `. ${x.nota}.` : ''}</small>{/each}</span>
        </button>
      {/each}
      {#each a.plano.filter((x) => x.k === 'espera' || x.fora) as x (x.n)}
        <button class="depois" onclick={() => (x.fora ? a.muda(x.n, { fora: false }) : abre(x.n))}>{x.n}, {x.fora ? `${TRAT[x.k].nome.toLowerCase()}. Ficou para depois, toque para voltar.` : 'esperar e rever na próxima consulta.'}</button>
      {/each}
      <span class="cresce"></span>
      {#if V.length}
        <div class="pe">
          {#if a.orcamento}<p class="linha apoio">{a.orcamento.situacao === 'rascunho' ? 'Já existe um rascunho de orçamento.' : 'O último orçamento já foi enviado.'}</p>{/if}
          {#if a.vePreco}<p class="linha larga"><span class="apoio">Total{a.semPreco ? ', falta preço' : ''}</span><strong>{reais(a.total)}</strong></p>{:else}<p class="miudo">O valor não aparece porque o seu acesso não mostra dinheiro. Quem cuida do orçamento vê.</p>{/if}
          {#if a.podeOrcar}<button class="bt tinta todo" onclick={(e) => { para(); fecha(); orc = origemDe(e); }}>{a.orcamento?.situacao === 'rascunho' ? 'Atualizar o orçamento' : 'Virar orçamento'}</button>{/if}
        </div>
      {/if}
    </aside>
  {/if}
</div>
{#if orc}<PopOrcamento {a} de={orc} onfecha={() => (orc = null)} />{/if}
{#if a.outro}
  {const o = $derived(a.outro)}
  <Pop titulo="A arcada mudou em outro lugar" sub={o.mudada_por ? `${o.mudada_por} salvou enquanto você marcava.` : 'Outra tela salvou enquanto você marcava.'} tipo="centro" largura={480} onfecha={() => a.outro && avisos.ruim('A arcada ainda espera a sua escolha.', () => (a.outro = o), 'Escolher')}>
    {#snippet children(sai)}
      <div class="pilha">
        <ul class="difere" aria-label="O que está diferente">
          {#each a.difere as x (x.n)}<li><b>{x.n}</b><span><small>Aqui</small>{alta(x.aqui)}</span><span><small>Salvo</small>{alta(x.la)}</span>{#if x.choca}<em>As duas mudaram a mesma marca. Juntando, fica a daqui.</em>{/if}</li>{/each}
        </ul>
        <button class="bt tinta todo" data-foco onclick={() => { a.resolve('junta'); sai(); }}>Juntar as duas</button>
        <button class="bt todo" onclick={() => { a.resolve('daqui'); sai(); }}>Ficar só com a minha</button>
        <button class="bt todo" onclick={() => { a.resolve('la'); sai(); }}>Ficar só com a que está salva</button>
        <p class="apoio">A que sair continua guardada nas versões da arcada.</p>
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .arcada {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    min-height: 100dvh;
  }
  .arcada.folha:not(.mostra) {
    min-height: 0;
    margin: -14px -18px;
  }
  .esq {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 12px;
    padding: 22px 28px 16px;
    min-width: 0;
  }
  header {
    flex-wrap: wrap;
    row-gap: 6px;
  }
  .manchete {
    font-size: 23px;
  }
  .estado {
    margin-left: 10px;
    padding-left: 10px;
    border-left: 1px solid var(--linha-forte);
    color: var(--tinta-3);
  }
  .estado.conflito,
  .estado.recusado {
    color: var(--critico);
    font-weight: 600;
  }
  .estado.sem_conexao {
    color: var(--atencao);
    font-weight: 600;
  }
  .difere {
    display: grid;
    gap: 8px;
    max-height: 44vh;
    overflow-y: auto;
  }
  .difere li {
    display: grid;
    grid-template-columns: 34px minmax(0, 1fr) minmax(0, 1fr);
    gap: 2px 12px;
    padding: 10px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  .difere small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .difere em {
    grid-column: 2 / -1;
    color: var(--atencao);
    font-size: 12.5px;
    font-style: normal;
    font-weight: 600;
  }
  .credito {
    font-size: 11.5px;
    color: var(--tinta-3);
  }
  .credito a {
    text-decoration: underline;
  }
  aside {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
    height: 100dvh;
    padding: 22px 20px;
    background: var(--nevoa);
    overflow-y: auto;
  }
  aside > :global(*) {
    flex: none;
  }
  aside > .cresce {
    flex: 1 0 0;
  }
  article {
    display: grid;
    gap: 10px;
    padding: 14px 16px 16px;
  }
  article.vivo {
    border-color: var(--ambar);
  }
  article small {
    flex: none;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  .porque {
    align-items: flex-start;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .porque b {
    color: var(--tinta);
  }
  b {
    font-weight: 600;
  }
  .visita {
    display: flex;
    gap: 12px;
    padding: 14px 16px;
  }
  .visita small {
    display: block;
    margin-top: 2px;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .visita path {
    fill: var(--papel);
    stroke: var(--cor);
    stroke-width: 1.6;
    transition: fill 320ms;
  }
  .visita.feito path {
    fill: var(--cor);
  }
  .visita.aqui {
    border-color: var(--cor);
    background: var(--suave);
  }
  .depois {
    min-height: var(--alvo);
    padding: 6px 4px;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .depois:hover {
    color: var(--tinta);
    text-decoration: underline;
  }
  .pe {
    position: sticky;
    bottom: -22px;
    display: grid;
    gap: 10px;
    margin: 0 -20px -22px;
    padding: 12px 20px 22px;
    background: linear-gradient(transparent, var(--nevoa) 12px);
  }
  .pe strong {
    font-size: 22px;
    letter-spacing: -0.03em;
  }
  .mostra {
    position: fixed;
    inset: 0;
    z-index: 20;
    grid-template-columns: minmax(0, 1fr);
    background: var(--papel);
    overflow-y: auto;
    animation: surge 280ms;
  }
  .mostra .manchete {
    font-size: clamp(26px, 4vw, 40px);
  }
  .frases {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 12px;
  }
  .frases li {
    min-width: 220px;
    padding: 14px 20px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .frases b {
    display: block;
    font-size: 15px;
  }
  .frases span {
    color: var(--tinta-2);
    font-size: 14px;
  }
  @media (max-width: 1180px) {
    .arcada {
      grid-template-columns: minmax(0, 1fr);
      min-height: 0;
    }
    aside {
      position: static;
      height: auto;
      padding-bottom: 24px;
    }
  }
  @media (max-width: 760px) {
    .esq {
      padding: 14px 16px;
    }
    .manchete {
      font-size: 19px;
    }
    header .cresce {
      flex-basis: 100%;
    }
    .troca {
      padding-inline: 0;
    }
  }
</style>
