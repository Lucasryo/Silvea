<script lang="ts">
  import { noAparelho } from '../../nucleo/caixa';
  import { onMount, tick, untrack } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  import { fly } from 'svelte/transition';
  import { recado } from '../../nucleo/api';
  import { festa } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { idadeDe, partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Faixa from '../../pecas/novas/Faixa.svelte';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { fichasDaClinica } from '../ficha/lista';
  import Preenche from '../ficha/Preenche.svelte';
  import { diferenca, escreve } from '../numero';
  import { faltaOuFaz } from '../tempo';
  import type { Avaliacao, Ficha } from '../tipos';
  import { encurta, fila } from './regra';
  import type { GrupoAberto, Pessoa } from './tipos';

  /** Uma pessoa atrás da outra, com a balança do lado: guardou, a próxima já está com o cursor no peso. */
  const { g, so, onmediu, onfim, onplano }: { g: GrupoAberto; so: Id[] | null; onmediu: (p: Pessoa) => void; onfim: () => void; onplano: () => void } = $props();
  // svelte-ignore state_referenced_locally
  const chave = `silvea.medidas.${g.id}`;
  let campos = $state<string[]>(((): string[] => { try { return JSON.parse(noAparelho.le(chave) ?? '[]') as string[]; } catch { return []; } })());
  let ficha = $state.raw<Ficha | null>(null);
  let erro = $state('');
  let depois = $state<Id[]>([]);
  let escolha = $state<Id | null>(null);
  /** O peso de antes de cada medida de hoje: é a diferença que a pessoa quer saber na hora. */
  let antes = $state<Record<Id, number | null>>({});
  let quais = $state.raw<Origem | null>(null);
  let palco = $state<HTMLElement>();
  fichasDaClinica().then((l) => { ficha = l.find((f) => f.id === 'antropometria') ?? null; if (!ficha) erro = 'A ficha de medidas não está ligada nesta clínica. Quem liga é a gerência, em Recursos.'; }, (e: unknown) => (erro = recado(e)));

  const gente = $derived(so ? g.pessoas.filter((p) => so.includes(p.paciente.id)) : g.pessoas);
  // Quem tocou em "medir de novo" quer medir hoje outra vez: aí a pessoa entra mesmo já medida.
  const f = $derived(fila(gente, sessao.hoje, sessao.fuso, depois));
  const vez = $derived(gente.find((p) => p.paciente.id === escolha) ?? f.faltam[0] ?? null);
  /** Só o nome: alguém mexer no grupo em outro aparelho não tira o cursor de quem está digitando. */
  const quem = $derived(vez?.paciente.id);
  const curta = $derived(ficha && encurta(ficha, campos));
  onMount(() => {
    if (so?.length === 1) escolha = so[0]!;
  });
  /** O cursor vai para a primeira medida de quem acabou de chegar. */
  $effect(() => {
    void [quem, curta];
    if (!palco || untrack(() => quais)) return;
    void tick().then(mira);
  });
  const mira = (): void => palco?.querySelector<HTMLElement>('[data-foco]')?.focus({ preventScroll: true });
  function guardou(p: Pessoa, a: Avaliacao): void {
    const peso = typeof a.valores['peso'] === 'number' ? a.valores['peso'] : null;
    antes[p.paciente.id] ??= p.ultima_avaliacao?.peso ?? null;
    escolha = null;
    depois = depois.filter((x) => x !== p.paciente.id);
    onmediu({ ...p, ultima_avaliacao: { quando: a.quando, peso } });
    if (f.faltam.length === 0 && gente.length > 1) festa.mostra('Todo mundo medido', `${gente.length} pessoas hoje, em ${g.nome}.`);
    scrollTo({ top: 0, behavior: prefersReducedMotion.current ? 'auto' : 'smooth' });
  }
  function pula(p: Pessoa): void {
    escolha = null;
    depois = [...depois.filter((x) => x !== p.paciente.id), p.paciente.id];
  }
  function mede(c: string): void {
    const todos = ficha!.partes.flatMap((p) => p.campos.map((x) => x.id));
    const tem = campos.length ? campos : todos;
    const l = tem.includes(c) ? tem.filter((x) => x !== c) : [...tem, c];
    if (!l.length) return;
    campos = l.length === todos.length ? [] : l;
    noAparelho.poe(chave, JSON.stringify(campos));
  }
  const vale = (c: string): boolean => !campos.length || campos.includes(c);
  const dif = (p: Pessoa): string => { const [a, b] = [antes[p.paciente.id], p.ultima_avaliacao?.peso]; return typeof a === 'number' && typeof b === 'number' ? diferenca(b, a) || 'igual' : ''; };
  const dizMede = $derived(campos.length && ficha ? ficha.partes.flatMap((p) => p.campos).filter((c) => campos.includes(c.id)).map((c) => c.nome.toLowerCase()).join(', ') : 'todas as medidas');
</script>

<Faixa>
  <button class="bt solto volta" onclick={onfim}><Icone nome="esq" />{g.nome}</button>
  <span class="cresce"></span>
  {#if ficha}<button class="bt" onclick={(e) => (quais = origemDe(e))}>O que medir hoje</button>{/if}
</Faixa>
<div class="pagina">
  <h1 class="so-leitor">Dia de avaliação, {g.nome}</h1>
  <div class="dia">
    <aside class="bandeja" aria-label="A fila de hoje">
      <header role="status"><span class="cresce">{f.faltam.length ? (f.faltam.length === 1 ? 'Falta 1' : `Faltam ${f.faltam.length}`) : 'Ninguém na fila'}</span>{f.feitas.length} de {gente.length}</header>
      <div class="barra" aria-hidden="true"><i style:transform="scaleX({gente.length ? f.feitas.length / gente.length : 0})"></i></div>
      <ol class="miolo">
        {#each [...f.faltam, ...f.feitas] as p (p.paciente.id)}
          {const feita = $derived(f.feitas.includes(p))}
          <li><button aria-current={p === vez ? 'step' : undefined} class={{ feita }} onclick={() => (escolha = p.paciente.id)}><span class="cresce">{p.paciente.nome}</span><small>{#if feita}{p.ultima_avaliacao!.peso === null ? 'medida' : `${escreve(p.ultima_avaliacao!.peso, 1)} kg`}{#if dif(p)}<em>{dif(p)}</em>{/if}{:else if depois.includes(p.paciente.id)}ficou para depois{:else if !p.ultima_avaliacao}primeira vez{:else}{faltaOuFaz(partes(p.ultima_avaliacao.quando, sessao.fuso).dia, sessao.hoje)}{/if}</small></button></li>
        {/each}
      </ol>
    </aside>
    <section bind:this={palco}>
      {#if erro}<p class="erro" role="alert">{erro}</p>
      {:else if !curta}<Osso n={7} alto={38} />
      {:else if vez}
        {#key vez.paciente.id}
          <div in:fly={{ x: 36, duration: prefersReducedMotion.current ? 0 : 320 }}>
            <header class="quem">
              <div class="cresce"><h2>{vez.paciente.nome}</h2><p class="apoio">{[idadeDe(vez.paciente, sessao.hoje), vez.ultima_avaliacao ? `última medida ${faltaOuFaz(partes(vez.ultima_avaliacao.quando, sessao.fuso).dia, sessao.hoje)}` : 'primeira medida aqui'].filter(Boolean).join(', ')}</p></div>
              {#if f.faltam.length > 1 && f.faltam.includes(vez)}<button class="bt" onclick={() => pula(vez!)}>Deixar para depois</button>{/if}
            </header>
            {#key campos.join()}<Preenche ficha={curta} paciente={vez.paciente.id} onpronto={(a) => guardou(vez!, a)} />{/key}
            {#if f.faltam.length > 1}<p class="miudo seguinte">Guardou, vem {f.faltam.find((p) => p !== vez)?.paciente.nome}.</p>{/if}
          </div>
        {/key}
      {:else}
        <div class="fim sobe">
          <h2>{gente.length === 1 ? `${gente[0]!.paciente.nome}: medida guardada` : `As ${gente.length} pessoas foram medidas hoje`}</h2>
          <p class="apoio">O gasto do dia de quem tem peso, altura e nível de atividade já está calculado. É dele que sai a sugestão de energia no plano da turma.</p>
          <div class="linha quebra"><button class="bt tinta" onclick={onplano}>Plano para a turma</button><button class="bt" onclick={onfim}>Voltar ao grupo</button></div>
        </div>
      {/if}
    </section>
  </div>
</div>

{#if quais && ficha}
  <Pop capa="tarefa" titulo="O que medir hoje" sub="Vale para esta turma, neste aparelho." de={quais} largura={400} onfecha={() => { quais = null; setTimeout(mira, 60); }}>
    <div class="pilha">
      {#each ficha.partes as p (p.nome)}<div class="campo"><span>{p.nome}</span><div class="linha quebra pil">{#each p.campos as c (c.id)}<button class="pilula" aria-pressed={vale(c.id)} onclick={() => mede(c.id)}>{c.nome}</button>{/each}</div></div>{/each}
      <p class="miudo" role="status">Enter vai passar por {dizMede}.{#if !['peso', 'altura', 'atividade'].every(vale)} Sem peso, altura e nível de atividade não sai o gasto do dia, que é a sugestão de energia do plano.{/if}</p>
      {#if campos.length}<button class="bt" onclick={() => { campos = []; noAparelho.tira(chave); }}>Medir tudo</button>{/if}
    </div>
  </Pop>
{/if}

<style>
  .volta {
    justify-content: flex-start;
    margin-left: -12px;
    padding-left: 6px;
  }
  .dia {
    display: grid;
    grid-template-columns: 264px minmax(0, 1fr);
    gap: 28px;
    align-items: start;
  }
  aside {
    position: sticky;
    top: 80px;
    max-height: calc(100dvh - 104px);
  }
  aside > header {
    padding-right: 11px;
  }
  aside > header .cresce {
    color: var(--tinta);
    font-size: 14px;
    font-weight: 600;
  }
  .barra {
    height: 4px;
    margin: 0 5px 6px;
    border-radius: 2px;
    background: var(--linha-forte);
    overflow: hidden;
  }
  .barra i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: left;
    transition: transform 420ms var(--curva);
  }
  .miolo {
    padding: 4px;
    overflow: auto;
  }
  li button {
    display: flex;
    align-items: baseline;
    gap: 8px;
    width: 100%;
    min-height: 40px;
    padding: 9px 10px;
    border-radius: var(--r-p);
    font-weight: 550;
  }
  li button:hover {
    background: var(--nevoa);
  }
  li [aria-current] {
    background: var(--suave);
    box-shadow: inset 3px 0 var(--cor);
  }
  li .feita {
    color: var(--tinta-2);
    font-weight: 400;
  }
  li small {
    flex: none;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  em {
    margin-left: 6px;
    color: var(--tinta);
    font-style: normal;
    font-weight: 600;
  }
  .quem {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    margin-bottom: 16px;
  }
  .quem h2 {
    font-size: 21px;
    letter-spacing: -0.022em;
  }
  .seguinte {
    margin-top: 14px;
  }
  .fim {
    display: grid;
    gap: 8px;
    max-width: 520px;
    padding: 26px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .fim .linha {
    margin-top: 8px;
  }
  .pil {
    gap: 6px;
  }
  @media (max-width: 1000px) {
    .dia {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
    /* A fila vira uma fita: quem é a vez e quem vem depois, sem tomar a tela. */
    aside {
      position: static;
      max-height: none;
    }
    .miolo {
      display: flex;
      gap: 4px;
      scrollbar-width: none;
    }
    li {
      flex: none;
    }
    li button {
      min-height: 44px;
      white-space: nowrap;
    }
    li [aria-current] {
      box-shadow: inset 0 -3px var(--cor);
    }
  }
</style>
