<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pal } from '../areas/palavras.svelte';
  import PopPeca from '../config/PopPeca.svelte';
  import { alta } from '../nucleo/tempo';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Trecho from '../pecas/Trecho.svelte';
  import { diaDoPasso, diasPara, emOrdem, lacunas, maisUm, quandoDoPasso, quemRecebe, relogio, type Catalogo, type Para, type Passo, type Pronta } from './regra';

  /** O caminho desenhado de cima para baixo. Tudo que está sublinhado se troca com um toque. */
  interface Props { g: Pronta; cat: Catalogo; passos: Passo[]; profissional: Id | null; onmuda: (p: Passo[]) => void; onquem: (id: Id | null) => void }
  const { g, cat, passos, profissional, onmuda, onquem }: Props = $props();
  let pop = $state.raw<{ q: 'quando' | 'hora' | 'faz' | 'texto' | 'quem'; i: number; de: Origem } | null>(null);
  let texto = $state('');
  const abre = (q: NonNullable<typeof pop>['q'], i: number) => (e: Event): void => {
    texto = passos[i]?.texto ?? daCasa(i);
    pop = { q, i, de: origemDe(e) };
  };
  // Em clínica de gente, o que só existe para falar do animal nem aparece.
  const deGente = (t: string): string => (cat.voz.dono === cat.voz.um ? t.replace(/\{(de|para|animal)\}/g, '') : t);
  const daCasa = (i: number): string => {
    const p = passos[i];
    const mesmos = g.passos.filter((x) => x.fazer === p?.fazer);
    return deGente((mesmos[i] ?? mesmos.at(-1) ?? g.passos.at(-1))?.texto_da_casa ?? '');
  };
  const NOME: Record<string, string> = $derived({ ato: cat.voz.ato, quem: 'quem atende', tipo: 'tipo de atendimento', clinica: 'clínica', nome: 'primeiro nome', paciente: `nome do ${cat.voz.um}` });
  const troca = (i: number, p: Partial<Passo>): void => onmuda(emOrdem(passos.map((x, n) => (n === i ? { ...x, ...p } : x))));
  function trocaQuando(i: number, id: string): void {
    const [tipo, n] = id.split(':');
    const { dias: _, hora, min: __, ...resto } = passos[i]!;
    const novo: Passo = tipo === 'd' ? { ...resto, dias: Number(n), hora: hora ?? 600 } : { ...resto, min: Number(n) };
    onmuda(emOrdem(passos.map((x, k) => (k === i ? novo : x))));
  }
  const FAZ = $derived([
    ...(g.de_casa ? [] : [{ id: 'mensagem', texto: `Mensagem para o ${pal.dono}` }]),
    { id: 'recepcao', texto: pal.sozinho ? 'Tarefa para mim' : 'Tarefa para a recepção' },
    ...(pal.sozinho ? [] : [{ id: 'quem', texto: 'Tarefa para quem atende' }, { id: 'financeiro', texto: 'Tarefa para o financeiro' }, { id: 'gerencia', texto: 'Tarefa para a gerência' }]),
  ]);
  const sinal = $derived(g.lado === 'antes' ? 'antes' : 'depois');
  const quem = $derived(profissional ? `com ${agenda.prof(profissional)?.curto ?? 'um profissional'}` : 'com qualquer profissional');
  let caixa = $state<HTMLTextAreaElement>();
  function poe(id: string): void {
    const a = caixa?.selectionStart ?? texto.length, b = caixa?.selectionEnd ?? a;
    texto = `${texto.slice(0, a)}{${id}}${texto.slice(b)}`;
    caixa?.focus();
  }
</script>

