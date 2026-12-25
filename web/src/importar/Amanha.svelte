<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaDaSemana, diaCurto, horaDe, partes as emPartes, SEMANA } from '../nucleo/tempo';
  import Logo from '../pecas/Logo.svelte';
  import { mil, vaoEntrar, type Mudanca } from './mudanca';

  /** A clínica da pessoa se montando enquanto a Silvea lê. São os nomes e os horários dela: tracejado é o que ainda não entrou. */
  const { m }: { m: Mudanca } = $props();
  const cor = $derived(new Map(m.equipe.map((p, i) => [p.id, `var(--pasta-${(i % 8) + 1})`])));
  const quem = $derived(new Map(m.equipe.map((p) => [p.id, p.nome])));
  const dias = $derived.by(() => {
    const d = new Map<string, Mudanca['vista']['horarios']>();
    for (const h of m.vista.horarios) {
      const dia = emPartes(h.inicio, sessao.fuso).dia;
      d.set(dia, [...(d.get(dia) ?? []), h]);
    }
    return [...d].slice(0, 3);
  });
  const somas = $derived(
    (['pacientes', 'evolucoes', 'agenda', 'arquivos'] as const)
      .map((t) => ({ t, n: m.partes.filter((p) => p.tipo === t).reduce((s, p) => s + (p.contas ? vaoEntrar(p) + (p.contas.entrou ?? 0) + (p.contas.completou ?? 0) : p.andou), 0) }))
      .filter((x) => x.n),
  );
  const NOME = $derived({ pacientes: pal.uns, evolucoes: 'evoluções', agenda: 'horários', arquivos: 'fotos e PDF' });
  const andando = $derived(!['pronta', 'conferida'].includes(m.situacao));
  const dentro = $derived(m.situacao === 'pronta' || m.situacao === 'provando');
</script>

<section class="bandeja" aria-label="Como a clínica está ficando">
  <div class="folha">
    <header><Logo t={16} /><p><b>{sessao.clinica?.nome}</b><small>{dentro ? 'já com o que era seu' : 'com o que é seu'}</small></p></header>
    {#if somas.length}<dl>{#each somas as s (s.t)}<div class="surge"><dd>{mil(s.n)}</dd><dt>{NOME[s.t]}</dt></div>{/each}</dl>{/if}
    {#if dias.length || andando}<h3>Agenda</h3>{/if}
    {#if dias.length}
      <div class="dias">{#each dias as [dia, l] (dia)}
        <div class="dia surge"><small><b>{alta(SEMANA[diaDaSemana(dia)]!)}</b> {diaCurto(dia)}</small>
          <ol>{#each l.slice(0, 5) as h, i (h.inicio + h.paciente)}<li class={['cai', { entrou: h.entrou }]} style:--i={i} style:--p={cor.get(h.profissional_id ?? '') ?? 'var(--linha-forte)'} title={quem.get(h.profissional_id ?? '')}><span>{horaDe(h.inicio, sessao.fuso)}</span><b class="corta">{h.paciente}</b></li>{/each}</ol>
          {#if l.length > 5}<small class="mais">e mais {l.length - 5}</small>{/if}</div>{/each}</div>
    {:else if andando}<div class="vago"></div>{/if}
    {#if m.vista.pacientes.length || andando}<h3>{pal.Uns}</h3>{/if}
    {#if m.vista.pacientes.length}
      <ul>{#each m.vista.pacientes.slice(0, 14) as p, i (i)}<li class={['cai', { entrou: p.entrou }]} style:--i={i}>{p.nome}</li>{/each}{#if somas[0]?.t === 'pacientes' && somas[0].n > 14}<li class="resto">e mais {mil(somas[0].n - 14)}</li>{/if}</ul>
    {:else if andando}<div class="vago baixo"></div>{/if}
  </div>
</section>

<style>
  .bandeja {
    padding: 6px;
  }
  .folha {
    min-width: 0;
    padding: 14px 16px 18px;
    border-radius: calc(var(--r-g) - 5px);
    background: #fff;
    box-shadow: var(--sombra-p);
  }
  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 14px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--linha);
  }
  header p {
    min-width: 0;
    text-align: right;
  }
  header b,
  header small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12px;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(74px, 1fr));
    gap: 10px;
    padding-top: 14px;
  }
  dd {
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.15;
  }
  dt {
    color: var(--tinta-2);
    font-size: 12px;
  }
  h3 {
    margin: 18px 0 8px;
    font-size: 13px;
  }
  .dias {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(108px, 1fr));
    gap: 10px;
  }
  .dia ol {
    display: grid;
    gap: 4px;
    margin-top: 6px;
  }
  .dia small b {
    color: var(--tinta);
  }
  .mais {
    display: block;
    padding-top: 5px;
  }
  /* Tracejado é promessa. Quando entra de verdade, o traço fecha. */
  li {
    min-width: 0;
    border: 1px dashed var(--linha-forte);
    border-radius: 6px;
    font-size: 12px;
    transition: border-color 400ms, background-color 400ms;
  }
  .dia li {
    display: grid;
    padding: 4px 7px 5px 9px;
    border-left: 3px solid var(--p);
  }
  .dia li span {
    color: var(--tinta-2);
    font-size: 11px;
  }
  .entrou {
    border-style: solid;
  }
  .dia .entrou {
    background: color-mix(in srgb, var(--p) 8%, #fff);
  }
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  ul li {
    max-width: 100%;
    padding: 4px 9px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  ul .entrou {
    background: var(--nevoa);
  }
  ul .resto {
    border-color: transparent;
    color: var(--tinta-2);
  }
  .vago {
    height: 116px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r);
  }
  .baixo {
    height: 62px;
  }
  .cai {
    animation: pousa 520ms var(--curva) calc(var(--i) * 45ms) backwards;
  }
  @keyframes pousa {
    from {
      opacity: 0;
      transform: translateY(-26px) scale(1.04);
    }
  }
</style>
