<script lang="ts">
  import { escreve } from '../../numero';
  import { MEDIDAS, type Medida } from './malha';
  import { ESTIMADO, mudou, NOMES, type Parada } from './paradas';
  import type { Quadro } from './quadro';

  /** As mesmas medidas em texto. Ao comparar, cada volta de fita aparece vista de cima, a de agora sobre a outra. */
  interface Props { p: Parada; ref: Parada | null; q?: Quadro | null; qref?: Quadro | null; altura?: boolean }
  const { p, ref, q = null, qref = null, altura = true }: Props = $props();
  /** Sempre do mais velho para o mais novo, seja qual for o que está na tela: o que mudou se lê numa direção só. */
  const vira = $derived(ref !== null && ref.quando > p.quando);
  const [a, b] = $derived(vira ? [p, ref!] : [ref, p]);
  const linhas = $derived([['peso', 'Peso', 'kg', 2], ...(altura ? [['altura', 'Altura', 'cm', 1] as const] : []), ...MEDIDAS.map((k) => [k, NOMES[k], 'cm', 1] as const)] as [Medida | 'peso' | 'altura', string, string, number][]);
  /** De cima, com a frente da pessoa para baixo, na escala da própria medida. */
  function volta(x: Quadro, k: Medida, escala: number): string {
    const { p: f, centro: c } = x.fita[k];
    const n = f.length / 3;
    return `M${Array.from({ length: n }, (_, i) => {
      const r = (Math.hypot(f[i * 3]! - c[0], f[i * 3 + 1]! - c[1], f[i * 3 + 2]! - c[2]) - 0.0075) * escala;
      const a = (i / n) * Math.PI * 2;
      return `${(Math.sin(a) * r).toFixed(1)} ${(Math.cos(a) * r).toFixed(1)}`;
    }).join('L')}Z`;
  }
  const eh = (k: string): k is Medida => k in NOMES;
  const escala = (k: Medida): number => 34000 / Math.max(q!.fita[k].cm, qref?.fita[k].cm ?? 0);
</script>

<table>
  <caption class="so-leitor">Medidas em {p.nome}{ref ? `, ao lado de ${ref.nome}` : ''}</caption>
  <thead><tr><th scope="col">Medida</th>{#if q}<th scope="col" class="de-cima"><span class="so-leitor">Contorno visto de cima</span></th>{/if}{#if a}<th scope="col">{a.curto}</th>{/if}<th scope="col">{b.curto}</th>{#if ref}<th scope="col">Mudou</th>{/if}</tr></thead>
  <tbody>
    {#each linhas as [k, nome, un, casas] (k)}
      <tr>
        <th scope="row">{nome}<small>{un}</small></th>
        {#if q}<td class="de-cima">{#if k === 'cintura' || k === 'quadril'}<svg viewBox="-90 -75 180 150" aria-hidden="true">{#if qref}<path class="ref" d={volta(qref, k, escala(k))} />{/if}<path class={{ est: !p.v[k] }} d={volta(q, k, escala(k))} /></svg>{/if}</td>{/if}
        {#each a ? [a, b] : [b] as x (x.id)}<td class={{ sim: x === p }}>{#if x.v[k]}{escreve(x.v[k], casas)}{:else}<em>{eh(k) && q ? ESTIMADO[k] : 'sem medida'}</em>{/if}</td>{/each}
        {#if a}<td>{mudou(b.v[k], a.v[k], casas)}</td>{/if}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13.5px;
  }
  th,
  td {
    height: 38px;
    padding: 0 0 0 10px;
    border-top: 1px solid var(--linha);
    font-weight: 400;
    text-align: right;
    white-space: nowrap;
  }
  thead th {
    height: 28px;
    border: 0;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  th:first-child {
    padding: 0;
    text-align: left;
  }
  small,
  em {
    color: var(--tinta-3);
    font-size: 12.5px;
    font-style: normal;
  }
  small {
    margin-left: 5px;
  }
  .sim {
    font-weight: 600;
  }
  .sim em {
    font-weight: 400;
  }
  .de-cima {
    width: 64px;
    padding: 0;
  }
  svg {
    width: 60px;
    height: 50px;
    margin: 0 auto;
  }
  path {
    fill: none;
    stroke: var(--tinta);
    stroke-width: 4;
  }
  .est {
    stroke-dasharray: 9 7;
  }
  .ref {
    fill: var(--linha-forte);
    stroke: var(--tinta-3);
    stroke-width: 2.5;
  }
</style>
