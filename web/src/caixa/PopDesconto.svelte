<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import PorQue from '../dinheiro/PorQue.svelte';
  import type { Lancamento } from '../dinheiro/tipos';
  import { ehErro, pede } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import type { Centavos, Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Baixar o valor de uma conta que ainda não foi paga. Depois de paga, o caminho é devolver. */
  interface Conta { id?: Id; versao?: number; valor: Centavos; desconto?: Centavos | null; descricao: string; paciente?: { nome: string } | null }
  interface Props { l: Conta; de: Origem; onfecha: () => void; onmudou: () => void; /** Na hora de receber, a conta da visita pode ainda não existir: ela nasce aqui, e só quando a pessoa confirma. */ abre?: () => Promise<{ id: Id; versao: number }> }
  const { l, de, onfecha, onmudou, abre }: Props = $props();
  const MOTIVOS = ['Pagamento à vista', 'Combinado com quem atende', 'Cortesia da casa'];
  const PARTES = [5, 10, 15, 20];
  const cheio = $derived(l.valor + (l.desconto ?? 0));
  // svelte-ignore state_referenced_locally
  let valor = $state<Centavos | null>(l.desconto || null);
  let motivo = $state('');
  let nasceu: { id: Id; versao: number } | null = null;
  const falta = $derived(valor === null ? 'Escreva o desconto.' : valor >= cheio ? 'O desconto precisa ser menor que o valor.' : valor === (l.desconto ?? 0) ? (valor ? 'Mude o desconto.' : 'Escreva o desconto.') : motivo.trim().length < 5 ? 'Escolha ou escreva o motivo.' : '');
  async function guarda(fecha: () => void, pin: string): Promise<void> {
    try {
      // Errou o PIN: a conta que nasceu na primeira vez é a mesma da segunda.
      nasceu ??= abre ? await abre() : null;
      const c = nasceu ?? { id: l.id!, versao: l.versao! };
      const r = await pede<Lancamento>('POST', `/caixa/${c.id}/desconto`, { versao: c.versao, valor, motivo: motivo.trim(), pin }, { repete: true });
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
      <div class="linha quebra" role="group" aria-label="Por cento do valor">{#each PARTES as p (p)}{const v = $derived(Math.round((cheio * p) / 100))}<button type="button" class="pilula" aria-pressed={valor === v} aria-label="{p} por cento, {reais(v)}" onclick={() => (valor = v)}>{p}%</button>{/each}</div>
      <p class="conta" role="status">{#if valor && valor < cheio}<s>{reais(cheio)}</s> <b>{reais(cheio - valor)}</b>{:else}<b>{reais(cheio)}</b>{/if}</p>
      <PorQue motivos={MOTIVOS} bind:valor={motivo} />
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
