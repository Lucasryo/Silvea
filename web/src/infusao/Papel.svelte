<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, horaDe, idadeDe, partes } from '../nucleo/tempo';
  import { semAlergia } from '../atendimento/alergia';
  import type { Clinica, Infusao, Instante, ItemInfusao, Perguntada } from '../nucleo/tipos';
  import Logo from '../pecas/Logo.svelte';
  import { gotas, horarios, preparo, valeDe } from './conta';

  /** A prévia da folha, enquanto se escreve. A de verdade é o PDF do servidor. */
  interface Props { d: Infusao; itens: ItemInfusao[]; inicio: Instante | null; indicacao: string; orientacao: string; alergias: string[]; perguntada: Perguntada | null; clinica: Clinica }
  const { d, itens, inicio, indicacao, orientacao, alergias, perguntada, clinica }: Props = $props();
  const dia = $derived(partes(d.assinada_em ?? inicio ?? sessao.agora, sessao.fuso).dia);
  const h = $derived(horarios(inicio, itens));
  const hora = (q: number | string): string => horaDe(q, sessao.fuso);
</script>

<article class="folha sempre-claro" aria-label="Folha de infusão">
  <header><Logo t={18} /><b>{clinica.nome}</b><span>{diaCheio(dia)}</span></header>
  <h3>Prescrição de infusão, uso interno</h3>
  <p><b>{d.paciente.nome}</b>{d.paciente.nascimento ? `, ${idadeDe(d.paciente, dia)}` : ''}{#if d.poltrona}, poltrona {d.poltrona}{/if}</p>
  {#if indicacao}<p>Indicação: {indicacao}</p>{/if}
  <p class={['al', { tem: alergias.length }]}>{alergias.length ? `Alergia a ${alergias.join(', ')}` : semAlergia(perguntada)}</p>
  <ol>
    {#each itens as i, k (i.id)}
      {const c = $derived(valeDe(i.id, d.checagens))}
      {const a = $derived(d.avisos.find((x) => x.item === k && x.justificativa))}
      <li>
        <span class="n">{k + 1}</span>
        <span class="cresce"><b>{i.medicamento} {i.dose}</b><small>{preparo(i)}{i.minutos && i.via === 'ev' ? `, ${i.minutos} min` : ''}{gotas(i) ? `, ${gotas(i)} gotas/min` : ''}</small>{#if i.observacao}<small>{i.observacao}</small>{/if}{#if a}<small>Alergia, mantido porque: {a.justificativa}</small>{/if}{#if c?.motivo}<small>{c.tipo === 'feito' ? 'Dado antes da prescrição' : 'Não feito'}: {c.motivo}</small>{/if}</span>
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
    background: var(--papel);
    font-size: 12px;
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
    font-size: 14px;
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
    border: 1px solid var(--fio-3, #9b9da1);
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
</style>
