<script lang="ts">
  import Quando from '../dinheiro/Quando.svelte';
  import { mesDe, ultimoDia } from '../dinheiro/mes';
  import type { Regra } from '../dinheiro/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  const { r, nome, de, onfecha, onmudou }: { r: Regra; nome: string; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  let ate = $state<Dia>(sessao.hoje);
  let erro = $state('');
  let indo = $state(false);
  async function vai(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', `/repasses/regras/${r.id}/encerrar`, { ate }, { repete: true });
      fecha();
      onmudou();
      avisos.mostra(`Regra vale até ${diaCheio(ate)}`);
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

<Pop titulo="Encerrar esta regra?" sub="{nome}. Regra não se muda: esta acaba, e outra pode começar." {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <Quando nome="Último dia em que vale" min={r.de} opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: ultimoDia(mesDe(sessao.hoje)), t: 'Fim do mês' }]} valor={ate} onmuda={(d) => d && (ate = d)} />
      <p class="apoio">O que foi atendido até esse dia continua com ela. Depois, vale a próxima que servir. Se nenhuma servir, o mês não fecha.</p>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo} onclick={() => vai(fecha)}>Encerrar em {diaCheio(ate)}</button>
    </div>
  {/snippet}
</Pop>
