<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { cabem, doSite, type Comeco, type CupomAberto, type PlanoAberto } from './dados';
  import { depois, quanto, segue } from './preco';

  /** O plano, o preço e o cupom. Na escolha, os do site; no fim, o que a pessoa leva, quanto paga e o que vem depois. */
  interface Props { c: Comeco; plano: PlanoAberto; fim?: boolean; i: number; cupom: CupomAberto | null; codigo: string; aviso: string; /** Quem a pessoa disse que trabalha com ela cabe no plano. */ cabe?: boolean; onsoeu?: () => void; onplano?: (id: string) => void; oncupom: (codigo: string) => Promise<void> }
  const { c, plano, fim = false, i, cupom, codigo, aviso, cabe = true, onsoeu, onplano, oncupom }: Props = $props();
  const dias = $derived(c.teste_dias ?? 0);
  const varios = $derived(c.planos.length > 1);
  const agora = $derived(quanto(plano, cupom));
  const temPreco = $derived(c.planos.some((p) => p.preco > 0));
  /** O campo aparece uma vez só: com os planos, ou no fim, para quem não passou por eles. */
  const comCampo = $derived(temPreco && c.porta !== 'fila' && fim !== varios);
  // svelte-ignore state_referenced_locally
  let escrito = $state(codigo);
  // svelte-ignore state_referenced_locally
  let abriu = $state(!!aviso);
  let indo = $state(false);
  async function usa(): Promise<void> {
    if (indo || escrito.trim().length < 3) return;
    indo = abriu = true;
    await oncupom(escrito.trim());
    indo = false;
  }
  function tira(): void {
    escrito = '';
    abriu = false;
    void oncupom('');
  }
</script>

{#snippet preco(p: PlanoAberto)}{const q = $derived(quanto(p, cupom))}{#if q}<span class="preco">{#if q.cheio}<s><span class="so-leitor">De </span>{reais(q.cheio)}</s><span class="so-leitor"> por </span>{/if}<em>{reais(q.hoje)}</em> por mês</span>{/if}{/snippet}
{#snippet oCupom()}
  {#if cupom}<p class="diz" role="status">{cupom.precos[plano.id] === undefined ? `O cupom ${cupom.codigo} não vale neste plano.` : `Cupom ${cupom.codigo}: ${agora?.cheio ? depois(cupom, agora.cheio) : 'já no preço'}.`}{#if comCampo}{' '}<button type="button" class="trecho" onclick={tira}>Tirar o cupom</button>{/if}</p>
  {:else if comCampo}
    {#if abriu || aviso}
      <div class="campo surge"><label for="cupom">Cupom</label>
        <!-- O Enter aqui usa o cupom, e não o botão do passo. -->
        <span class="junto"><input id="cupom" class="entrada" maxlength="24" autocomplete="off" autocapitalize="characters" spellcheck="false" aria-describedby="diz-cupom" bind:value={escrito} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void usa(); } }} {@attach (n) => { if (!aviso) n.focus(); }} /><button type="button" class="bt" disabled={indo || escrito.trim().length < 3} onclick={usa}>{indo ? 'Conferindo' : 'Usar'}</button></span>
        <span id="diz-cupom" class={['diz', { ruim: aviso }]} role="status">{aviso ? `${aviso} Dá para seguir sem ele.` : ''}</span>
      </div>
    {:else}<p><button type="button" class="trecho" onclick={() => (abriu = true)}>Tenho um cupom</button></p>{/if}
  {:else if codigo && c.porta === 'fila'}<p class="diz">O cupom {codigo.toUpperCase()} entra depois, quando você abrir a clínica pelo link que mandamos.</p>{/if}
{/snippet}

{#snippet naoCabe()}{#if !cabe && !fim}<p class="diz ruim" role="status">Você disse que trabalha com mais gente, e no {plano.nome} entra só uma pessoa. {#if varios}Escolha um maior, ou{' '}{/if}<button type="button" class="trecho" onclick={onsoeu}>{varios ? 'comece só com você' : 'Começar só com você'}</button>.</p>{/if}{/snippet}
{#if fim}
  <div class="fim sobe" style:--i={i}>
    <p class="linha larga"><b>Plano {plano.nome}</b>{@render preco(plano)}</p>
    {@render oCupom()}
    <p class="diz">{segue(dias)}</p>
  </div>
{:else if varios}
  <div class="campo sobe" style:--i={i}><span id="plano">O plano</span>
    <div class="planos" role="radiogroup" aria-labelledby="plano">
      {#each c.planos as p (p.id)}<button type="button" role="radio" aria-checked={p.id === plano.id} onclick={() => onplano?.(p.id)}><b>{p.nome}</b>{@render preco(p)}<small>{cabem(p)}</small></button>{/each}
    </div>
    {@render naoCabe()}
    {@render oCupom()}
    <span class="diz">Conta toda pessoa com acesso, e a recepção também. {dias ? `${dias} ${dias === 1 ? 'dia grátis' : 'dias grátis'}, sem cobrança. ` : c.porta !== 'fila' && temPreco ? 'O pagamento é no fim, antes de entrar. ' : ''}<a class="trecho" href="{doSite()}planos/" target="_blank" rel="noopener">Ver o que cada um tem</a></span>
  </div>
{:else}{@render naoCabe()}{/if}

<style>
  .planos {
    display: grid;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    gap: 8px;
  }
  /* Quantos planos aparecem, quem diz é o painel. */
  .planos:has(> button:nth-child(4)) {
    grid-template-columns: 1fr 1fr;
    grid-auto-flow: row;
  }
  .planos button {
    display: grid;
    gap: 2px;
    align-content: start;
    min-height: 60px;
    padding: 9px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    text-align: left;
    transition:
      transform 220ms var(--curva),
      background-color 180ms,
      box-shadow 180ms;
  }
  .planos button:hover {
    transform: translateY(-2px);
  }
  .planos button[aria-checked='true'] {
    background: var(--suave);
    box-shadow: inset 0 0 0 2px var(--cor);
    border-color: transparent;
  }
  b {
    font-weight: 600;
  }
  .planos small,
  .preco {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
    line-height: 1.3;
  }
  em {
    color: var(--tinta);
    font-size: 16px;
    font-style: normal;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  s {
    margin-right: 5px;
  }
  .diz {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .ruim {
    color: var(--critico);
  }
  .junto {
    display: flex;
    gap: 8px;
  }
  .junto .entrada {
    flex: 1;
    width: 0;
    min-width: 0;
    text-transform: uppercase;
  }
  .fim {
    display: grid;
    gap: 6px;
    padding: 14px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  /* Lado a lado não cabem os dois preços na linha: o de antes fica em cima. */
  @media (min-width: 421px) {
    .planos s {
      display: block;
    }
  }
  @media (max-width: 420px) {
    .planos,
    .planos:has(> button:nth-child(4)) {
      grid-template-columns: 1fr;
      grid-auto-flow: row;
    }
    .planos button {
      grid-template-columns: 1fr auto;
      align-content: center;
      min-height: 48px;
    }
    .planos small {
      grid-column: 1 / -1;
    }
  }
</style>
