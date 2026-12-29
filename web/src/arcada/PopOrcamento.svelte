<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { lista } from '../nucleo/texto';
  import type { OrcamentoDaArcada } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { alta, lugar, NOMES, preco, TRAT } from './dados';
  import type { Arcada } from './estado.svelte';

  /** O plano vira rascunho de orçamento. Quem combina o pagamento e envia é o balcão. */
  const { a, de, onfecha }: { a: Arcada; de: Origem; onfecha: () => void } = $props();
  const itens = $derived(a.plano.filter((p) => p.k !== 'espera'));
  const vai = $derived(itens.filter((p) => !p.fora));
  /** Já existe rascunho: a ação atualiza, e o texto diz isso. */
  const ja = $derived(a.orcamento?.situacao === 'rascunho');
  let indo = $state(false);
  let erro = $state('');
  async function vira(fecha: () => void): Promise<void> {
    const atualizou = ja;
    indo = true;
    erro = '';
    try {
      if (!(await a.guardaTudo())) throw new Error();
      const r = await pede<OrcamentoDaArcada>('POST', `/pacientes/${a.paciente}/arcada/orcamento`, { versao: a.versao });
      a.orcamento = r.orcamento;
      fecha();
      festa.mostra(atualizou ? 'Orçamento atualizado' : 'Orçamento em rascunho', r.sem_preco ? `${r.sem_preco === 1 ? 'Um item está' : `${r.sem_preco} itens estão`} sem preço. O balcão completa antes de enviar.` : r.total !== null ? `${reais(r.total)}. O balcão combina o pagamento e envia.` : 'O balcão confere os valores, combina o pagamento e envia.');
    } catch (e) {
      erro = a.pendente ? 'O plano ainda não foi salvo. Espere a conexão voltar.' : recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="preco" titulo={ja ? 'Atualizar o orçamento' : 'Virar orçamento'} sub="Escolha o que entra. {ja ? 'O rascunho que já existe muda' : 'Vai como rascunho'}, e nada é enviado ao paciente." {de} tipo="centro" largura={480} {onfecha}>
  {#snippet children()}
    <div class="itens" role="group" aria-label="Itens">
      {#each itens as p, i (p.n)}
        {const v = $derived(preco(p, a.tabela).total)}
        <label class="sobe" style:--i={i}>
          <input type="checkbox" checked={!p.fora} onchange={(e) => a.muda(p.n, { fora: !e.currentTarget.checked })} />
          <span class="cresce"><b>{p.n}, {TRAT[p.k].nome.toLowerCase()}</b><small>{alta(NOMES[p.n % 10]!)}, {lugar(p.n)}</small></span>
          <b>{v !== null ? reais(v) : a.vePreco ? 'Sem preço' : ''}</b>
        </label>
      {/each}
    </div>
    {#if a.vePreco}<p class="linha larga total"><span>Total</span><strong>{reais(a.total)}</strong></p>{/if}
    {#if !a.vePreco}<p class="apoio">O valor não aparece aqui porque o seu acesso não mostra dinheiro. Ele sai da tabela da clínica, e quem cuida do orçamento vê e ajusta.</p>
    {:else if a.semPreco}<p class="aviso linha"><Gota />Falta preço na tabela para {a.semPreco === 1 ? 'um item' : `${a.semPreco} itens`}. Ele entra com zero, e o balcão completa.</p>{/if}
    {#if a.semCaminho.length}<p class="apoio">{lista(a.semCaminho.map(String))} {a.semCaminho.length === 1 ? 'ainda espera uma escolha e não entra' : 'ainda esperam uma escolha e não entram'} aqui.</p>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {/snippet}
  {#snippet pe(fecha)}<button class="bt" onclick={fecha}>Voltar</button><button class="bt tinta cresce" data-foco disabled={!vai.length || indo} onclick={() => vira(fecha)}>{ja ? (indo ? 'Atualizando' : 'Atualizar rascunho') : indo ? 'Criando' : 'Criar rascunho'}</button>{/snippet}
</Pop>

<style>
  .itens label {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    border-bottom: 1px solid var(--linha);
    cursor: pointer;
  }
  label:has(input:not(:checked)) {
    color: var(--tinta-3);
    text-decoration: line-through;
  }
  input {
    width: 22px;
    height: 22px;
    accent-color: var(--cor);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .total {
    padding: 14px 0 6px;
  }
  .total strong {
    font-size: 20px;
    letter-spacing: -0.03em;
  }
  .apoio {
    margin-top: 8px;
  }
  .aviso {
    margin-top: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13px;
  }
</style>
