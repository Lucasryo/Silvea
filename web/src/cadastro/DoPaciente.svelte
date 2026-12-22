<script lang="ts">
  import { onMount } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { anos, diaCheio } from '../nucleo/tempo';
  import { lista, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { telefone } from '../pacientes/diz';
  import { BLOCOS, CONHECEU, nomeDoCampo, numaLinha, PARENTESCO, quemE, vazio, type Bloco, type FichaBase } from './campos';
  import { gravaComVolta } from './grava';
  import PopCampos from './PopCampos.svelte';
  import PopSituacao from './PopSituacao.svelte';

  /**
   * O resto da ficha, em frases. Só aparece o que já se sabe; o que não se sabe é um convite pequeno, e o que faz
   * falta para alguma coisa diz para quê.
   */
  interface Ficha extends FichaBase { idade: number | null; menor: boolean; ativo: boolean; falecido_em: string | null; junto_de: { id: Id; nome: string } | null }
  const { id, nome }: { id: Id; nome: string } = $props();
  let f = $state.raw<Ficha | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: Bloco; faltam: string[]; de: Origem } | { q: 'situacao'; de: Origem } | null>(null);
  const edita = $derived(sessao.pode('EditarPaciente') && !f?.junto_de);
  const rotaDaFicha = $derived(`/pacientes/${id}/ficha`);
  const busca = (): Promise<void> => le<Ficha>(rotaDaFicha).then((x) => { f = x; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const s = (k: string): string => (typeof f?.[k] === 'string' ? (f[k] as string) : '');
  const ORDEM: { b: Bloco; icone: NomeIcone }[] = [
    { b: 'endereco', icone: 'casa' }, { b: 'emergencia', icone: 'telefone' }, { b: 'responsavel', icone: 'gente' },
    { b: 'convenio', icone: 'carteira' }, { b: 'pessoa', icone: 'pessoa' }, { b: 'conheceu', icone: 'coracao' },
  ];
  function diz(b: Bloco): string {
    if (b === 'endereco') return numaLinha(f!) || 'Endereço pela metade';
    if (b === 'emergencia') return `Emergência: ${quemE(f!, 'emergencia') || 'sem nome'}`;
    if (b === 'responsavel') return `Responde: ${quemE(f!, 'responsavel') || 'sem nome'}`;
    if (b === 'convenio') return `Carteirinha ${s('carteirinha')}`;
    if (b === 'conheceu') return `Chegou por ${s('conheceu').toLowerCase()}`;
    return [s('sexo') && BLOCOS.pessoa.campos[1]!.opcoes!.find((o) => o.v === s('sexo'))?.t, s('tratamento') && `trata-se por ${s('tratamento')}`, s('mae') && `mãe: ${s('mae')}`].filter(Boolean).join(', ');
  }
  /** O que falta em cada bloco, e para quê. Só fala do que a pessoa já começou ou do que é obrigatório. */
  const nota = $derived((f?.faltam.nota ?? []).filter((c) => BLOCOS.endereco.campos.some((x) => x.id === c)));
  const menor = $derived(f?.faltam.menor ?? []);
  const cheios = $derived(f ? ORDEM.filter((o) => !vazio(f!, o.b)) : []);
  const faltos = $derived(f ? ORDEM.filter((o) => vazio(f!, o.b) && !(o.b === 'responsavel' && (menor.length || !f!.menor))) : []);
  const fones: Partial<Record<Bloco, string>> = { emergencia: 'emergencia_telefone', responsavel: 'responsavel_telefone' };
</script>

{#if f}
  {#if f.junto_de}<p class="faixa"><Icone nome="gente" t={18} />Esta ficha foi juntada à de {f.junto_de.nome}. <a href="/pacientes/{f.junto_de.id}">Abrir a que ficou</a></p>
  {:else if f.falecido_em}<p class="faixa">Falecimento em {diaCheio(f.falecido_em)}. Nenhuma mensagem sai para esta ficha.{#if edita} <button class="trecho" onclick={(e) => (pop = { q: 'situacao', de: origemDe(e) })}>Corrigir</button>{/if}</p>
  {:else if !f.ativo}<p class="faixa">Esta ficha está parada.{#if edita} <button class="trecho" onclick={(e) => (pop = { q: 'situacao', de: origemDe(e) })}>Voltar a usar</button>{/if}</p>{/if}
  {#if menor.length && edita}
    <button class="chama carta sobe" onclick={(e) => (pop = { q: 'responsavel', faltam: menor, de: origemDe(e) })}><Icone nome="gente" t={20} /><span class="cresce"><b>{primeiro(nome)} tem {anos(f.idade)}. Quem responde?</b><small>Falta {lista(menor.map(nomeDoCampo))}. Sai no termo e na nota.</small></span><Icone nome="dir" t={18} /></button>
  {/if}
  {#if s('observacao')}
    <button class="post sobe" disabled={!edita} onclick={(e) => (pop = { q: 'recado', faltam: [], de: origemDe(e) })}><span class="so-leitor">Recado de balcão: </span>{s('observacao')}</button>
  {/if}
  <ul>
    {#each cheios as o, i (o.b)}
      <li class="sobe" style:--i={i}>
        <button class="ver" disabled={!edita} onclick={(e) => (pop = { q: o.b, faltam: o.b === 'endereco' ? nota : o.b === 'responsavel' ? menor : [], de: origemDe(e) })}><i><Icone nome={o.icone} t={17} /></i><span class="cresce">{diz(o.b)}{#if o.b === 'endereco' && nota.length}<small class="para">Para a nota fiscal falta {lista(nota.map(nomeDoCampo))}</small>{/if}</span>{#if edita}<Icone nome="lapis" t={16} />{/if}</button>
        {#if fones[o.b] && s(fones[o.b]!)}<a class="bt so" href="tel:{s(fones[o.b]!).replace(/\D/g, '')}" aria-label="Ligar para {telefone(s(fones[o.b]!))}"><Icone nome="telefone" t={18} /></a>{/if}
      </li>
    {/each}
  </ul>
  {#if edita}
    <div class="convites" role="group" aria-label="Acrescentar à ficha">
      {#each faltos as o (o.b)}<button class="pilula" onclick={(e) => (pop = { q: o.b, faltam: [], de: origemDe(e) })}><Icone nome="mais" t={15} />{BLOCOS[o.b].nome}</button>{/each}
      {#if !s('observacao')}<button class="pilula" onclick={(e) => (pop = { q: 'recado', faltam: [], de: origemDe(e) })}><Icone nome="mais" t={15} />Recado de balcão</button>{/if}
      {#if f.ativo && !f.falecido_em}<button class="bt solto" onclick={(e) => (pop = { q: 'situacao', de: origemDe(e) })}>Parar de usar esta ficha</button>{/if}
    </div>
  {/if}
{:else if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}

{#if pop && f}
  {#if pop.q === 'situacao'}<PopSituacao {nome} ativo={f.ativo} falecido={f.falecido_em} de={pop.de} onfecha={() => (pop = null)} onguarda={(m, t) => gravaComVolta(rotaDaFicha, f!, m, t, (n) => (f = n))} />
  {:else}{const b = $derived(BLOCOS[pop.q])}
    <PopCampos titulo={b.nome} sub={b.pergunta} campos={b.campos} ficha={f} faltam={pop.faltam} sugere={{ emergencia_parentesco: PARENTESCO, responsavel_parentesco: PARENTESCO.slice(0, 2), conheceu: CONHECEU }} de={pop.de} onfecha={() => (pop = null)}
      onguarda={(m) => gravaComVolta(rotaDaFicha, f!, m, `${b.nome} guardado.`, (n) => (f = n))} />{/if}
{/if}

<style>
  ul {
    display: grid;
    margin-top: 6px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .ver {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 11px;
    min-width: 0;
    min-height: var(--alvo-g);
    margin-left: -10px;
    padding: 5px 10px;
    border-radius: var(--r);
    text-align: left;
    overflow-wrap: anywhere;
  }
  .ver:hover:not(:disabled) {
    background: var(--nevoa);
  }
  i {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: var(--r-p);
    background: var(--suave);
    color: var(--link);
  }
  .ver > :global(svg) {
    color: var(--tinta-3);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .para {
    color: var(--atencao);
  }
  .convites {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  .convites .pilula {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }
  .chama {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    margin: 10px 0;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    text-align: left;
  }
  .chama > :global(svg) {
    color: var(--atencao);
  }
  b {
    font-weight: 600;
  }
  .post {
    width: 100%;
    min-height: var(--alvo);
    margin: 10px 0;
    padding: 13px 16px;
    border-radius: 4px var(--r) var(--r);
    background: var(--atencao-suave);
    text-align: left;
    white-space: pre-line;
    transform-origin: 0 0;
  }
  .post:hover:not(:disabled) {
    transform: rotate(-0.4deg);
  }
  .faixa {
    margin-top: 10px;
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .faixa > :global(svg) {
    display: inline;
    margin: 0 8px -3px 0;
  }
  .faixa a {
    color: var(--link);
    font-weight: 600;
  }
</style>
