<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { busca, le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao, hora, horaDe, instante, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Dia, Id, Instante } from '../nucleo/tipos';
  import { agenda } from './estado.svelte';

  /**
   * O encaixe antes de acontecer: o dia numa linha, quem espera a mais por causa dele e os pontos em que ele pesa
   * menos. Tocar num ponto leva o encaixe para lá.
   */
  export interface Conta { pode: boolean; acima: boolean }
  interface Ponto { inicio: Instante; atraso_min: number; espera_min: number }
  interface Leitura { espera_min: number; maior_atraso_min: number; atrasados: { id: Id; paciente: string; inicio: Instante; atraso_min: number }[]; teto: number | null; encaixes: number; melhores: Ponto[] }
  interface Props { prof: Id; tipo: Id; dur: number; dia: Dia; min: number; sem?: Id; onmin: (min: number) => void; onconta: (c: Conta) => void }
  const { prof, tipo, dur, dia, min, sem, onmin, onconta }: Props = $props();

  let r = $state.raw<Leitura | null>(null);
  let falhou = $state(false);
  let acima = $state(false);
  const inicio = $derived(instante(dia, min, sessao.fuso));
  /** Outra recepção mexeu no dia: a conta de quem espera é outra. */
  const doDia = $derived(agenda.doDia(dia).filter((c) => c.profissional_id === prof && c.situacao !== 'faltou' && c.id !== sem));
  const mudou = $derived(doDia.map((c) => `${c.id}${c.versao}`).join());

  $effect(() => {
    void mudou;
    const q = busca({ profissional_id: prof, tipo_id: tipo, inicio, duracao_min: dur, sem });
    let vale = true;
    const t = setTimeout(() => {
      le<Leitura>(`/agenda/encaixe${q}`).then((x) => { if (vale) { r = x; falhou = false; } }, () => { if (vale) falhou = true; });
    }, 160);
    return () => {
      vale = false;
      clearTimeout(t);
    };
  });
  const cheio = $derived(Boolean(r && r.teto !== null && r.encaixes >= r.teto));
  $effect(() => onconta({ pode: !cheio || acima, acima: cheio && acima }));
  const curto = $derived(agenda.prof(prof)?.curto ?? '');
  const nesse = $derived(r?.atrasados.length ? `${r.atrasados.length === 1 ? `${primeiro(r.atrasados[0]!.paciente)} espera` : `${r.atrasados.length} ${pal.pessoas} esperam`} até ${duracao(r.maior_atraso_min)} a mais` : 'Ninguém espera a mais');
  const pesa = (p: Ponto): string => (p.atraso_min + p.espera_min ? `${p.atraso_min + p.espera_min} min de espera` : 'ninguém espera');

  // O dia numa linha: do primeiro ao último horário, com o encaixe dentro.
  const minDe = (i: Instante): number => partes(i, sessao.fuso).min;
  const faixa = $derived.by(() => {
    const pontas = [...doDia.flatMap((c) => [minDe(c.inicio), minDe(c.fim) || 1440]), min, min + dur];
    const de = Math.min(...pontas);
    const ate = Math.max(...pontas) + (r?.maior_atraso_min ?? 0);
    return { de, tam: Math.max(60, ate - de) };
  });
  const lugar = (de: number, tam: number): string => `left:${((de - faixa.de) / faixa.tam) * 100}%;width:${(tam / faixa.tam) * 100}%`;
</script>

<section class="encaixe sobe" aria-label="Encaixe">
  <div class="trilho" aria-hidden="true">
    {#each doDia as c (c.id)}
      {const a = $derived(r?.atrasados.find((x) => x.id === c.id)?.atraso_min ?? 0)}
      <i class={{ tarde: a }} style={lugar(minDe(c.inicio) + a, (Date.parse(c.fim) - Date.parse(c.inicio)) / 60_000)}></i>
    {/each}
    <i class="novo" style={lugar(min + (r?.espera_min ?? 0), dur)}></i>
  </div>
  {#if r}
    <p class="frase" role="status"><b>{nesse}</b>{r.espera_min ? `. Quem entra espera ${duracao(r.espera_min)}` : ''}.</p>
    {#if r.atrasados.length}
      <ul>{#each r.atrasados.slice(0, 4) as a (a.id)}<li><span class="cresce corta">{a.paciente}</span><small>{horaDe(a.inicio, sessao.fuso)} vira {hora(minDe(a.inicio) + a.atraso_min)}</small><b>{a.atraso_min} min</b></li>{/each}</ul>
      {#if r.atrasados.length > 4}<p class="miudo">E mais {plural(r.atrasados.length - 4, pal.pessoa, pal.pessoas)}.</p>{/if}
    {/if}
    {#if r.melhores.some((p) => minDe(p.inicio) !== min)}
      <p class="rotulo">Onde pesa menos</p>
      <div class="pontos" role="group" aria-label="Onde pesa menos">
        {#each r.melhores as p (p.inicio)}<button type="button" class="pilula" aria-pressed={minDe(p.inicio) === min} onclick={() => onmin(minDe(p.inicio))}><b>{horaDe(p.inicio, sessao.fuso)}</b><small>{pesa(p)}</small></button>{/each}
      </div>
    {/if}
    {#if r.teto !== null}
      <p class={['teto', { cheio }]}>{r.teto === 0 ? `${curto} não recebe encaixe.` : cheio ? `${curto} já tem ${plural(r.encaixes, 'encaixe', 'encaixes')} neste dia, que é o limite.` : `${r.encaixes} de ${plural(r.teto, 'encaixe', 'encaixes')} neste dia com ${curto}.`}</p>
      {#if cheio && sessao.pode('GerenciarEquipe')}<label class="acima"><input type="checkbox" bind:checked={acima} /><span>Passar do limite desta vez</span></label>{/if}
    {/if}
  {:else if falhou}<p class="miudo">Não deu para calcular quem espera agora. O encaixe continua podendo.</p>
  {:else}<p class="miudo" role="status">Vendo quem espera</p>{/if}
</section>

<style>
  .encaixe {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .trilho {
    position: relative;
    height: 22px;
    border-radius: 5px;
    background: var(--linha);
    overflow: hidden;
  }
  .trilho i {
    position: absolute;
    inset-block: 3px;
    box-sizing: border-box;
    border-radius: 3px;
    border-right: 1px solid var(--linha);
    background: var(--tinta-3);
    transition: left 420ms var(--curva), width 420ms var(--curva), background-color 240ms;
  }
  .trilho .tarde {
    background: var(--atencao);
  }
  .trilho .novo {
    inset-block: 0;
    background: var(--ambar);
    border: 1px solid var(--papel);
  }
  .frase b {
    font-weight: 600;
  }
  li {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 5px 0;
    border-top: 1px solid var(--linha);
    font-size: 13px;
  }
  li small {
    color: var(--tinta-2);
  }
  li b {
    color: var(--atencao);
    font-weight: 600;
    white-space: nowrap;
  }
  .pontos {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }
  .pontos .pilula {
    display: grid;
    align-content: center;
    min-height: 48px;
    padding: 4px 8px;
    background: var(--papel);
    text-align: left;
    white-space: normal;
    line-height: 1.25;
  }
  .pontos .pilula[aria-pressed='true'] {
    background: var(--suave);
  }
  .pontos small {
    color: var(--tinta-2);
    font-size: 12px;
  }
  .teto {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .cheio {
    color: var(--atencao);
    font-weight: 550;
  }
  .acima {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    font-size: 13px;
  }
</style>
