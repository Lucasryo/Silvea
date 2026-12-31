<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import PorQue from '../dinheiro/PorQue.svelte';
  import type { Forma, Lancamento } from '../dinheiro/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Centavos } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { confereAcerto, pedidoDoAcerto, valores, type Parte } from './acerto';
  import { formaDe, FORMAS, temTaxa } from './rio';
  import Taxa from './Taxa.svelte';

  /** O dinheiro entrou, só que contado errado: outra forma, sem a taxa, ou em mais de uma forma. O valor recebido não muda. */
  const { l, de, onfecha, onmudou }: { l: Lancamento; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const entra = $derived(l.tipo === 'entrada');
  // svelte-ignore state_referenced_locally
  let partes = $state<Parte[]>([{ forma: l.forma, valor: null, taxa: l.taxa || null }]);
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  const divide = $derived(partes.length > 1);
  const divisivel = $derived(!l.parte_de && !l.devolvido && !l.convenio);
  /** A última fica sempre com o resto, e a soma nunca erra. */
  const quanto = $derived(valores(partes, l.valor));
  const falta = $derived(confereAcerto(partes, l, motivo));
  const opcoes = $derived(l.convenio ? FORMAS : FORMAS.filter((f) => f.v !== 'convenio'));
  function troca(p: Parte, forma: Forma): void {
    p.forma = forma;
    p.taxa = null;
  }
  async function guarda(fecha: () => void): Promise<void> {
    if (falta || indo) return;
    indo = true;
    erro = '';
    try {
      const { rota, corpo } = pedidoDoAcerto(partes, l, motivo);
      await pede('POST', `/caixa/${l.id}/${rota}`, corpo, { repete: true });
      onmudou();
      fecha();
      const taxa = partes.reduce((s, p) => s + (entra && temTaxa(p.forma) ? (p.taxa ?? 0) : 0), 0);
      avisos.mostra(`${l.descricao}: ${partes.map((p) => formaDe(p.forma)).join(' e ')}${taxa ? `, ${reais(l.valor - taxa)} para a clínica` : ''}`);
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_invalido', 'ja_devolvido', 'ja_dividido')) onmudou();
    } finally {
      indo = false;
    }
  }
  const poe = (p: Parte, v: Centavos | null): void => void (p.taxa = v);
</script>

<Pop titulo="Como entrou de verdade" sub="{l.descricao}{l.paciente ? `, ${l.paciente.nome}` : ''}, {reais(l.valor)}" tipo="centro" {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(fecha); }}>
      {#each partes as p, i (p)}
        <div class={['parte', { varias: divide }]} role={divide ? 'group' : undefined} aria-label={divide ? `Parte ${i + 1}` : undefined}>
          <Chips nome={divide ? `${i + 1}ª forma` : 'Forma'} {opcoes} valor={p.forma} onmuda={(f) => troca(p, f)} />
          {#if divide && i < partes.length - 1}<CampoReais rotulo="Quanto nesta forma" valor={p.valor} vazio="" onmuda={(v) => (p.valor = v)} foco={i === 0} />
          {:else if divide}<p class="apoio" role="status">{quanto[i]! > 0 ? 'Nesta forma fica o resto:' : 'Não sobra nada para esta forma.'} {#if quanto[i]! > 0}<b>{reais(quanto[i]!)}</b>{/if}</p>{/if}
          {#if entra && temTaxa(p.forma) && quanto[i]! > 0}{#key p.forma}<Taxa forma={p.forma!} valor={quanto[i]!} taxa={p.taxa} onmuda={(v) => poe(p, v)} />{/key}{/if}
          {#if divide && i > 0}<button type="button" class="bt link" onclick={() => (partes = partes.filter((x) => x !== p))}>Tirar esta forma</button>{/if}
        </div>
      {/each}
      {#if divisivel && partes.length < 6}<button type="button" class="bt todo" onclick={() => (partes = [...partes, { forma: null, valor: null, taxa: null }])}>{divide ? 'Mais uma forma' : 'Foi em mais de uma forma'}</button>{/if}
      <PorQue motivos={['Forma marcada errada', ...(entra ? ['Faltou a taxa', 'Pagou em mais de uma forma'] : [])]} bind:valor={motivo} />
      {#if entra && sessao.tem('repasses')}<p class="miudo">O repasse que já contava com este dinheiro se acerta sozinho.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={Boolean(falta) || indo}>Guardar a correção</button>
      {#if falta && !indo}<p class="miudo" role="status">{falta}</p>{/if}
    </form>
  {/snippet}
</Pop>

<style>
  .parte {
    display: grid;
    gap: 12px;
  }
  .varias {
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .varias > :global(.link) {
    justify-self: start;
    padding-inline: 0;
  }
  b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
