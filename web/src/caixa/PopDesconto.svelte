<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import type { Lancamento } from '../dinheiro/tipos';
  import { ehErro, pede } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import type { Centavos } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Baixar o valor de uma conta que ainda não foi paga. Depois de paga, o caminho é devolver. */
  const { l, de, onfecha, onmudou }: { l: Lancamento; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const cheio = $derived(l.valor + (l.desconto ?? 0));
  // svelte-ignore state_referenced_locally
  let valor = $state<Centavos | null>(l.desconto || null);
  let motivo = $state('');
  const falta = $derived(valor === null ? 'Escreva o desconto.' : valor >= cheio ? 'O desconto precisa ser menor que o valor.' : valor === (l.desconto ?? 0) ? (valor ? 'Mude o desconto.' : 'Escreva o desconto.') : motivo.trim().length < 5 ? 'Conte o motivo em poucas palavras.' : '');
  async function guarda(fecha: () => void, pin: string): Promise<void> {
    try {
      const r = await pede<Lancamento>('POST', `/caixa/${l.id}/desconto`, { versao: l.versao, valor, motivo: motivo.trim(), pin });
      onmudou();
      fecha();
      avisos.mostra(valor ? `${l.descricao}: ${reais(valor)} de desconto, fica ${reais(r.valor)}` : `${l.descricao}: sem desconto, volta para ${reais(r.valor)}`);
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) onmudou();
      throw e;
    }
  }
</script>

<Pop titulo={l.desconto ? 'Mudar o desconto' : 'Dar desconto'} sub="{l.descricao}{l.paciente ? `, ${l.paciente.nome}` : ''}" tipo="centro" {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <CampoReais rotulo="Desconto" {valor} vazio="" foco onmuda={(v) => (valor = v)} apoio={l.desconto ? 'Escreva 0 para tirar o desconto.' : ''} />
      <p class="conta" role="status">{#if valor && valor < cheio}<s>{reais(cheio)}</s> <b>{reais(cheio - valor)}</b>{:else}<b>{reais(cheio)}</b>{/if}</p>
      <label class="campo"><span>Por quê?</span><input class="entrada" maxlength="200" placeholder="Combinado com a família" bind:value={motivo} /></label>
      {#if falta}<p class="miudo" role="status">{falta}</p>{/if}
      <Pin acao={valor === 0 ? 'Tirar o desconto' : `Dar desconto${valor && valor < cheio ? ` de ${reais(valor)}` : ''}`} pronto={!falta} onassina={(p) => guarda(fecha, p)} />
    </div>
  {/snippet}
</Pop>

<style>
  .conta {
    font-size: 22px;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  s {
    color: var(--tinta-2);
    font-size: 15px;
    letter-spacing: 0;
  }
  b {
    font-weight: 600;
  }
</style>
