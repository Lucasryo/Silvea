<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { anos, diaCheio, horaDe, idade, partes } from '../nucleo/tempo';
  import type { Clinica, Infusao, Instante, ItemInfusao } from '../nucleo/tipos';
  import Selo from '../pecas/Selo.svelte';
  import { gotas, horarios, preparo, valeDe } from './conta';

  /** A folha A4 da sala. A assinatura e a rubrica são à mão: o PIN só registra aqui dentro. */
  interface Props { d: Infusao; itens: ItemInfusao[]; inicio: Instante | null; indicacao: string; orientacao: string; alergias: string[]; clinica: Clinica; papel?: boolean }
  const { d, itens, inicio, indicacao, orientacao, alergias, clinica, papel = false }: Props = $props();
  const dia = $derived(partes(d.assinada_em ?? inicio ?? sessao.agora, sessao.fuso).dia);
  const h = $derived(horarios(inicio, itens));
  const hora = (q: number | string): string => horaDe(q, sessao.fuso);
</script>

<article class={['folha', { papel }]} aria-label="Folha de infusão">
  <header><Selo {clinica} t={papel ? 44 : 30} /><b>{clinica.nome}</b><span>{diaCheio(dia)}</span></header>
  <h3>Prescrição de infusão, uso interno</h3>
  <p><b>{d.paciente.nome}</b>{d.paciente.nascimento ? `, ${anos(idade(d.paciente.nascimento, dia))}` : ''}{#if d.poltrona}, poltrona {d.poltrona}{/if}</p>
  {#if indicacao}<p>Indicação: {indicacao}</p>{/if}
  <p class={['al', { tem: alergias.length }]}>{alergias.length ? `Alergia a ${alergias.join(', ')}` : 'Nenhuma alergia registrada'}</p>
  <ol>
    {#each itens as i, k (i.id)}
      {const c = $derived(valeDe(i.id, d.checagens))}
      {const a = $derived(d.avisos.find((x) => x.item === k && x.justificativa))}
      <li>
        <span class="n">{k + 1}</span>
        <span class="cresce"><b>{i.medicamento} {i.dose}</b><small>{preparo(i)}{i.minutos && i.via === 'ev' ? `, ${i.minutos} min` : ''}{gotas(i) ? `, ${gotas(i)} gotas/min` : ''}</small>{#if i.observacao}<small>{i.observacao}</small>{/if}{#if a}<small>Alergia, mantido porque: {a.justificativa}</small>{/if}{#if c?.motivo}<small>Não feito: {c.motivo}</small>{/if}</span>
        <b class="hr">{i.se_necessario ? 'Se precisar' : h[k] ? hora(h[k].de) : ''}</b>
        <span class="caixa">{c ? (c.tipo === 'feito' ? hora(c.hora) : 'não') : ''}</span>
      </li>
    {:else}<li class="vazia">Os itens aparecem aqui.</li>{/each}
  </ol>
  {#if orientacao}<p>{orientacao}</p>{/if}
  <footer><div><b>{d.profissional.nome}</b><span>{d.profissional.conselho ?? ''}</span></div><div><b>Enfermagem</b><span>{d.encerrada_por ?? 'nome, registro e assinatura'}</span></div></footer>
  {#if d.situacao === 'suspensa'}<p class="al tem">Suspensa: {d.suspensa_motivo}</p>{/if}
</article>

<style>
  .folha {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 470px;
    padding: 22px;
    border: 1px solid var(--linha-forte);
    border-radius: 5px;
    background: #fff;
    font-size: 12.5px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-bottom: 12px;
    border-bottom: 2px solid var(--cor);
  }
  header b {
    flex: 1;
    font-size: 15px;
    color: var(--link);
  }
  b {
    font-weight: 600;
  }
  .al {
    padding: 6px 10px;
    border: 1px solid var(--linha-forte);
    border-radius: 7px;
  }
  .al.tem {
    border-color: var(--critico);
    color: var(--critico);
    font-weight: 600;
  }
  ol {
    border-top: 1px solid var(--cor);
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    border-bottom: 1px solid var(--linha-forte);
    break-inside: avoid;
  }
  li small {
    display: block;
    font-size: 0.92em;
    color: var(--tinta-2);
  }
  .n {
    width: 1em;
    flex: none;
  }
  .hr {
    white-space: nowrap;
  }
  .caixa {
    display: grid;
    place-items: center;
    min-width: 4.4em;
    height: 2.4em;
    flex: none;
    border: 1px solid #a9a498;
    border-radius: 4px;
    font-weight: 600;
  }
  .vazia {
    color: var(--tinta-3);
  }
  footer {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 18px;
    margin-top: auto;
    padding-top: 46px;
  }
  footer div {
    padding-top: 5px;
    border-top: 1px solid var(--tinta);
  }
  footer b,
  footer span {
    display: block;
  }
  .papel {
    min-height: 262mm;
    padding: 0;
    border: 0;
    font-size: 11.5pt;
  }
</style>
