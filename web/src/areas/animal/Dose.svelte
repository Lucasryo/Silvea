<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { partes } from '../../nucleo/tempo';
  import { escreve, leNumero } from '../numero';
  import { faltaOuFaz } from '../tempo';
  import type { Animal } from '../tipos';
  import { doNome, leMg, principios } from './miligramas';

  /** A conta da dose, com a conta escrita. Os números são de quem receita: aqui ninguém sugere dose. */
  const { paciente, remedio, unidade, onusa }: { paciente: string; remedio: string; unidade: string; onusa: (dose: string) => void } = $props();
  interface Conta { mg: number; ml?: number | null; comprimidos?: number | null; conta: string }
  const id = $props.id();
  let peso = $state('');
  let em = $state('');
  let dose = $state('');
  /** O que o nome do remédio já diz: "100 mg/ml", "500 mg", "1.200 mg". */
  // svelte-ignore state_referenced_locally
  let tem = $state(doNome(remedio, ['ml', 'gota'].includes(unidade)));
  /** Mais de um princípio: a tela mostra cada número com o nome, e a pessoa diz de qual é a dose. */
  // svelte-ignore state_referenced_locally
  const quais = principios(remedio, ['ml', 'gota'].includes(unidade)) ?? [];
  let qual = $state(-1);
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
    const p = leNumero(peso), d = leNumero(dose), c = leMg(tem), v = ++n;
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
  function escolhe(i: number): void {
    qual = i;
    tem = quais[i]!.mg;
    // O resultado do outro princípio sai na hora: ninguém usa a conta de antes sem querer.
    n++;
    r = null;
    logo();
  }
  function anda(e: KeyboardEvent): void {
    const passo = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (!passo) return;
    e.preventDefault();
    const bs = [...(e.currentTarget as HTMLElement).querySelectorAll('button')];
    const i = (bs.indexOf(e.target as HTMLButtonElement) + passo + bs.length) % bs.length;
    bs[i]!.focus();
    escolhe(i);
  }
  const vai = $derived(typeof r?.ml === 'number' ? `${escreve(r.ml)} ml` : typeof r?.comprimidos === 'number' ? `${escreve(r.comprimidos)} ${r.comprimidos > 1 ? 'comprimidos' : 'comprimido'}` : '');
</script>

{#if !aberta}<button class="bt solto abre" onclick={() => (aberta = true)}>Fazer a conta pelo peso{peso ? `, ${peso} kg` : ''}</button>
{:else}
  <div class="conta surge" role="group" aria-label="Conta da dose pelo peso">
    <div class="q">
      <label class="campo"><span>Peso, kg</span><input class="entrada" inputmode="decimal" autocomplete="off" bind:value={peso} oninput={() => { em = ''; logo(); }} />{#if em}<small>pesado {em}</small>{/if}</label>
      <label class="campo"><span>Dose, mg/kg</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" inputmode="decimal" autocomplete="off" autofocus bind:value={dose} oninput={logo} /></label>
      <label class="campo"><span>{liquido ? 'Tem, mg/ml' : 'Comprimido, mg'}</span><input class="entrada" inputmode="decimal" autocomplete="off" bind:value={tem} oninput={() => { qual = -1; logo(); }} onkeydown={(e) => { if (e.key === 'Enter' && vai) { e.preventDefault(); onusa(vai); } }} />{#if quais.length && tem}<small>{qual < 0 ? 'escrito por você' : quais[qual]!.nome}</small>{/if}</label>
    </div>
    {#if quais.length}
      <div class="quais" role="radiogroup" aria-labelledby="{id}-q" tabindex="-1" onkeydown={anda}>
        <span id="{id}-q">A dose é de qual princípio?</span>
        {#each quais as q, i (i)}<button type="button" class="pilula" role="radio" aria-checked={i === qual} tabindex={i === Math.max(qual, 0) ? 0 : -1} onclick={() => escolhe(i)}>{q.nome} {q.mg} {liquido ? 'mg/ml' : 'mg'}</button>{/each}
        {#if quais.some((q) => !q.nome)}<small>O nome não diz de qual princípio é cada número. Confira na caixa.</small>{/if}
      </div>
    {/if}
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
  .quais {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .quais span,
  .quais small {
    flex-basis: 100%;
  }
  .quais span {
    font-size: 13px;
    font-weight: 500;
  }
  /* Nome comprido quebra a linha em vez de passar da borda no celular. */
  .quais button {
    max-width: 100%;
    white-space: normal;
    text-align: left;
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
