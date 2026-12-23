<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { rota } from '../nucleo/rota.svelte';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import { Catalogo } from '../salas/catalogo.svelte';
  import Lista from '../salas/Lista.svelte';
  import QuemOnde from '../salas/QuemOnde.svelte';

  /** Onde se atende e por que não aconteceu. Tudo se escreve no lugar e nada se apaga. */
  const c = new Catalogo();
  onMount(() => c.liga());
  const ABAS = [{ v: 'salas', t: 'Salas e aparelhos' }, { v: 'motivos', t: 'Motivos' }] as const;
  type Aba = (typeof ABAS)[number]['v'];
  const aba = $derived<Aba>(ABAS.find((a) => a.v === rota.pedacos[1])?.v ?? 'salas');
  // O que se marca e quanto custa mudou de casa. Endereço antigo continua valendo.
  $effect(() => {
    if (rota.pedacos[1] === 'atendimentos') rota.vai('/servicos', true);
  });
</script>

<Faixa>
  <Abas nome="O que arrumar" opcoes={[...ABAS]} valor={aba} onmuda={(a) => rota.vai(`/salas/${a}`, true)} naFaixa />
</Faixa>
<div class="pagina">
  {#if c.erro}<p class="erro" role="alert">{c.erro} <button class="bt link" onclick={() => c.busca()}>Tentar de novo</button></p>
  {:else if !c.v}<Osso n={6} />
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
      <Lista {c} q="motivos" uso="cancelamento" titulo="Por que cancelou" sub="Aparecem ao cancelar um horário" um="Motivo novo de cancelar" dica="Outro motivo" vazio="Nenhum. A pessoa escreve o motivo à mão." sugere={[`O ${pal.dono} pediu`, `O ${pal.dono} quer outro dia`, 'Quem atende não pode vir', 'Convênio não autorizou', 'Marcado por engano']} />
      <Lista {c} q="motivos" uso="falta" titulo="Por que faltou" sub="Aparecem ao marcar uma falta" um="Motivo novo de faltar" dica="Outro motivo" vazio="Nenhum. A falta fica sem motivo." sugere={['Não avisou', 'Avisou em cima da hora', 'Não conseguiu chegar']} />
    </div>
  {/if}
</div>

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
