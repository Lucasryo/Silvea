<script lang="ts">
  import { onMount } from 'svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { recado } from '../nucleo/api';
  import { cento, leCento, parteDe, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Centavos } from '../nucleo/tipos';
  import { combina, combinadas, daForma, deUma, ondeVale, vezes, type Combinada } from './taxas';

  /** O que a maquininha tira desta venda. A clínica diz uma vez, e daí em diante já vem pronto. `null` é "ninguém disse". */
  interface Props { forma: string; valor: Centavos; taxa: Centavos | null; onmuda: (v: Centavos | null) => void }
  const { forma, valor, taxa, onmuda }: Props = $props();
  const id = $props.id();
  let todas = $state.raw<Combinada[]>([]);
  // svelte-ignore state_referenced_locally
  let qual = $state<string>(taxa === null ? '' : 'outra');
  /** Quem sabe a porcentagem não precisa fazer a conta. */
  let emCento = $state(false);
  let texto = $state('');
  let erro = $state('');
  let indo = $state(false);
  const faixas = $derived(daForma(todas, forma));
  const chave = (c: Combinada): string => String(c.de);
  const lida = $derived(leCento(texto));
  const parte = $derived(faixas.find((c) => chave(c) === qual)?.taxa ?? (emCento ? lida : undefined));
  const digita = $derived(!faixas.length || qual === 'outra');
  const passou = $derived(taxa !== null && taxa > valor);
  /** Quanto isto dá do valor, para guardar como a combinada. */
  const media = $derived(parte ?? (taxa && valor ? Math.round((taxa * 10_000) / valor) : 0));
  const aprende = $derived(!faixas.length && Boolean(taxa) && !passou && media > 0 && media <= 5000 && forma !== 'boleto' && sessao.pode('EditarFinanceiro'));

  onMount(() => {
    void combinadas().then((v) => {
      todas = v;
      const c = deUma(v, forma);
      if (c && qual === '' && taxa === null) qual = chave(c);
    });
  });
  // Com porcentagem, a taxa acompanha o valor. Em reais, fica o que a pessoa escreveu.
  $effect(() => {
    if (parte === undefined) return;
    const v = parte === null ? null : parteDe(valor, parte);
    if (v !== taxa) onmuda(v);
  });
  async function guarda(): Promise<void> {
    indo = true;
    erro = '';
    try {
      todas = await combina(forma, media);
      const c = deUma(todas, forma);
      if (c) qual = chave(c);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<div class="taxa sobe">
  {#if faixas.length}<Chips nome="Taxa da maquininha" opcoes={[...faixas.map((c) => ({ v: chave(c), t: `${forma === 'debito' && faixas.length === 1 ? '' : `${vezes(c)}, `}${cento(c.taxa)}` })), { v: 'outra', t: 'Outra' }]} valor={qual || null} onmuda={(q) => { qual = q; if (q === 'outra') { emCento = false; onmuda(null); } }} />{/if}
  {#if digita}
    {#if emCento}
      <div class="campo"><label for={id} class={{ 'so-leitor': faixas.length > 0 }}>Taxa da maquininha, em %</label><input {id} class="entrada" inputmode="decimal" autocomplete="off" maxlength="6" placeholder="3,19" aria-invalid={texto.trim() && lida === null ? 'true' : undefined} bind:value={texto} />{#if texto.trim() && lida === null}<p class="erro" role="alert">Escreva só o número, como 3,19.</p>{/if}</div>
    {:else}<CampoReais rotulo={forma === 'boleto' ? 'Taxa do boleto' : 'Taxa da maquininha'} escondido={faixas.length > 0} valor={taxa} vazio="" onmuda={onmuda} />{/if}
    <button type="button" class="bt link" onclick={() => { emCento = !emCento; texto = ''; onmuda(null); }}>{emCento ? 'Escrever em reais' : 'Escrever em porcentagem'}</button>
  {/if}
  <p class={passou ? 'erro' : 'miudo'} role="status">{#if passou}A taxa passou do valor.{:else if taxa}Ficam {reais(valor - taxa)} para a clínica.{:else if taxa === 0}Sem taxa: fica o valor inteiro.{:else if forma === 'boleto'}Está no extrato do banco. Em branco, entra sem taxa.{:else}Está no comprovante da maquininha. Em branco, entra {faixas.length ? 'a combinada' : 'sem taxa, e dá para pôr depois no Caixa'}.{/if}</p>
  {#if aprende}<button type="button" class="bt" disabled={indo} onclick={guarda}>Usar {cento(media)} sempre no {ondeVale(forma)}</button>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</div>

<style>
  .taxa {
    display: grid;
    gap: 8px;
    justify-items: start;
  }
  .taxa > :global(.campo) {
    width: 100%;
  }
</style>
