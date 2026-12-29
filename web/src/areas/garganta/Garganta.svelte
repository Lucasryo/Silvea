<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaFalado, partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Segmento from '../../pecas/Segmento.svelte';
  import Lista from '../mapas/Lista.svelte';
  import PopNoMapa from '../mapas/PopNoMapa.svelte';
  import { abertosEm, type Achado } from '../mapas/regra';
  import Corte from './Corte.svelte';
  import { DIZ_LIBERA, emTexto, LIBERA, lugarDe, MANOBRAS, NIVEIS, nomeDoNivel, SINAIS, TIPOS, valendo, type Libera, type Prova } from './regra';

  /** O corte da boca à garganta e a régua do que já se pode engolir, do líquido fino à comida de sempre. */
  interface Props { paciente: Id; nome: string; atendimento: Id; leitura: boolean; ontexto: (t: string) => (() => void) | undefined; onmudou: () => void }
  const { paciente, nome, atendimento, leitura, ontexto, onmudou }: Props = $props();
  const quem = $derived(nome.split(' ')[0]!);
  const edita = $derived(!leitura && sessao.pode('EditarProntuario'));
  let v = $state.raw<{ itens: Achado[]; provas: Prova[] } | null>(null);
  let erro = $state('');
  let olha = $state<string | null>(null);
  let pop = $state.raw<{ a: Achado | null; lugar: string; de: Origem } | null>(null);
  let corte = $state<Corte>();
  /** A prova que se está fazendo agora. */
  let nivel = $state<number | null>(null);
  let sinais = $state<string[]>([]);
  let parou = $state<string | null>(null);
  let manobra = $state('');
  let nota = $state('');
  let libera = $state<Libera | null>(null);
  let id = uuid7();
  let indo = $state(false);
  let errou = $state('');
  const busca = (): Promise<void> => le<{ itens: Achado[]; provas: Prova[] }>(`/pacientes/${paciente}/mapas/garganta`).then((r) => { v = r; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  function poe(): void {
    const volta = ontexto(resumo);
    if (volta) avisos.mostra('Entrou na evolução.', volta);
  }
  onMount(() => {
    void busca();
    return vigia(['mapa'], () => void busca());
  });
  const vale = $derived(valendo(v?.provas ?? []));
  const marcados = $derived(new Map((v?.itens ?? []).filter((a) => a.situacao === 'aberto').map((a) => [a.lugar, abertosEm(v!.itens, a.lugar).length])));
  const daVez = $derived(nivel === null ? undefined : vale[nivel]);
  const resumo = $derived(v ? emTexto(v.provas, v.itens, atendimento) : '');
  function escolhe(n: number): void {
    if (nivel === n) return void (nivel = null);
    nivel = n;
    sinais = [];
    parou = null;
    manobra = vale[n]?.manobra ?? '';
    nota = '';
    libera = null;
    errou = '';
    id = uuid7();
    corte?.engole(n, vale[n]?.parou_em ?? null);
  }
  /** Na prova, tocar no desenho diz onde sobrou. Fora dela, marca um achado. */
  function toca(l: string, el: Element): void {
    if (nivel !== null && edita) {
      parou = parou === l ? null : l;
      corte?.engole(nivel, parou);
      return;
    }
    const a = abertosEm(v?.itens ?? [], l);
    if (a.length === 1) pop = { a: a[0]!, lugar: l, de: origemDe(el) };
    else if (edita) pop = { a: null, lugar: l, de: origemDe(el) };
  }
  function pronto(a: Achado): void {
    v = { ...v!, itens: [...v!.itens.filter((x) => x.id !== a.id), a] };
    onmudou();
  }
  async function guarda(): Promise<void> {
    if (nivel === null) return;
    if (!libera) return void (errou = 'Diga se libera esta consistência.');
    indo = true;
    errou = '';
    try {
      const p = await pede<Prova>('POST', `/pacientes/${paciente}/degluticoes`, { id, atendimento_id: atendimento, nivel, libera, sinais, parou_em: parou, manobra: manobra.trim() || null, nota: nota.trim() || null }, { repete: true });
      v = { ...v!, provas: [p, ...v!.provas.filter((x) => x.id !== p.id)] };
      avisos.mostra(`IDDSI ${p.nivel}: ${DIZ_LIBERA[p.libera].toLowerCase()}`);
      nivel = null;
      onmudou();
    } catch (e) {
      errou = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

{#if erro && !v}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else if !v}<Osso n={6} alto={60} />
{:else}
  <div class="tudo"><div class="duas">
    <div class="desenho">
      <Corte bind:this={corte} {marcados} vez={olha} sobra={nivel === null ? null : parou} {edita} onolha={(x) => (olha = x)} ontoca={toca} />
      <p class="miudo">{nivel !== null && edita ? `A gota mostra ${nomeDoNivel(nivel).toLowerCase()} descendo. Sobrou em algum lugar? Toque ali.` : edita ? 'Toque numa parte para marcar o que você viu.' : 'O que está em âmbar tem achado aberto.'}</p>
    </div>
    <div class="lado">
      <section>
        <header class="linha larga"><h2>O que {quem} já pode engolir</h2>{#if resumo && !leitura}<button class="bt solto" onclick={poe}>Pôr na evolução</button>{/if}</header>
        <ul class="regua">
          {#each NIVEIS as x (x.n)}{const p = $derived(vale[x.n])}
            <li class={{ aberta: nivel === x.n }}>
              <button class="degrau" aria-expanded={nivel === x.n} onclick={() => escolhe(x.n)}>
                <span class="n">{x.n}</span>
                <span class="cresce"><b>{x.t}{#if x.comida}<i>{x.comida.toLowerCase()}</i>{/if}</b><small>{p ? `${diaFalado(partes(p.quando, sessao.fuso).dia, sessao.hoje)}${p.manobra ? `, ${p.manobra.toLowerCase()}` : ''}` : x.bebe && x.come ? 'bebida ou comida' : x.bebe ? 'bebida' : 'comida'}</small></span>
                <span class={['fim', p?.libera]}>{p ? DIZ_LIBERA[p.libera] : 'Sem prova'}</span>
              </button>
              {#if nivel === x.n}
                <div class="prova surge">
                  {#if daVez && (daVez.sinais.length || daVez.parou_em || daVez.nota)}<p class="apoio">Na última: {[...daVez.sinais.map((s) => SINAIS.find((y) => y.v === s)?.t.toLowerCase()), daVez.parou_em ? `sobra: ${lugarDe(daVez.parou_em).t.toLowerCase()}` : '', daVez.nota?.replace(/\.$/, '') ?? ''].filter(Boolean).join(', ')}.</p>{/if}
                  <button class="bt" onclick={() => corte?.engole(x.n, parou ?? (edita ? null : (daVez?.parou_em ?? null)))}>Ver descer</button>
                  {#if edita}
                    <div class="chips" role="group" aria-label="O que você viu">{#each SINAIS as s (s.v)}<button class="pilula" aria-pressed={sinais.includes(s.v)} onclick={() => (sinais = sinais.includes(s.v) ? sinais.filter((y) => y !== s.v) : [...sinais, s.v])}>{s.t}</button>{/each}</div>
                    <p class="onde">{#if parou}Sobrou em <b>{lugarDe(parou).t.toLowerCase()}</b> <button class="bt link" onclick={() => { parou = null; corte?.engole(x.n, null); }}>Tirar</button>{:else}Se sobrou em algum lugar, toque nele no desenho.{/if}</p>
                    <label class="campo"><span>Manobra que ajudou</span><input class="entrada" maxlength="300" list="g-manobras" bind:value={manobra} /></label><datalist id="g-manobras">{#each MANOBRAS as m (m)}<option value={m}></option>{/each}</datalist>
                    <label class="campo"><span>Quanto e como, se quiser</span><input class="entrada" maxlength="1000" placeholder="5 ml na colher, três vezes" bind:value={nota} /></label>
                    <Segmento nome="Você libera" cheio opcoes={LIBERA} valor={libera ?? ('' as Libera)} onmuda={(l) => { libera = l; errou = ''; }} />
                    {#if errou}<p class="erro" role="alert">{errou}</p>{/if}
                    <button class="bt tinta todo" disabled={indo || !libera} onclick={guarda}>Guardar a prova</button>
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
        <p class="miudo credito">Consistências do quadro da <a href="https://www.iddsi.org/framework" target="_blank" rel="noreferrer">IDDSI</a>, licença <a href="https://creativecommons.org/licenses/by-sa/4.0/deed.pt-br" target="_blank" rel="noreferrer">CC BY-SA 4.0</a>. Quem libera é quem atende.</p>
      </section>
      <Lista itens={v.itens} tipos={TIPOS} onde={(l) => lugarDe(l).t} passou="Melhorou" vazio="Nenhuma parte marcada." titulo="Achados" vez={olha} onolha={(l) => (olha = l)} onabre={(a, el) => (pop = { a, lugar: a.lugar, de: origemDe(el) })} />
    </div>
  </div></div>
{/if}
{#if pop}{#key pop}<PopNoMapa mapa="garganta" {paciente} {atendimento} a={pop.a} lugar={pop.lugar} onde={lugarDe(pop.lugar).t} tipos={TIPOS} passou="Melhorou" combina="O que vamos trabalhar" {edita} de={pop.de} onfecha={() => (pop = null)} onpronto={pronto} />{/key}{/if}

<style>
  .tudo {
    container: corte / inline-size;
  }
  .duas {
    display: grid;
    gap: 22px;
  }
  .desenho {
    min-width: 0;
  }
  .desenho .miudo {
    margin-top: 8px;
    text-align: center;
  }
  @container corte (min-width: 860px) {
    .duas {
      grid-template-columns: minmax(0, 1.25fr) minmax(340px, 1fr);
      gap: 36px;
    }
    .desenho {
      position: sticky;
      top: 12px;
      align-self: start;
    }
  }
  h2 {
    font-size: 15px;
  }
  header .bt {
    margin-right: -10px;
    color: var(--link);
  }
  .lado {
    display: grid;
    align-content: start;
    gap: 22px;
    min-width: 0;
  }
  .regua li + li {
    border-top: 1px solid var(--linha);
  }
  .degrau {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 50px;
    padding: 6px 4px;
    border-radius: var(--r);
    text-align: left;
  }
  .degrau:hover {
    background: var(--nevoa);
  }
  .n {
    flex: none;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 1px solid var(--linha-forte);
    border-radius: 50%;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    transition: background 180ms;
  }
  .aberta .n {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor, #1d1608);
  }
  b {
    font-weight: 600;
  }
  b i {
    margin-left: 6px;
    color: var(--tinta-2);
    font-weight: 400;
    font-style: normal;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .fim {
    flex: none;
    color: var(--tinta-3);
    font-size: 13px;
  }
  .fim.sim {
    color: var(--tinta);
    font-weight: 600;
  }
  .fim.cuidado {
    color: var(--atencao);
    font-weight: 600;
  }
  .fim.nao {
    color: var(--critico);
    font-weight: 600;
  }
  .prova {
    display: grid;
    justify-items: start;
    gap: 12px;
    padding: 6px 4px 18px 44px;
  }
  .prova > :global(.campo),
  .prova > :global(.seg) {
    width: 100%;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .onde {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .credito {
    margin-top: 10px;
  }
</style>
