<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { nomeDa, PARTES } from '../atendimento/evolucao';
  import { ehErro, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import type { Id } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { apagaConversa } from './gravador.svelte';
  import type { Ajuda } from './ajuda';
  import { anota, pergunta } from './pede.svelte';
  import { aplica, deInicio, dizAlertas, relogio, semTitulos } from './rascunho';
  import type { Pedido, Rascunho } from './tipos';

  /** De um lado o que foi dito, do outro o rascunho. Tocar numa linha puxa um fio até as frases de onde ela veio. */
  interface Props { atendimento: Id; texto: string; gravacao?: Id | undefined; de?: Origem | undefined; onfecha: () => void; onaplica: (t: string) => void; /** O que o prontuário passa a dizer da ajuda. */ onajuda: (a: Ajuda) => void; onapaga: () => void }
  const { atendimento, texto, gravacao, de, onfecha, onaplica, onajuda, onapaga }: Props = $props();
  let p = $state.raw<(Pedido<Rascunho> & { resultado: Rascunho }) | null>(null);
  let r = $state.raw<Rascunho | null>(null);
  let vale = $state<boolean[]>([]);
  let textos = $state<string[]>([]);
  let vez = $state<number | null>(null);
  let muda = $state<number | null>(null);
  let erro = $state('');
  let semFala = $state(false);
  let pondo = $state(false);
  let naoPos = $state('');
  let quadro = $state<HTMLElement>();
  let ditos = $state<HTMLElement>();
  let fios = $state.raw<string[]>([]);
  const corta = new AbortController();
  // svelte-ignore state_referenced_locally
  const linhas = gravacao ? [] : semTitulos(texto).split('\n').filter((l) => l.trim());

  async function pedeDeNovo(): Promise<void> {
    erro = '';
    try {
      p = await pergunta<Rascunho>(`/atendimentos/${atendimento}/organizar`, gravacao ? { gravacao_id: gravacao } : { texto: semTitulos(texto) }, corta.signal);
      // O que foi dito de passagem entra no fim, desmarcado: quem atende decide se importa.
      const x = p.resultado;
      r = { ...x, itens: [...x.itens, ...x.lembretes.map((l) => ({ parte: 'queixa' as const, ...l, alertas: [] }))] };
      vale = deInicio(r).map((v, i) => v && i < x.itens.length);
      textos = r.itens.map((i) => i.texto);
      vez = r.itens.length && innerWidth > 760 ? 0 : null;
    } catch (e) {
      if (corta.signal.aborted) return;
      semFala = ehErro(e, 'falta_texto');
      erro = semFala && gravacao ? 'Não ouvi nenhuma fala nesta conversa.' : recado(e);
    }
  }
  onMount(() => {
    void pedeDeNovo();
    return () => corta.abort();
  });
  const n = $derived(vale.filter(Boolean).length);
  const doItem = $derived(vez === null ? [] : (r?.itens[vez]?.fontes ?? []));
  const grupos = $derived.by(() => {
    if (!r || !p) return [];
    const deles = r.itens.map((x, i) => ({ x, i }));
    const fim = p.resultado.itens.length;
    return [...PARTES.map((q) => ({ nome: q.nome, itens: deles.filter((y) => y.i < fim && y.x.parte === q.k) })), { nome: 'Dito de passagem', itens: deles.filter((y) => y.i >= fim) }].filter((g) => g.itens.length);
  });

  function desenha(): void {
    if (!quadro || !ditos || vez === null) return void (fios = []);
    const g = quadro.getBoundingClientRect();
    const l = ditos.getBoundingClientRect();
    const a = quadro.querySelector(`[data-item="${vez}"]`)?.getBoundingClientRect();
    if (!a || !l.width) return void (fios = []);
    const y2 = Math.max(g.top + 8, Math.min(g.bottom - 8, a.top + 22)) - g.y;
    fios = doItem.flatMap((f) => {
      const b = ditos!.querySelector(`[data-frase="${f}"]`)?.getBoundingClientRect();
      if (!b || b.bottom < l.top + 6 || b.top > l.bottom - 6) return [];
      const [x1, y1, x2] = [b.right - g.x, (b.top + b.bottom) / 2 - g.y, a.left - g.x];
      return [`M${x1} ${y1}C${(x1 + x2) / 2} ${y1} ${(x1 + x2) / 2} ${y2} ${x2} ${y2}`];
    });
  }
  async function mostra(i: number): Promise<void> {
    vez = i;
    await tick();
    const f = ditos?.querySelector<HTMLElement>(`[data-frase="${doItem[0]}"]`);
    if (f && ditos) ditos.scrollTo({ top: f.offsetTop - ditos.clientHeight / 3 });
    desenha();
  }
  $effect(() => {
    void [vez, r, muda, vale.length];
    void tick().then(desenha);
  });
  function troca(i: number): void {
    vale[i] = !vale[i];
    void mostra(i);
  }
  /** Tirar o texto não espera a rede. A marca espera, e se ela não sair a pessoa fica sabendo. */
  async function tira(id: string): Promise<void> {
    try {
      onajuda(await anota(id, 0));
    } catch (e) {
      if (ehErro(e, 'encerrado')) return void avisos.ruim('O atendimento já foi encerrado, e nada mudou nele.');
      avisos.ruim(`O texto saiu, mas o prontuário ainda diz que a IA ajudou. ${recado(e)}`, () => void tira(id));
    }
  }
  /** Primeiro o prontuário guarda que a IA ajudou, depois o texto entra: nunca um sem o outro. */
  async function poe(fecha: () => void): Promise<void> {
    if (!r || !p || pondo) return;
    const [antes, id, quantas] = [texto, p.id, Math.min(n, p.total)];
    pondo = true;
    naoPos = '';
    try {
      onajuda(await anota(id, quantas));
    } catch (e) {
      naoPos = `Nada entrou na folha. ${recado(e)}`;
      return;
    } finally {
      pondo = false;
    }
    onaplica(aplica(texto, r, vale, textos));
    fecha();
    avisos.mostra(n === 1 ? 'Uma linha entrou na folha' : `${n} linhas entraram na folha`, () => {
      onaplica(antes);
      void tira(id);
    });
  }
  async function apaga(fecha: () => void): Promise<void> {
    try {
      await apagaConversa(gravacao!);
      onapaga();
      fecha();
      avisos.mostra('A conversa foi apagada');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

<svelte:window onresize={desenha} />
<Pop titulo={gravacao ? 'Do que foi dito para a folha' : 'Suas anotações, organizadas'} sub={r ? 'Toque numa linha para ver de onde ela veio. Só entra o que estiver marcado.' : ''} {de} tipo="centro" largura={r ? 980 : 560} {onfecha} {...(r && { pe })}>
  {#snippet children(fecha)}
    {#if erro}
      <div class="pilha vazio">
        <p role="alert">{erro}</p>
        <div class="linha">{#if semFala}<button class="bt tinta" data-foco onclick={fecha}>Fechar</button>{:else}<button class="bt tinta" data-foco onclick={() => void pedeDeNovo()}>Tentar de novo</button>{/if}{#if gravacao}<button class="bt" onclick={() => void apaga(fecha)}>Apagar a conversa</button>{/if}</div>
      </div>
    {:else if !r}
      <div class="lendo" role="status">
        <p class="linha"><Gota t={26} />Lendo e separando</p>
        <ul aria-hidden="true">{#each linhas.length ? linhas.slice(0, 6) : ['', '', '', ''] as l, i (i)}<li style:--i={i} style:--w="{88 - ((i * 23) % 40)}%" class={{ osso: !l }}>{l}</li>{/each}</ul>
        <p class="miudo">Nome, documento e contato não saem daqui.</p>
      </div>
    {:else}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="quadro" bind:this={quadro} onscrollcapture={desenha}>
        <section class="ditos" aria-label="O que foi dito">
          <h3>{gravacao ? 'O que foi dito' : 'O que você escreveu'}</h3>
          <ol bind:this={ditos}>
            {#each r.frases as f, i (i)}
              <li data-frase={i} class={{ acesa: doItem.includes(i), dele: r.do_profissional.includes(i) && f.de !== null }}>{#if f.de !== null}<small>{relogio(f.de)}{r.do_profissional.includes(i) ? ', você' : ''}</small>{/if}{f.texto}</li>
            {/each}
          </ol>
        </section>
        <section class="linhas" aria-label="O rascunho">
          {#each grupos as g (g.nome)}
            <h3>{g.nome}{#if g.nome === 'Dito de passagem'}<small>Marque se importa. Vai para {nomeDa('queixa')}.</small>{/if}</h3>
            {#each g.itens as { x, i } (i)}
              <div class={['item sobe', { vez: vez === i, fora: !vale[i] }]} data-item={i} style:--i={i}>
                <button class="marca" role="checkbox" aria-checked={vale[i]} aria-label="Pôr na folha: {textos[i]}" data-foco={i === 0 || undefined} onclick={() => troca(i)}><span>{#if vale[i]}<Icone nome="certo" />{/if}</span></button>
                <div class="cresce">
                  {#if muda === i}<!-- svelte-ignore a11y_autofocus --><textarea class="entrada" rows="2" autofocus aria-label="Ajustar a linha" bind:value={textos[i]} onblur={() => (muda = null)} onkeydown={(e) => e.key === 'Enter' && !e.shiftKey && (e.preventDefault(), (muda = null))}></textarea>
                  {:else}<button class="texto" onclick={() => void mostra(i)}>{textos[i]}</button>{/if}
                  {#if textos[i] === x.texto}{#each dizAlertas(x.alertas) as a (a)}<p class="alerta">{a}</p>{/each}{/if}
                  {#if vez === i}<ul class="fonte">{#each x.fontes as k (k)}<li>{r.frases[k]?.texto}</li>{/each}</ul>{/if}
                </div>
                <button class="lapis" aria-label="Ajustar" title="Ajustar" onclick={() => { muda = i; vez = i; vale[i] = true; }}><Icone nome="lapis" /></button>
              </div>
            {/each}
          {:else}<p class="apoio">Não achei nada de saúde para separar.</p>{/each}
          {#if r.sem_resposta.length}
            <h3>Ficou sem resposta</h3>
            {#each r.sem_resposta as s, i (i)}<p class="pende">{s.texto}</p>{/each}
          {/if}
        </section>
        <svg class="fios" aria-hidden="true">{#each fios as d, i (`${vez}-${i}`)}<path {d} pathLength="1" />{/each}</svg>
      </div>
    {/if}
  {/snippet}
</Pop>
{#snippet pe(fecha: () => void)}
      <div class="linha larga quebra pe-pop">
        {#if naoPos}<span class="erro cresce" role="alert">{naoPos}</span>{:else}<span class="miudo cresce">Foi para a IA: {p?.saiu.join(', ')}. Você confere e assina, e a ajuda fica escrita no prontuário.</span>{/if}
        {#if gravacao}<button class="bt solto" onclick={() => void apaga(fecha)}>Apagar a conversa</button>{/if}
        <button class="bt tinta" disabled={!n || pondo} onclick={() => void poe(fecha)}>{pondo ? 'Pondo na folha' : n === 1 ? 'Pôr 1 linha na folha' : `Pôr ${n || ''} linhas na folha`}</button>
      </div>
{/snippet}

<style>
  .vazio {
    padding: 12px 0 20px;
    font-size: 15px;
  }
  .lendo {
    display: grid;
    gap: 16px;
    padding: 4px 0 16px;
  }
  .lendo ul {
    display: grid;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--tinta-2);
  }
  .lendo li {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    animation: le 2.4s calc(var(--i) * 260ms) infinite;
  }
  .lendo .osso {
    width: var(--w);
    height: 12px;
    margin: 5px 0;
    border-radius: 6px;
    background: var(--linha);
  }
  @keyframes le {
    0%,
    45%,
    100% {
      opacity: 0.45;
    }
    18% {
      opacity: 1;
      color: var(--tinta);
    }
  }
  .quadro {
    position: relative;
    display: flex;
    gap: 64px;
    min-height: 260px;
    max-height: min(580px, calc(100dvh - 260px));
  }
  section {
    flex: 5;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .linhas {
    flex: 6;
    overflow: auto;
    margin-right: -12px;
    padding: 0 12px 16px 2px;
  }
  h3 {
    margin: 18px 0 4px;
    font-size: 13px;
    font-weight: 600;
    color: var(--link);
  }
  h3:first-child {
    margin-top: 0;
  }
  h3 small {
    margin-left: 8px;
    font-weight: 400;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  ol {
    position: relative;
    overflow: auto;
    display: grid;
    gap: 3px;
    align-content: start;
    margin: 4px 0 0;
    padding: 0 0 16px;
    list-style: none;
  }
  .ditos li {
    padding: 8px 14px;
    border-radius: var(--r);
    font-size: 14px;
    line-height: 1.45;
    color: var(--tinta-2);
    transition: background 180ms, color 180ms;
  }
  .ditos .acesa {
    background: var(--atencao-suave);
    color: var(--tinta);
  }
  .ditos small {
    display: block;
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
    color: var(--tinta-3);
  }
  .dele {
    margin-left: 22px;
  }
  .item {
    display: flex;
    align-items: flex-start;
    border-radius: var(--r);
    transition: background 180ms;
  }
  .item:hover,
  .item.vez {
    background: var(--nevoa);
  }
  .marca {
    flex: none;
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
  }
  .marca span {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border: 1.5px solid var(--linha-forte);
    border-radius: 7px;
    transition: background 180ms, border-color 180ms;
  }
  .marca[aria-checked='true'] span {
    border-color: var(--tinta);
    background: var(--tinta);
    color: var(--papel);
  }
  .cresce {
    min-width: 0;
  }
  .texto {
    width: 100%;
    min-height: var(--alvo);
    padding: 10px 0;
    text-align: left;
    font-size: 14px;
    line-height: 1.5;
  }
  .fora .texto {
    color: var(--tinta-2);
  }
  textarea {
    margin: 4px 0;
  }
  .alerta {
    display: flex;
    gap: 7px;
    align-items: center;
    margin: -4px 0 10px;
    font-size: 13px;
    color: var(--atencao);
  }
  .lapis {
    flex: none;
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    color: var(--tinta-3);
  }
  .fonte {
    display: none;
  }
  .pende {
    display: flex;
    gap: 9px;
    align-items: center;
    padding: 7px 0;
    font-size: 14px;
  }
  .fios {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
    fill: none;
    stroke: var(--ambar);
    stroke-width: 2;
  }
  .fios path {
    stroke-dasharray: 1;
    animation: corre 320ms var(--curva);
  }
  @keyframes corre {
    from {
      stroke-dashoffset: 1;
    }
  }
  .pe-pop > .cresce {
    min-width: min(230px, 100%);
  }
  .pe-pop {
    width: 100%;
    gap: 8px 12px;
  }
  @media (max-width: 760px) {
    .quadro {
      display: block;
      height: auto;
    }
    .ditos,
    .fios {
      display: none;
    }
    .linhas {
      overflow: visible;
      margin: 0;
      padding: 0 0 8px;
    }
    .fonte {
      display: grid;
      gap: 4px;
      margin: 0 0 12px;
      padding: 8px 12px;
      border-left: 3px solid var(--ambar);
      list-style: none;
      font-size: 13px;
      color: var(--tinta-2);
    }
  }
</style>
