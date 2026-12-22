<script lang="ts">
  import { onMount } from 'svelte';
  import { rota } from '../nucleo/rota.svelte';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import { Catalogo } from '../salas/catalogo.svelte';
  import Lista from '../salas/Lista.svelte';
  import NovoTipo from '../salas/NovoTipo.svelte';
  import QuemOnde from '../salas/QuemOnde.svelte';
  import Tipos from '../salas/Tipos.svelte';

  /** O que se marca, onde se atende e por que não aconteceu. Tudo se escreve no lugar e nada se apaga. */
  const c = new Catalogo();
  onMount(() => c.liga());
  const ABAS = [{ v: 'atendimentos', t: 'Atendimentos' }, { v: 'salas', t: 'Salas e aparelhos' }, { v: 'motivos', t: 'Motivos' }] as const;
  type Aba = (typeof ABAS)[number]['v'];
  const aba = $derived<Aba>(ABAS.find((a) => a.v === rota.pedacos[1])?.v ?? 'atendimentos');
  let pop = $state<Origem | null>(null);
  let novo = $state<Id | null>(null);
</script>

<Faixa>
  <Abas nome="O que arrumar" opcoes={[...ABAS]} valor={aba} onmuda={(a) => rota.vai(`/salas/${a}`, true)} naFaixa />
  <span class="cresce"></span>
  {#if aba === 'atendimentos'}<button class="bt tinta" disabled={!c.v} onclick={(e) => (pop = origemDe(e))}><Icone nome="mais" t={16} />Atendimento novo</button>{/if}
</Faixa>
<div class="pagina">
  {#if c.erro}<p class="erro" role="alert">{c.erro} <button class="bt link" onclick={() => c.busca()}>Tentar de novo</button></p>
  {:else if !c.v}<Osso n={6} />
  {:else if aba === 'atendimentos'}<Tipos {c} {novo} />
  {:else if aba === 'salas'}
    <div class="duas">
      <div class="pilha">
        <Lista {c} q="salas" titulo="Salas" sub="Uma coluna cada, quando a agenda é vista por sala" um="Nome da sala nova" dica="Outra sala" vazio="Nenhuma sala ainda." minimo={1} porque="A agenda precisa de pelo menos uma" />
        <Lista {c} q="equipamentos" titulo="Aparelhos" sub="Dois horários não usam o mesmo ao mesmo tempo" um="Nome do aparelho novo" dica="Outro aparelho" vazio="Nenhum. Se um aparelho é dividido entre salas, ponha aqui." />
      </div>
      <QuemOnde salas={c.em('salas')} />
    </div>
  {:else}
    <div class="duas">
      <Lista {c} q="motivos" uso="cancelamento" titulo="Por que cancelou" sub="Aparecem ao cancelar um horário" um="Motivo novo de cancelar" dica="Outro motivo" vazio="Nenhum. A pessoa escreve o motivo à mão." sugere={['O paciente pediu', 'O paciente quer outro dia', 'Quem atende não pode vir', 'Convênio não autorizou', 'Marcado por engano']} />
      <Lista {c} q="motivos" uso="falta" titulo="Por que faltou" sub="Aparecem ao marcar uma falta" um="Motivo novo de faltar" dica="Outro motivo" vazio="Nenhum. A falta fica sem motivo." sugere={['Não avisou', 'Avisou em cima da hora', 'Não conseguiu chegar']} />
    </div>
  {/if}
</div>
{#if pop}<NovoTipo {c} de={pop} onfecha={() => (pop = null)} onpronto={(id) => (novo = id)} />{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 20px;
    align-items: start;
    max-width: 1080px;
  }
  @media (max-width: 1100px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
