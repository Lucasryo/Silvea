<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { uuid7 } from '../../nucleo/id';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import { leNumero } from '../numero';
  import { esquece } from './mesa.svelte';
  import type { Alimento } from './tipos';

  /** Do rótulo para a clínica: os números de 100 g e uma medida de casa. O que o rótulo não diz fica em branco, e não vira zero. */
  const { nome: comeco, de, onfecha, onpronto }: { nome: string; de: Origem; onfecha: () => void; onpronto: (a: Alimento) => void } = $props();
  const CAMPOS = [['kcal', 'Caloria, kcal'], ['proteina', 'Proteína, g'], ['carbo', 'Carboidrato, g'], ['gordura', 'Gordura, g'], ['fibra', 'Fibra, g'], ['sodio', 'Sódio, mg']] as const;
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let nome = $state(comeco);
  let porcao = $state('100');
  let v = $state<Record<string, string>>({});
  let medida = $state('');
  let gramas = $state('');
  let erro = $state('');
  let indo = $state(false);
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    const base = leNumero(porcao);
    if (!nome.trim()) return void (erro = 'Escreva o nome.');
    if (!base || Number.isNaN(base)) return void (erro = 'Diga para quantos gramas é a tabela.');
    const por: Record<string, number> = {};
    for (const [k, n] of CAMPOS) {
      const x = leNumero(v[k] ?? '');
      if (Number.isNaN(x)) return void (erro = `${n.split(',')[0]}: só número.`);
      if (x !== null) por[k] = Math.round((x * 100 * 100) / base) / 100;
    }
    if (por['kcal'] === undefined) return void (erro = 'A caloria é o mínimo para o plano somar.');
    const g = leNumero(gramas);
    if (medida.trim() && (!g || Number.isNaN(g))) return void (erro = `Quanto pesa ${medida.trim()}?`);
    indo = true;
    try {
      const a = await pede<Alimento>('POST', '/alimentos', { id, nome: nome.trim(), por_100g: por, medidas: medida.trim() ? [{ nome: medida.trim(), gramas: g }] : [] }, { repete: true });
      esquece();
      fecha();
      onpronto(a);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="prato" titulo="Alimento da clínica" sub="Fica para os próximos planos." {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      <label class="campo"><span>Nome</span><input class="entrada" bind:value={nome} maxlength="120" autocomplete="off" /></label>
      <label class="campo"><span>Os números abaixo são de quantos gramas</span><input class="entrada" inputmode="decimal" bind:value={porcao} data-foco autocomplete="off" /></label>
      <div class="q">{#each CAMPOS as [k, n] (k)}<label class="campo"><span>{n}</span><input class="entrada" inputmode="decimal" bind:value={v[k]} autocomplete="off" /></label>{/each}</div>
      <div class="q dois"><label class="campo"><span>Medida de casa</span><input class="entrada" bind:value={medida} maxlength="40" placeholder="colher de sopa" autocomplete="off" /></label><label class="campo"><span>Pesa, g</span><input class="entrada" inputmode="decimal" bind:value={gramas} autocomplete="off" /></label></div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>Guardar e pôr na refeição</button>
    </form>
  {/snippet}
</Pop>

<style>
  .q {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .dois {
    grid-template-columns: 2fr 1fr;
  }
</style>
