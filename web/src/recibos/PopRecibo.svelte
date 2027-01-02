<script lang="ts">
  import { le } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import VerPapel from '../papel/VerPapel.svelte';
  import PopCancela from './PopCancela.svelte';
  import { emPalavras } from './recebeu';
  import { noNomeDe, nomeDo } from './regra';
  import type { Recibo } from './tipos';

  /** O recibo no papel, e o que ainda dá para fazer com ele. `novo` acabou de nascer: a primeira via é esta. */
  const { r: dado, novo = false, de, onfecha, onmudou }: { r: Recibo; novo?: boolean; de: Origem; onfecha: () => void; onmudou?: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let r = $state.raw(dado);
  // svelte-ignore state_referenced_locally
  let primeira = $state(novo);
  let faz = $state.raw<{ q: 'trocar' | 'cancelar' | 'refazer'; de: Origem } | null>(null);
  const folhas = $derived.by(() => {
    const via = (n: string, q = ''): { nome: string; caminho: string } => ({ nome: n, caminho: `/recibos/${r.id}/pdf${q}` });
    return r.cancelado_em || primeira ? [via('Recibo')] : [via('Segunda via', '?via=2'), via('Primeira via')];
  });
  const muda = $derived(sessao.pode('EditarFinanceiro') && !r.cancelado_em);
  function trocou(x: Recibo, outro: Recibo | null): void {
    faz = null;
    r = outro ?? x;
    primeira = Boolean(outro);
    onmudou?.();
    avisos.mostra(outro ? `${nomeDo(x)} cancelado. No lugar dele saiu o ${outro.numero}` : `${nomeDo(x)} cancelado. O número fica na lista, dizendo que não vale`);
  }
  async function abreOutro(): Promise<void> {
    try {
      r = await le<Recibo>(`/recibos/${r.refeito_por}`);
      primeira = false;
    } catch {
      avisos.ruim('Não deu para abrir o outro recibo. Tente de novo.');
    }
  }
</script>

{#key `${r.id}${r.versao}`}
  <VerPapel titulo={nomeDo(r)} sub="{reais(r.valor)}, {diaCheio(r.pago_em)}. {noNomeDe({ nome: r.pagador, cpf: r.pagador_cpf })}" {folhas} {de} {onfecha}>
    {#snippet mais()}
      {#if r.cancelado_em}
        <p class="nao"><span class="cresce"><b>Este recibo não vale mais.</b> {r.cancelado_motivo}</span>{#if r.refeito_por}<button class="bt" onclick={abreOutro}>Abrir o que vale</button>{/if}</p>
      {:else if r.recebeu_outro && muda}
        <p class="nao"><span class="cresce"><b>Este papel diz que quem recebeu foi {emPalavras(r.recebeu_outro.diz)}, e foi {emPalavras(r.recebeu_outro.foi)}.</b> Ele não muda sozinho: cancele e faça outro, com o nome certo.</span><button class="bt" onclick={(e) => (faz = { q: 'refazer', de: origemDe(e) })}>Cancelar e fazer de novo</button></p>
      {:else if muda}
        <div class="linha">{#if r.tipo === 'recibo'}<button class="bt solto" onclick={(e) => (faz = { q: 'trocar', de: origemDe(e) })}>Trocar quem pagou</button>{/if}<button class="bt solto" onclick={(e) => (faz = { q: 'cancelar', de: origemDe(e) })}><Icone nome="x" />Cancelar {r.tipo === 'recibo' ? 'o recibo' : 'o comprovante'}</button></div>
      {:else}{#if r.recebeu_outro}<p class="nao">Este papel diz que quem recebeu foi {emPalavras(r.recebeu_outro.diz)}, e foi {emPalavras(r.recebeu_outro.foi)}.</p>{/if}<p class="miudo">Saiu errado? Quem cuida do financeiro cancela e refaz, com outro número.</p>{/if}
    {/snippet}
  </VerPapel>
{/key}
{#if faz}<PopCancela {r} trocar={faz.q === 'trocar'} refaz={faz.q === 'refazer'} de={faz.de} onfecha={() => (faz = null)} onfeito={trocou} />{/if}

<style>
  .nao .cresce {
    flex-basis: 220px;
  }
  .nao {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .linha {
    flex-wrap: wrap;
    gap: 4px;
  }
</style>
