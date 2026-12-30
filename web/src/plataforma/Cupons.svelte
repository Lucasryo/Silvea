<script lang="ts">
  import { untrack } from 'svelte';
  import type { Plano } from '../gestao/tipos';
  import { Fonte } from '../nucleo/fonte.svelte';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { estado, quanto, usos, type Cupom, type Cupons } from './cupons';
  import PopCupom from './PopCupom.svelte';

  /** Os descontos com nome. O que já foi dado não muda: mexe-se no prazo, nas vagas, e dá para parar. */
  const { planos, criar, onfechou, onclinica }: { planos: Plano[]; criar: { de?: Origem } | null; onfechou: () => void; onclinica: (id: Id) => void } = $props();
  const f = new Fonte<Cupons>(() => '/plataforma/cupons');
  let pop = $state.raw<{ id: Id; de?: Origem | undefined } | null>(null);
  // Sem acompanhar a lista: ela muda a cada resposta, e pediria outra na mesma hora.
  deTempos(() => untrack(() => void ((f.v && (pop || criar)) || f.olha())), 60_000);
  const aberto = $derived(f.v?.itens.find((c) => c.id === pop?.id));
  function troca(c: Cupom): void {
    const l = f.v!.itens;
    f.v = { ...f.v!, itens: l.some((x) => x.id === c.id) ? l.map((x) => (x.id === c.id ? c : x)) : [c, ...l] };
    // O criado continua na janela, já com o link para mandar.
    if (criar) {
      pop = { id: c.id, de: criar.de };
      onfechou();
    }
  }
</script>

<Espera {f} n={5} />
{#if f.v}
  {#if f.v.itens.length}
    <p class="frase">O desconto acaba sozinho. <span>No fim dos meses, o Stripe volta a cobrar o preço cheio.</span></p>
    <Tabela nome="Cupons">
      {#snippet alto()}<th>Código</th><th>Dá</th><th>Quem usou</th><th>Como está</th>{/snippet}
      {#snippet linhas()}{#each f.v!.itens as c (c.id)}{const e = $derived(estado(c))}
        <tr class={['toca', { fora: c.estado !== 'vale' }]} data-id={c.id} onclick={naLinha((ev) => (pop = { id: c.id, de: origemDe(ev) }))}>
          <td class="um"><button class="codigo" onclick={(ev) => { ev.stopPropagation(); pop = { id: c.id, de: origemDe(ev) }; }}>{c.codigo}</button></td>
          <td class="tres">{quanto(c)}</td>
          <td class="larga">{usos(c)}</td>
          <td class="dois"><span class={['etiqueta', e.tom]}>{e.t}</span></td>
        </tr>{/each}{/snippet}
    </Tabela>
  {:else}<Vazio titulo="Nenhum cupom ainda" texto="Crie um código, mande o link pelo WhatsApp ou anuncie no site. O desconto acaba sozinho no fim dos meses que você escolher." />{/if}
  {#if criar}<PopCupom c={null} {planos} link={f.v.link} porta={f.v.porta} de={criar.de} onfecha={onfechou} onmudou={troca} {onclinica} />
  {:else if pop && aberto}{#key aberto.id}<PopCupom c={aberto} {planos} link={f.v.link} porta={f.v.porta} de={pop.de} onfecha={() => (pop = null)} onmudou={troca} {onclinica} />{/key}{/if}
{/if}

<style>
  .frase {
    margin-bottom: 14px;
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  .frase span {
    color: var(--tinta-2);
    font-size: 14px;
    font-weight: 400;
    letter-spacing: 0;
  }
  .codigo {
    min-height: var(--alvo);
    font-weight: 600;
    letter-spacing: 0.02em;
  }
  .fora .codigo,
  .fora td {
    color: var(--tinta-2);
  }
</style>
