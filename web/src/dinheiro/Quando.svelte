<script lang="ts">
  import { alta, diaCurto, diaDaSemana, SEMANA } from '../nucleo/tempo';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Dia } from '../nucleo/tipos';
  import Chips from './Chips.svelte';

  /** Um dia: os prováveis à mão, e o calendário do aparelho para o resto. `''` é nenhum dia. */
  interface Props { nome: string; opcoes: { v: Dia | ''; t: string }[]; valor: Dia | '' | null; onmuda: (d: Dia | '') => void; min?: Dia | undefined; max?: Dia | undefined }
  const { nome, opcoes, valor, onmuda, min, max }: Props = $props();
  const id = $props.id();
  const fora = $derived(valor !== null && !opcoes.some((o) => o.v === valor));
  let outro = $state(false);
  const aberto = $derived(outro || fora);
  const todas = $derived([...opcoes, { v: 'outro', t: fora && valor ? `${alta(SEMANA[diaDaSemana(valor)]!)}, ${diaCurto(valor)}` : 'Outro dia' }]);
</script>

<div class="quando">
  <Chips {nome} opcoes={todas} valor={aberto ? 'outro' : valor} onmuda={(v) => { outro = v === 'outro'; if (!outro) onmuda(v); }} />
  {#if aberto}<label class="sobe"><span class="so-leitor">{nome}: outro dia</span><input {id} class="entrada" type="date" min={min ?? undefined} max={max ?? undefined} value={valor || sessao.hoje} onchange={(e) => e.currentTarget.value && onmuda(e.currentTarget.value)} /></label>{/if}
</div>

<style>
  .quando {
    display: grid;
    gap: 8px;
  }
  label {
    max-width: 220px;
  }
</style>
