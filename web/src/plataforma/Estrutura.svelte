<script lang="ts">
  import { alta } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { ha } from './console';
  import DesenhoDasMaquinas from './DesenhoDasMaquinas.svelte';
  import { espera, pecasDe, semLigar, type Estrutura } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { tamanho } from './sistema';

  /** As máquinas como elas são, com o pedido andando entre elas, quanto ainda cabe e o que falta ligar. */
  const f = new Fonte<Estrutura>(() => '/plataforma/estrutura');
  deTempos(() => void f.olha(), 15_000);
  let pop = $state.raw<{ id: string; de: Origem } | null>(null);
  const pecas = $derived(f.v ? pecasDe(f.v) : []);
  const p = $derived(pecas.find((x) => x.id === pop?.id));
  const falta = (x: { id: string }): boolean => !!f.v && semLigar(f.v, x.id);
  const caidas = $derived(pecas.filter((x) => !x.no_ar && !falta(x)));
  const n1 = (n: number): string => n.toLocaleString('pt-BR', { maximumFractionDigits: 1 });
  function linhas(id: string, v: Estrutura): [string, string][] {
    if (id === 'reserva' && v.replica) return [['Atraso', v.replica.atraso_s === null ? 'Sem medida' : v.replica.atraso_s < 2 ? 'Menos de 2 segundos' : espera(v.replica.atraso_s)], ...(v.replica.atraso_bytes ? [['Falta copiar', tamanho(Math.ceil(v.replica.atraso_bytes / 1_048_576))] as [string, string]] : [])];
    if (id === 'copia') return [['Última que saiu', v.copia.ultima ? alta(ha(v.copia.ultima)) : 'Nenhuma ainda'], ['Última que voltou de verdade', v.copia.prova ? `${alta(ha(v.copia.prova))}${v.copia.prova_certa === false ? ', e não voltou inteira' : ''}` : 'Nunca foi provada']];
    if (id === 'banco') return [['Espaço usado', v.espaco.total ? `${tamanho(v.espaco.usado)} de ${tamanho(v.espaco.total)}` : tamanho(v.espaco.usado)], ...(v.espaco.cheio_em_dias !== null ? [['No ritmo de hoje, enche em', v.espaco.cheio_em_dias > 1095 ? 'mais de três anos' : plural(v.espaco.cheio_em_dias, 'dia', 'dias')] as [string, string]] : [])];
    if (id === 'ia' && v.ia.ligada) return [['Onde roda', v.ia.onde ?? 'Sem dizer'], ['Hoje', `${v.ia.certas} certas, ${v.ia.erradas} com falha`], ...(v.ia.ms ? [['Responde em', `${n1(v.ia.ms / 1000)} s`] as [string, string]] : [])];
    if (id === 'ouvido' && v.ouvido.ligado) return [['Onde roda', v.ouvido.onde ?? 'Sem dizer']];
    return [];
  }
</script>

<div class="pagina-p tudo">
  <Espera {f} n={7} />
  {#if f.v}{const v = $derived(f.v!)}
    <h2>{caidas.length ? `${caidas.map((x) => x.nome).join(' e ')} fora do ar.` : 'Tudo de pé.'} <span>{v.folga.cabem_clinicas !== null ? `Cabem mais ${plural(v.folga.cabem_clinicas, 'clínica', 'clínicas')} nesta estrutura.` : 'Ainda falta medida para dizer quantas clínicas cabem.'}</span></h2>
    <DesenhoDasMaquinas {pecas} semQueda={falta} onabre={(id, e) => (pop = { id, de: origemDe(e) })} />
    <div class="baixo">
      <section><h3>Quanto ainda cabe</h3><p class="conta">{v.folga.conta}</p><dl><div><dt>{v.folga.medida ? 'Esta máquina aguenta' : 'A máquina de referência aguenta'}</dt><dd>{n1(v.folga.pedidos_s)} pedidos por segundo</dd></div><div><dt>No minuto mais cheio da semana</dt><dd>{n1(v.folga.pico)} por segundo</dd></div><div><dt>Espaço no disco</dt><dd>{v.espaco.total ? `${tamanho(v.espaco.usado)} de ${tamanho(v.espaco.total)}` : tamanho(v.espaco.usado)}{#if v.espaco.cheio_em_dias !== null}<small class={{ curto: v.espaco.cheio_em_dias < 45 }}>{v.espaco.cheio_em_dias > 1095 ? 'Não enche em três anos' : `Enche em ${plural(v.espaco.cheio_em_dias, 'dia', 'dias')}`}, no ritmo de hoje</small>{/if}</dd></div></dl></section>
      <section><h3>O que falta ligar</h3>{#if v.falta.length}<ul>{#each v.falta as x (x.o_que)}<li><b>{x.o_que}</b><span>{x.porque}</span></li>{/each}</ul>{:else}<p class="apoio">Nada. Tudo que a Silvea sabe usar está ligado.</p>{/if}</section>
    </div>
  {/if}
</div>
{#if pop && p && f.v}{const x = $derived(p!)}<Pop titulo={x.nome} sub={x.papel} de={pop.de} largura={360} onfecha={() => (pop = null)}>{#snippet children()}<div class="pilha"><p class={{ caiu: !x.no_ar && !falta(x) }}>{x.no_ar ? 'No ar' : falta(x) ? 'Falta ligar' : 'Fora do ar'}{x.desde ? `, ${ha(x.desde)}` : ''}. {x.texto}</p><dl>{#each linhas(x.id, f.v!) as [t, d] (t)}<div><dt>{t}</dt><dd>{d}</dd></div>{/each}</dl><a class="bt todo" href={x.id === 'banco' || x.id === 'reserva' ? '#sistema/maquina' : '#registros'}>{x.id === 'banco' || x.id === 'reserva' ? 'Ver a máquina' : 'Ver os registros'}</a></div>{/snippet}</Pop>{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
    max-width: 1240px;
  }
  h2 {
    font-size: clamp(20px, 2.2vw, 26px);
    font-weight: 600;
    letter-spacing: -0.028em;
    line-height: 1.25;
  }
  h2 span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  h3 {
    margin-bottom: 10px;
    font-size: 14px;
    font-weight: 600;
  }
  .baixo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 40px;
  }
  .conta {
    margin-bottom: 14px;
    line-height: 1.55;
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: 20px;
    padding: 9px 0;
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    text-align: right;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .curto {
    color: var(--atencao);
    font-weight: 600;
  }
  li {
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  li b,
  li span {
    display: block;
  }
  li b {
    font-weight: 600;
  }
  li span {
    color: var(--tinta-2);
  }
  .caiu {
    color: var(--critico);
    font-weight: 600;
  }
  @media (max-width: 760px) {
    .baixo {
      grid-template-columns: minmax(0, 1fr);
      gap: 26px;
    }
  }
</style>
