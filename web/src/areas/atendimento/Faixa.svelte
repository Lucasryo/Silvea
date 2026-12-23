<script lang="ts">
  import { onMount } from 'svelte';
  import { le } from '../../nucleo/api';
  import { rota } from '../../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../../nucleo/sessao.svelte';
  import { partes } from '../../nucleo/tempo';
  import { plural } from '../../nucleo/texto';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import { casa, ehDaMinha } from '../areas.svelte';
  import { fichasDaClinica } from '../ficha/estado.svelte';
  import { escreve } from '../numero';
  import { ate, faltaOuFaz } from '../tempo';
  import { proximaDose } from '../vacinas/regra';
  import type { Aplicacao, Avaliacao, Dose, Ficha, Sigilosa, Tratamento } from '../tipos';
  import type { PlanoCurto } from '../nutricao/tipos';

  /**
   * As ferramentas da área, numa faixa só. Cada célula já diz o que importa; tocar abre a ferramenta por cima,
   * e o texto da evolução continua onde estava.
   */
  interface Props { paciente: string; nome: string; atendimento: string | null; minha: boolean; ontexto?: (t: string) => void; onmudou?: () => void }
  const { paciente, nome, atendimento, minha, ontexto, onmudou }: Props = $props();
  const tem = {
    ficha: sessao.pode('VerProntuario') && sessao.tem('modelos_especialidade') && ['veterinaria', 'nutricao', 'sessoes_fisio', 'nota_sigilosa', 'mapa_aplicacao'].some((m) => sessao.tem(m)),
    plano: sessao.tem('nutricao') && sessao.pode('VerProntuario'),
    sessoes: sessao.tem('sessoes_fisio'),
    vacinas: sessao.tem('vacinas') && sessao.pode('VerProntuario'),
    mapa: sessao.tem('mapa_aplicacao') && sessao.pode('VerProntuario'),
    sigilosa: sessao.tem('nota_sigilosa') && sessao.pode('VerProntuario'),
  };
  let fichas = $state.raw<Ficha[]>([]);
  let av = $state.raw<Avaliacao[]>([]);
  let planos = $state.raw<PlanoCurto[] | null>(null);
  let trat = $state.raw<Tratamento[] | null>(null);
  let vac = $state.raw<Dose[] | null>(null);
  let apl = $state.raw<Aplicacao[] | null>(null);
  let sig = $state.raw<Sigilosa[] | null>(null);
  type Q = 'ficha' | 'sessoes' | 'vacinas' | 'mapa' | 'sigilosa' | 'plano';
  let pop = $state.raw<{ q: Q; de: Origem } | null>(null);
  const fecha = (): void => void (pop = null);
  const itens = <T,>(c: string): Promise<T[]> => le<{ itens: T[] }>(`/pacientes/${paciente}/${c}`).then((r) => r.itens);
  const nada = (): void => {};
  function lerFichas(): void {
    fichasDaClinica().then(async (l) => {
      fichas = l;
      av = await itens<Avaliacao>('avaliacoes');
    }).catch(nada);
  }
  const lerPlanos = (): void => void itens<PlanoCurto>('planos-alimentares').then((l) => (planos = l), nada);
  const lerTrat = (): void => void itens<Tratamento>('tratamentos').then((l) => (trat = l), nada);
  const lerVac = (): void => void itens<Dose>('vacinas').then((l) => (vac = l), nada);
  const lerApl = (): void => void itens<Aplicacao>('aplicacoes').then((l) => (apl = l), nada);
  const lerSig = (): void => void itens<Sigilosa>('sigilosas').then((l) => (sig = l), nada);
  function tudo(): void {
    if (tem.ficha) lerFichas();
    if (tem.plano) lerPlanos();
    if (tem.sessoes) lerTrat();
    if (tem.vacinas) lerVac();
    if (tem.mapa) lerApl();
    if (tem.sigilosa) lerSig();
  }
  /** Vazia, a ferramenta só aparece para quem é da área dela. Com registro do paciente dentro, aparece para todos. */
  let soube = $state(false);
  const cabe = (modulo: string, v: unknown[]): boolean => v.length > 0 || (soube && ehDaMinha(casa.v, modulo));
  onMount(() => {
    void casa.busca().catch(nada).finally(() => (soube = true));
    tudo();
    return aoVivo.ouve('recarregue', tudo);
  });
  const dia = (q: string): string => partes(q, sessao.fuso).dia;
  const quando = (q: string): string => faltaOuFaz(dia(q), sessao.hoje);

  const ficha = $derived(fichas[0]);
  const dela = $derived(av.filter((a) => fichas.some((f) => f.id === a.ficha)));
  /** Da última vez, o que diz mais em duas palavras: a primeira medida que virou gráfico, ou a primeira conta. */
  const medida = $derived.by(() => {
    const a = dela[0], f = fichas.find((x) => x.id === a?.ficha);
    if (!a || !f) return '';
    for (const id of f.linhas) {
      const c = f.partes.flatMap((p) => p.campos).find((x) => x.id === id), v = a.valores[id];
      if (c && typeof v === 'number') return `${c.nome.toLowerCase()} ${escreve(v, c.casas ?? 1)}${c.unidade && c.unidade !== '°' ? ` ${c.unidade}` : (c.unidade ?? '')}`;
      const k = f.contas.find((x) => x.id === id), w = a.contas[id];
      if (k && typeof w === 'number') return `${k.nome.toLowerCase()} ${escreve(w, k.casas ?? 1)}`;
    }
    return '';
  });
  const plano = $derived(planos?.find((p) => p.situacao === 'valendo') ?? planos?.find((p) => p.situacao === 'rascunho'));
  const andando = $derived(trat?.filter((t) => t.situacao === 'andando') ?? []);
  const t = $derived(andando[0]);
  const jaHoje = $derived(t?.sessoes.some((s) => (atendimento ? s.atendimento_id === atendimento : dia(s.quando) === sessao.hoje)));
  const naVez = $derived(t ? Math.min(t.total, t.feitas + (jaHoje ? 0 : 1)) : 0);
  const prox = $derived(proximaDose(vac ?? []));
  const ultimaApl = $derived(apl?.[0]);
  const minhas = $derived(sig?.filter((s) => s.minha).length ?? 0);
  const abre = (q: Q) => (e: MouseEvent): void => void (pop = { q, de: origemDe(e) });
