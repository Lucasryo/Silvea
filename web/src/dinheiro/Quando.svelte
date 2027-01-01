<script lang="ts">
  import { alta, diaCurto, diaDaSemana, SEMANA } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import Calendario from '../pecas/novas/Calendario.svelte';
  import Chips from './Chips.svelte';

  /** Um dia: os prováveis à mão, e o calendário para o resto. `''` é nenhum dia. */
  interface Props { nome: string; opcoes: { v: Dia | ''; t: string }[]; valor: Dia | '' | null; onmuda: (d: Dia | '') => void; min?: Dia | undefined; max?: Dia | undefined }
  const { nome, opcoes: pedidas, valor, onmuda, min, max }: Props = $props();
  /** No dia 1º, "Hoje" e "Começo do mês" são o mesmo dia; no último, "Hoje" e "Fim do mês". Fica o primeiro dos dois. */
  const opcoes = $derived(pedidas.filter((o, i) => pedidas.findIndex((x) => x.v === o.v) === i));
  const fora = $derived(valor !== null && !opcoes.some((o) => o.v === valor));
  let outro = $state(false);
  const aberto = $derived(outro || fora);
  const todas = $derived([...opcoes, { v: 'outro', t: fora && valor ? `${alta(SEMANA[diaDaSemana(valor)]!)}, ${diaCurto(valor)}` : 'Outro dia' }]);
</script>

<div class="quando">
  <Chips {nome} opcoes={todas} valor={aberto ? 'outro' : valor} onmuda={(v) => { outro = v === 'outro'; if (!outro) onmuda(v); }} />
  {#if aberto}<div class="sobe cal"><Calendario dia={valor || null} min={min ?? undefined} max={max ?? undefined} onescolhe={onmuda} /></div>{/if}
</div>

<style>
  .quando {
    display: grid;
    gap: 8px;
  }
  .cal {
    max-width: 300px;
    padding: 8px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
</style>
