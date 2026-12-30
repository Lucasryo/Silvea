<script module lang="ts">
  import type { SituacaoFatura } from './sistema';
  export interface Marcada { situacao: SituacaoFatura; valor: number; em?: string | null; como?: string | null }
</script>

<script lang="ts">
  import { posso } from './posso.svelte';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { diaCheio } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { atraso, conversa, lembrete, type Fatura } from './sistema';

  /** A mensalidade de uma clínica: dizer que entrou, lembrar quem deve, ou perdoar. */
  interface Props { f: Fatura; hoje: string; mes: string; de: Origem; onfecha: () => void; onmarca: (m: Marcada) => void; onclinica: (id: Id) => void }
  const { f, hoje, mes, de, onfecha, onmarca, onclinica }: Props = $props();
  const COMO = ['Pix', 'Boleto', 'Cartão', 'Transferência'];
  // svelte-ignore state_referenced_locally
  let valor = $state(noCampo(f.valor));
  // svelte-ignore state_referenced_locally
  let em = $state(hoje);
  let como = $state('Pix');
  const v = $derived(leReais(valor));
  /** Muito longe da mensalidade costuma ser um zero a mais: pede um segundo toque. */
  const longe = $derived(v !== null && f.valor > 0 && v > f.valor * 2);
  let certo = $state<number | null>(null);
  const difere = $derived(!v || v === f.valor ? '' : `${reais(Math.abs(v - f.valor))} a ${v > f.valor ? 'mais' : 'menos'} do que a mensalidade.`);
  const texto = $derived(lembrete(f, hoje, mes));
  const copia = (): Promise<void> => navigator.clipboard.writeText(texto).then(() => avisos.mostra('Lembrete copiado.'), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

{#snippet ficha(fecha: () => void)}<button class="bt solto" onclick={() => { fecha(); onclinica(f.id); }}>Ver a ficha da clínica</button>{/snippet}

<Pop capa="recebe" titulo={f.nome} sub="{reais(f.valor)} de {mes}, vence em {diaCheio(f.vence)}" {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if f.sozinha}
        <p>{f.situacao === 'paga' ? `Recebida em ${diaCheio(f.em!)}${f.como ? `, ${f.como}` : ''}. O Stripe cobrou sozinho.` : f.situacao === 'perdoada' ? 'Perdoada. Não entra na soma do mês.' : 'O Stripe cobra esta clínica sozinho. Quando o pagamento entrar, aparece aqui.'}</p>
        <div class="linha quebra resto"><a class="bt solto" href="#assinaturas" onclick={fecha}>Ver a assinatura</a>{@render ficha(fecha)}</div>
      {:else if f.situacao === 'aberta'}
        {#if posso('cobranca')}<form class="pilha" onsubmit={(e) => { e.preventDefault(); if (!v) return; if (longe && certo !== v) return void (certo = v); fecha(); onmarca({ situacao: 'paga', valor: v, em, como }); }}>
          <div class="par"><label class="campo"><span>Quanto entrou</span><input class="entrada" inputmode="decimal" required data-foco bind:value={valor} aria-invalid={v === null || undefined} /></label><div class="campo"><span>Que dia</span><Data nome="Dia do pagamento" valor={em} max={hoje} curto onmuda={(d) => (em = d)} /></div></div>
          <div class="linha quebra" role="group" aria-label="Como pagou">{#each COMO as c (c)}<button type="button" class="pilula" aria-pressed={como === c} onclick={() => (como = c)}>{c}</button>{/each}</div>
          {#if difere}<p class="apoio" role="status">{difere}</p>{:else if v === 0}<p class="apoio" role="status">Se este mês não vai ser cobrado, use Perdoar este mês.</p>{/if}
          <button class="bt tinta todo" disabled={!v}>{longe && certo === v ? `Confirmo, entraram ${reais(v!)}` : `Recebi ${v ? reais(v) : ''}`}</button>
        </form>{/if}
        <div class="lembra"><p>{texto}</p><div class="linha quebra">{#if f.telefone}<a class="bt" target="_blank" rel="noreferrer" href={conversa(f.telefone, texto)}>Abrir no WhatsApp</a>{/if}<button class="bt solto" onclick={copia}>Copiar o lembrete</button></div>{#if !f.telefone}<small>Sem telefone no cadastro. <button class="bt link" onclick={() => { fecha(); onclinica(f.id); }}>Pôr o telefone</button></small>{/if}</div>
        <div class="linha quebra resto">{#if posso('cobranca')}<button class="bt solto" onclick={() => { fecha(); onmarca({ situacao: 'perdoada', valor: f.valor }); }}>Perdoar este mês</button>{/if}{#if atraso(f, hoje) > 0 && f.contrato !== 'suspensa'}<button class="bt solto" onclick={() => { fecha(); onclinica(f.id); }}>Suspender, na ficha</button>{:else}{@render ficha(fecha)}{/if}</div>
      {:else}
        <p>{f.situacao === 'paga' ? `Recebida em ${diaCheio(f.em!)}${f.como ? `, ${f.como}` : ''}.` : 'Perdoada. Não entra na soma do mês.'}</p>
        {#if posso('cobranca')}<button class="bt todo" data-foco onclick={() => { fecha(); onmarca({ situacao: 'aberta', valor: f.valor }); }}>Voltar para em aberto</button>{/if}
        <div class="resto">{@render ficha(fecha)}</div>
      {/if}
    </div>
  {/snippet}
</Pop>

<style>
  .par {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .resto {
    margin-left: -14px;
  }
  .lembra {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