</script>

{#snippet cel(b: string, small: string, f: (e: MouseEvent) => void, tarde = false)}
  <button class={['cel', { tarde }]} onclick={f}><span><b class="corta">{b}</b><small class="corta">{small}</small></span></button>
{/snippet}

<section class="faixa sobe" aria-label="Ferramentas da área">
  {#if t}
    <button class="cel larga" onclick={abre('sessoes')}><span><b class="corta">Sessão {naVez} de {t.total}<small class="ao">{t.nome}</small></b>
      <span class="conta" aria-hidden="true">{#each { length: Math.min(t.total, 30) } as _, i (i)}<i class={{ feita: i < t.feitas, vez: i === t.feitas && !jaHoje }}></i>{/each}</span></span></button>
  {:else if tem.sessoes && trat && cabe('sessoes_fisio', trat)}{@render cel('Sessões contadas', minha ? 'Começar um tratamento' : 'Nenhum tratamento', abre('sessoes'))}{/if}
  {#if ficha}{@render cel(fichas.length > 1 && !dela.length ? 'Fichas' : (fichas.find((f) => f.id === dela[0]?.ficha)?.nome ?? ficha.nome), dela[0] ? [medida, quando(dela[0].quando)].filter(Boolean).join(', ') : minha ? 'Preencher a primeira' : 'Nada medido ainda', abre('ficha'))}{/if}
  {#if tem.plano && planos && cabe('nutricao', planos)}{@render cel('Plano alimentar', plano ? `${plano.situacao === 'valendo' ? 'Valendo' : 'Rascunho'}${plano.kcal ? `, ${escreve(plano.kcal, 0)} kcal` : ''}` : minha ? 'Montar o primeiro' : 'Nenhum plano', (e) => (plano ? rota.vai(`/plano/${plano.id}`) : (pop = { q: 'plano', de: origemDe(e) })))}{/if}
  {#if tem.vacinas && vac && cabe('vacinas', vac)}{@render cel(prox ? prox.nome : 'Vacinas', prox ? ate(prox.proxima!, sessao.hoje) : vac.length ? plural(vac.length, 'dose na carteira', 'doses na carteira') : 'Carteira em branco', abre('vacinas'), Boolean(prox && prox.proxima! <= sessao.hoje))}{/if}
  {#if tem.mapa && apl && cabe('mapa_aplicacao', apl)}{@render cel('Mapa de aplicação', ultimaApl ? `${ultimaApl.somas.map((s) => `${escreve(s.total)} ${s.unidade}`).join(' e ') || 'Sem quantidade'}, ${quando(ultimaApl.quando)}` : minha ? 'Marcar os pontos' : 'Nenhuma aplicação', abre('mapa'))}{/if}
  {#if tem.sigilosa && sig && cabe('nota_sigilosa', sig)}{@render cel('Anotação sigilosa', minhas ? `${plural(minhas, 'sua', 'suas')}, só você abre` : sig.length ? `${plural(sig.length, 'existe', 'existem')}, de outra pessoa` : 'Fora do prontuário', abre('sigilosa'))}{/if}
</section>

{#if pop?.q === 'ficha'}{const de = $derived(pop.de)}{#await import('../ficha/PopFicha.svelte') then { default: P }}<P {paciente} {nome} {atendimento} leitura={!minha} {de} ontexto={minha ? ontexto : undefined} onfecha={fecha} onpronto={() => { lerFichas(); onmudou?.(); }} />{/await}
{:else if pop?.q === 'sessoes'}{const de = $derived(pop.de)}{#await import('../sessoes/PopSessoes.svelte') then { default: P }}<P {paciente} {nome} {atendimento} {de} onfecha={fecha} onmudou={lerTrat} />{/await}
{:else if pop?.q === 'vacinas'}{const de = $derived(pop.de)}{#await import('../vacinas/PopVacinas.svelte') then { default: P }}<P {paciente} {nome} {de} onfecha={fecha} onmudou={lerVac} />{/await}
{:else if pop?.q === 'mapa'}{const de = $derived(pop.de)}{#await import('../mapa/PopMapa.svelte') then { default: P }}<P {paciente} {nome} {atendimento} {de} leitura={!minha} ontexto={minha ? ontexto : undefined} onfecha={fecha} onmudou={lerApl} />{/await}
{:else if pop?.q === 'sigilosa'}{const de = $derived(pop.de)}{#await import('../sigilosa/PopSigilosa.svelte') then { default: P }}<P {paciente} {nome} {de} onfecha={fecha} onmudou={lerSig} />{/await}
{:else if pop?.q === 'plano'}{const de = $derived(pop.de)}{#await import('../nutricao/PopNovo.svelte') then { default: P }}<P {paciente} {nome} {de} onfecha={fecha} />{/await}{/if}

<style>
  .faixa {
    display: flex;
    overflow-x: auto;
    scrollbar-width: none;
    margin-top: -8px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  .faixa:empty {
    display: none;
  }
  .cel {
    display: flex;
    flex: 1 1 172px;
    align-items: center;
    min-width: 164px;
    min-height: 52px;
    padding: 7px 16px;
    line-height: 1.35;
    text-align: left;
    transition: background-color 140ms;
  }
  .larga {
    flex: 1.5 1 240px;
  }
  .cel + .cel {
    border-left: 1px solid var(--linha);
  }
  .cel:hover {
    background: #fff;
  }
  .cel > span {
    min-width: 0;
    width: 100%;
  }
  .cel b {
    display: block;
    font-weight: 600;
  }
  .cel small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .cel .ao {
    display: inline;
    margin-left: 8px;
    font-weight: 400;
  }
  .tarde small {
    color: var(--atencao);
    font-weight: 600;
  }
  .conta {
    display: flex;
    gap: 3px;
    margin-top: 6px;
  }
  .conta i {
    flex: 1;
    max-width: 22px;
    height: 6px;
    border-radius: 3px;
    background: var(--linha-forte);
  }
  .conta .feita {
    background: var(--feito);
  }
  .conta .vez {
    background: var(--cor);
  }
</style>
