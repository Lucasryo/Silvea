<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { partes } from '../../nucleo/tempo';
  import { escreve, leNumero } from '../numero';
  import { faltaOuFaz } from '../tempo';
  import type { Animal } from '../tipos';

  /** A conta da dose, com a conta escrita. Os números são de quem receita: aqui ninguém sugere dose. */
  const { paciente, remedio, unidade, onusa }: { paciente: string; remedio: string; unidade: string; onusa: (dose: string) => void } = $props();
  interface Conta { mg: number; ml?: number | null; comprimidos?: number | null; conta: string }
  let peso = $state('');
  let em = $state('');
  let dose = $state('');
  /** O que o nome do remédio já diz: "100 mg/ml", "500 mg". */
  // svelte-ignore state_referenced_locally
  let tem = $state((['ml', 'gota'].includes(unidade) ? /(\d+(?:,\d+)?)\s*mg\/ml/i : /(\d+(?:,\d+)?)\s*mg(?!\/)/i).exec(remedio)?.[1] ?? '');
  let r = $state.raw<Conta | null>(null);
  let erro = $state('');
  let aberta = $state(false);
  let n = 0;
  const liquido = $derived(['ml', 'gota'].includes(unidade));
  onMount(() => void le<Animal>(`/pacientes/${paciente}/animal`).then((a) => {
    if (!a.peso) return;
    peso = escreve(a.peso.kg);
    em = faltaOuFaz(partes(a.peso.em, sessao.fuso).dia, sessao.hoje);
  }, () => {}));
  async function conta(): Promise<void> {
    const p = leNumero(peso), d = leNumero(dose), c = leNumero(tem), v = ++n;
    if (!p || !d || Number.isNaN(p) || Number.isNaN(d) || Number.isNaN(c)) return void (r = null);
    try {
      const x = await pede<Conta>('POST', '/doses', { peso_kg: p, dose_mg_kg: d, ...(c && (liquido ? { concentracao_mg_ml: c } : { mg_por_comprimido: c })) });
      if (v === n) (r = x), (erro = '');
    } catch (e) {
      if (v === n) (erro = recado(e)), (r = null);
    }
  }
  let t: ReturnType<typeof setTimeout>;
  const logo = (): void => {
    clearTimeout(t);
    t = setTimeout(() => void conta(), 180);
  };
  const vai = $derived(typeof r?.ml === 'number' ? `${escreve(r.ml)} ml` : typeof r?.comprimidos === 'number' ? `${escreve(r.comprimidos)} ${r.comprimidos > 1 ? 'comprimidos' : 'comprimido'}` : '');
</script>

{#if !aberta}<button class="bt solto abre" onclick={() => (aberta = true)}>Fazer a conta pelo peso{peso ? `, ${peso} kg` : ''}</button>
{:else}
  <div class="conta surge" role="group" aria-label="Conta da dose pelo peso">
    <div class="q">
      <label class="campo"><span>Peso, kg</span><input class="entrada" inputmode="decimal" autocomplete="off" bind:value={peso} oninput={() => { em = ''; logo(); }} />{#if em}<small>pesado {em}</small>{/if}</label>
      <label class="campo"><span>Dose, mg/kg</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" inputmode="decimal" autocomplete="off" autofocus bind:value={dose} oninput={logo} /></label>
      <label class="campo"><span>{liquido ? 'Tem, mg/ml' : 'Comprimido, mg'}</span><input class="entrada" inputmode="decimal" autocomplete="off" bind:value={tem} oninput={logo} onkeydown={(e) => { if (e.key === 'Enter' && vai) { e.preventDefault(); onusa(vai); } }} /></label>
    </div>
    {#if erro}<p class="erro" role="alert">{erro}</p>{:else if r}<p class="sai" role="status"><span class="cresce"><b>{vai || `${escreve(r.mg)} mg`}</b><small>{r.conta}</small></span>{#if vai}<button class="bt" onclick={() => onusa(vai)}>Usar {vai}</button>{/if}</p>{:else}<p class="miudo">Você escreve a dose, a tela só multiplica.</p>{/if}
  </div>
{/if}

<style>
  .abre {
    justify-self: start;
    margin-left: -10px;
  }
  .conta {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .q {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    align-items: start;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .sai {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  b {
    font-size: 17px;
    font-weight: 600;
  }
</style>
