<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import type { Forma, Lancamento } from '../dinheiro/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Centavos, Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import DoPagamento from '../recibos/DoPagamento.svelte';

  /** Devolver o que entrou. Antes do PIN, a pessoa lê o que acontece com o recibo e com a nota deste dinheiro. */
  interface Antes { pagamento: Lancamento; resta: Centavos; recibo: { id: Id; numero: string } | null; nota: { id: Id; situacao: string; numero: string | null } | null; fica: string[] }
  const { id, de, onfecha, onmudou }: { id: Id; de: Origem; onfecha: () => void; onmudou?: () => void } = $props();
  const FORMAS: { v: Forma; t: string }[] = [{ v: 'pix', t: 'Pix' }, { v: 'credito', t: 'Crédito' }, { v: 'debito', t: 'Débito' }, { v: 'dinheiro', t: 'Dinheiro' }];
  let a = $state.raw<Antes | null>(null);
  let erro = $state('');
  let valor = $state<Centavos | null>(null);
  let forma = $state<Forma | null>(null);
  let motivo = $state('');
  let voltou = $state.raw<Lancamento | null>(null);
  // A saída nasce com este id: tocar de novo depois de uma queda de rede não devolve duas vezes.
  const nova = uuid7();
  const passa = $derived(a !== null && valor !== null && valor > a.resta);
  const pronto = $derived(a !== null && valor !== null && valor > 0 && !passa && forma !== null && motivo.trim().length > 4);

  async function busca(): Promise<void> {
    try {
      const x = await le<Antes>(`/caixa/${id}/devolver`);
      a = x;
      valor = x.resta;
      forma ??= FORMAS.some((f) => f.v === x.pagamento.forma) ? x.pagamento.forma : null;
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => void busca());
  async function devolve(pin: string): Promise<void> {
    try {
      const r = await pede<{ devolucao: Lancamento }>('POST', `/caixa/${id}/devolver`, { id: nova, versao: a!.pagamento.versao, valor, forma, motivo: motivo.trim(), pin }, { repete: true });
      voltou = r.devolucao;
      onmudou?.();
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'estorno_maior', 'passo_invalido')) void busca();
      throw e;
    }
  }
</script>

<Pop titulo={voltou ? `${reais(voltou.valor)} devolvidos` : 'Devolver dinheiro'} sub={a ? `${a.pagamento.descricao}${a.pagamento.paciente && !a.pagamento.descricao.includes(a.pagamento.paciente.nome) ? `, ${a.pagamento.paciente.nome}` : ''}` : ''} {de} largura={430} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if voltou}
        <DoPagamento p={{ id: voltou.id, valor: voltou.valor, dia: voltou.dia, paciente: voltou.paciente, volta: true }} forte />
        {#if a?.nota && sessao.pode('VerFinanceiro')}<button class="bt todo" onclick={() => { fecha(); rota.vai('/notas'); }}><Icone nome="papel" t={17} />Ir para as notas</button>{/if}
        <button class="bt solto todo" onclick={fecha}>Pronto</button>
      {:else if a && !a.resta}<p class="apoio">Este dinheiro já foi devolvido inteiro.</p><button class="bt todo" onclick={fecha}>Fechar</button>
      {:else if a}
        <CampoReais rotulo="Quanto" {valor} onmuda={(v) => (valor = v)} apoio={passa ? '' : `Dá para devolver até ${reais(a.resta)}`} />
        {#if passa}<p class="erro" role="alert">Passa do que resta deste pagamento: {reais(a.resta)}.</p>{/if}
        <Chips nome="Por onde volta" opcoes={FORMAS} valor={forma} onmuda={(f) => (forma = f)} />
        <section>
          <h3>O que fica</h3>
          <ul>{#each a.fica as t (t)}<li><Icone nome="cadeado" t={15} /><span>{t}</span></li>{/each}</ul>
        </section>
        <label class="campo"><span>Por quê?</span><input class="entrada" maxlength="200" placeholder="A consulta não aconteceu" bind:value={motivo} /></label>
        <Pin acao="Devolver{valor && !passa ? ` ${reais(valor)}` : ''}" {pronto} onassina={devolve} />
      {:else if erro}<p class="erro" role="alert">{erro}</p><button class="bt todo" onclick={fecha}>Fechar</button>
      {:else}<p class="apoio" role="status">Conferindo o recibo e a nota</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  h3 {
    margin-bottom: 8px;
    font-size: 13px;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  li {
    display: flex;
    gap: 10px;
    line-height: 1.4;
  }
  li span {
    flex: 1;
  }
  li :global(svg) {
    margin-top: 2px;
    color: var(--tinta-2);
  }
</style>