<ol class="caminho">
  <li class="ini"><p>Quando {g.quando}{#if !g.de_casa && !['r_conta', 'r_aniversario'].includes(g.id)}, <Trecho fraco={!profissional} onabre={abre('quem', 0)}>{quem}</Trecho>{/if}</p></li>
  {#each passos as p, i (p.n ?? `${p.dias}${p.hora}${p.min}`)}
    <li class="sobe" style:--i={i}>
      <p>{i ? 'Se nada mudar, ' : ''}<Trecho onabre={abre('quando', i)}>{quandoDoPasso(p)}</Trecho>{#if p.min === undefined}{' às '}<Trecho onabre={abre('hora', i)}>{relogio(p.hora ?? 0)}</Trecho>{/if}, <Trecho onabre={abre('faz', i)}>{quemRecebe(p, pal.dono)}</Trecho>.</p>
      <div class="linha">
        <button class="texto cresce" onclick={abre('texto', i)} aria-label="Mudar o texto do passo {i + 1}">{#each lacunas(p.texto || daCasa(i), { ato: cat.voz.ato, clinica: sessao.clinica?.nome ?? '' }) as x, k (k)}{#if x.vazio}<i>{x.t}</i>{:else}{x.t}{/if}{/each}</button>
        {#if passos.length > 1}<button class="bt solto tira" aria-label="Tirar o passo {i + 1}" onclick={() => onmuda(passos.filter((_, n) => n !== i))}>Tirar</button>{/if}
      </div>
    </li>
  {/each}
  {#if passos.length < 5}<li class="mais"><button class="bt solto" onclick={() => onmuda(emOrdem([...passos, maisUm(g, passos)]))}>Mais um passo</button></li>{/if}
  <li class="fim"><p>Para na hora em que {g.para_quando}.</p></li>
</ol>

{#if pop?.q === 'quando'}
  {const i = $derived(pop.i)}
  <PopPeca titulo="Quando" de={pop.de} valor={passos[i]?.min === undefined ? `d:${passos[i]?.dias}` : `m:${passos[i]?.min}`} onfecha={() => (pop = null)} onescolhe={(x) => trocaQuando(i, x!)}
    opcoes={[...diasPara(g.lado).map((d) => ({ id: `d:${d}`, texto: alta(diaDoPasso(d)), grupo: 'Num dia' })), ...g.escolhas.min.map((m) => ({ id: `m:${m.min}`, texto: `${alta(m.texto)} ${sinal}`, grupo: 'Pelo tempo' }))]} />
{:else if pop?.q === 'hora'}
  {const i = $derived(pop.i)}
  <PopPeca titulo="A que horas" de={pop.de} valor={String(passos[i]?.hora)} onfecha={() => (pop = null)} onescolhe={(x) => troca(i, { hora: Number(x) })} opcoes={g.escolhas.horas.map((h) => ({ id: String(h.hora), texto: h.texto, miudo: passos[i]?.fazer === 'mensagem' && (h.hora < cat.freios.de || h.hora >= cat.freios.ate) ? 'Fica no silêncio: sai na próxima manhã.' : undefined }))} />
{:else if pop?.q === 'faz'}
  {const i = $derived(pop.i)}
  <PopPeca titulo="A Silvea faz" de={pop.de} valor={passos[i]?.fazer === 'mensagem' ? 'mensagem' : (passos[i]?.para ?? 'recepcao')} opcoes={FAZ} onfecha={() => (pop = null)} onescolhe={(x) => { const { texto: _, para: __, ...resto } = passos[i]!; onmuda(passos.map((y, n) => (n === i ? (x === 'mensagem' ? { ...resto, fazer: 'mensagem' } : { ...resto, fazer: 'tarefa', para: x as Para }) : y))); }} />
{:else if pop?.q === 'quem'}
  <PopPeca titulo="Vale para" de={pop.de} valor={profissional} opcoes={[{ id: null, texto: 'Qualquer profissional' }, ...agenda.profissionais.map((x) => ({ id: x.id as string | null, texto: x.nome }))]} onfecha={() => (pop = null)} onescolhe={(x) => onquem(x as Id | null)} />
{:else if pop?.q === 'texto'}
  {const i = $derived(pop.i)}
  <Pop titulo="O texto" sub="O que está entre chaves a Silvea preenche para cada pessoa." de={pop.de} largura={460} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <textarea class="entrada" rows="6" maxlength="600" aria-label="Texto do passo" data-foco bind:this={caixa} bind:value={texto}></textarea>
        <div class="linha quebra">{#each cat.lacunas.filter((x) => (x.id !== 'data' || g.id === 'r_conta') && (x.id !== 'preparo' || g.id === 'r_preparo') && (!g.de_casa || x.id === 'clinica')) as x (x.id)}<button class="pilula" title={x.texto} onclick={() => poe(x.id)}>{alta(NOME[x.id] ?? x.id)}</button>{/each}</div>
        {#if g.convite}<p class="miudo">Toda mensagem deste tipo termina ensinando a pessoa a sair.</p>{/if}
        <div class="linha"><button class="bt tinta cresce" onclick={() => { const t = texto.trim(); troca(i, { texto: t && t !== daCasa(i) ? t : '' }); fecha(); }}>Usar este texto</button>{#if passos[i]?.texto}<button class="bt" onclick={() => { troca(i, { texto: '' }); fecha(); }}>Voltar ao da casa</button>{/if}</div>
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .caminho {
    position: relative;
    display: grid;
    gap: 16px;
    padding-left: 24px;
  }
  .caminho::before {
    content: '';
    position: absolute;
    left: 5px;
    top: 10px;
    bottom: 10px;
    width: 2px;
    border-radius: 2px;
    background: var(--linha-forte);
  }
  li {
    position: relative;
    min-width: 0;
  }
  li::before {
    content: '';
    position: absolute;
    left: -24px;
    top: 7px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid var(--papel);
    background: var(--cor);
  }
  .ini::before {
    background: var(--tinta);
  }
  .fim::before {
    background: var(--linha-forte);
  }
  .mais::before {
    display: none;
  }
  .mais {
    margin: -8px 0 -8px -13px;
  }
  p {
    font-size: 15px;
    line-height: 1.7;
  }
  .ini p {
    font-weight: 600;
  }
  .fim p {
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.9;
  }
  .texto {
    min-height: var(--alvo);
    min-width: 0;
    margin-top: 4px;
    padding: 9px 12px;
    border-radius: 4px var(--r) var(--r) var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.5;
    text-align: left;
    overflow-wrap: anywhere;
    transition: background-color 160ms;
  }
  .texto i {
    color: var(--tinta);
    font-style: normal;
    font-weight: 550;
  }
  .texto:hover {
    background: var(--bandeja);
  }
  .tira {
    align-self: flex-start;
    margin-top: 4px;
  }
  textarea {
    line-height: 1.5;
    resize: vertical;
  }
  .miudo {
    font-size: 12.5px;
  }
</style>
