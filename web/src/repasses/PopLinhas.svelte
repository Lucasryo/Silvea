<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import type { LinhaRepasse, Mes, Repasse } from '../dinheiro/tipos';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Qual } from './conta';
  import Linhas from './Linhas.svelte';
  const { r, mes, qual, de, onfecha }: { r: Repasse; mes: Mes; qual: Qual; de: Origem; onfecha: () => void } = $props();
  const f = new Fonte(async () => (await tudo<LinhaRepasse>(`/repasses/${r.profissional.id}/linhas?mes=${mes}`)).itens);
  onMount(() => {
    void f.busca();
    return vigia(['repasse', 'producao', 'caixa'], f.busca);
  });
  const DIZ: Record<Qual, [string, string]> = {
    produzido: ['Produzido', 'Tudo o que foi atendido no mês, pelo preço cheio.'],
    nao_entrou: ['Ainda não entrou', 'Conta no mês em que o dinheiro chegar. O valor fixo não espera.'],
    descontos: ['Descontos', 'Taxa do cartão e material usado, tirados antes da conta.'],
    base: ['Base', 'O que entrou, já sem descontos. A regra se aplica aqui.'],
    fica: ['Fica na clínica', 'A base menos o repasse, em cada atendimento.'],
    a_receber: ['A receber', 'Toque num atendimento para ver a conta inteira.'],
  };
</script>

<Pop titulo="{DIZ[qual][0]}: {reais(Math.abs(r[qual]))}" sub="{r.profissional.nome}. {DIZ[qual][1]}" tipo="gaveta" largura={500} {de} {onfecha}>
  {#snippet children()}
    {#if f.dado}<Linhas linhas={f.dado} {qual} />
      {#if qual === 'a_receber' && r.ajuste}<div class="ajustes">{#each r.ajustes as a (a.id)}<p class="linha larga"><span>{a.motivo}</span><b>{comSinal(a.valor)}</b></p>{/each}<p class="linha larga total"><span>{r.a_receber < 0 ? 'Fica devendo' : 'A receber'}</span><b>{reais(Math.abs(r.a_receber))}</b></p></div>{/if}
    {:else if f.erro}<p class="erro" role="alert">{f.erro}</p><button class="bt" onclick={f.busca}>Tentar de novo</button>
    {:else}<p class="apoio" role="status">Buscando a conta</p>{/if}
  {/snippet}
</Pop>

<style>
  .ajustes {
    display: grid;
    gap: 10px;
    margin-top: 12px;
  }
  b {
    font-weight: 600;
    white-space: nowrap;
  }
  .total {
    padding-top: 10px;
    border-top: 1px solid var(--linha);
    font-size: 16px;
    font-weight: 600;
    color: var(--link);
  }
</style>
