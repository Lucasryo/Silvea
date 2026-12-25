<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { nomeMes, somaMes } from '../dinheiro/mes';
  import type { Direcao } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { centoCheio } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { caiu, faltas, temAntes } from './leitura';
  /** As horas de cada um, da agenda mais vazia à mais cheia. */
  const { d, foco, de, onfecha }: { d: Direcao; foco?: string | undefined; de: Origem; onfecha: () => void } = $props();
  const antes = $derived(nomeMes(somaMes(d.mes, -1)));
  const v = $derived([...d.agenda.profissionais].sort((a, b) => Number(b.id === foco) - Number(a.id === foco) || a.ocupacao - b.ocupacao));
  const horas = (m: number): string => duracao(Math.round(m / 60) * 60);
</script>

<Pop titulo="A agenda de {nomeMes(d.mes)}" sub="{centoCheio(d.agenda.ocupacao)} do tempo aberto teve {pal.um} marcado{d.acabou ? '' : ', até ontem'}{d.agenda.antes.horarios ? `. Em ${antes}, ${centoCheio(d.agenda.antes.ocupacao)}` : ''}." tipo="gaveta" largura={480} {de} {onfecha}>
  {#snippet children()}
    <ul>
      {#each v as p, i (p.id)}
        <li class={['sobe', { foco: p.id === foco }]} style:--i={i}>
          <span class="linha larga"><b>{p.nome}</b><b>{centoCheio(p.ocupacao)}</b></span>
          <Tubo p={p.ocupacao / 10000} marca={temAntes(p) ? p.antes.ocupacao / 10000 : null} cor={caiu(p) ? 'var(--ambar)' : 'var(--cor)'} />
          <small>{horas(p.ocupadas_min)} de {horas(p.abertas_min)} abertas{temAntes(p) ? `, era ${centoCheio(p.antes.ocupacao)}` : ''}. {p.faltas ? `${p.faltas} ${p.faltas === 1 ? 'falta' : 'faltas'} em ${p.horarios} horários, ${centoCheio(faltas(p))}` : `Nenhuma falta em ${p.horarios} horários`}.</small>
        </li>
      {:else}<li class="apoio">Ninguém com agenda aberta neste mês.</li>{/each}
    </ul>
    <p class="miudo">O traço escuro é {antes} no mesmo dia. Quem caiu dez pontos ou mais fica em âmbar.</p>
    {#if sessao.pode('VerAgenda')}<button class="bt todo" onclick={() => rota.vai('/agenda')}>Abrir a agenda</button>{/if}
  {/snippet}
</Pop>

<style>
  ul {
    display: grid;
    gap: 6px;
    margin: 0 -12px 14px;
  }
  li {
    display: grid;
    gap: 7px;
    padding: 12px;
    border-radius: var(--r);
  }
  .foco {
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .todo {
    margin-top: 14px;
  }
</style>
