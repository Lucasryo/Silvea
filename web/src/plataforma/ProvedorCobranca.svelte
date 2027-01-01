<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { ha } from './console';
  import type { ProvedorDaCobranca } from './empresa';
  import { daCobranca } from './explica';
  import { posso } from './posso.svelte';

  /** A conta do Stripe, que recebe a mensalidade das clínicas. A chave e o segredo do aviso entram e não voltam. */
  const f = new Fonte<ProvedorDaCobranca>(() => '/plataforma/provedores/cobranca');
  onMount(() => void f.olha());
  const aqui = /(^|\.)localhost$/.test(location.hostname);
  /** O que o servidor espera ouvir do Stripe. Os mesmos que Provar confere. */
  const AVISOS = ['checkout.session.completed', 'customer.subscription.created', 'customer.subscription.updated', 'customer.subscription.deleted', 'invoice.paid', 'invoice.payment_failed', 'charge.refunded'];
  let de = $state.raw<Origem | null>(null);
  let chave = $state('');
  let aviso = $state('');
  let endereco = $state('');
  let erro = $state('');
  let indo = $state(false);
  let provando = $state(false);
  let copiou = $state(false);
  function abre(e: Event): void {
    chave = aviso = erro = '';
    endereco = f.v!.endereco ?? '';
    copiou = false;
    de = origemDe(e);
  }
  const copia = (): Promise<void> => navigator.clipboard.writeText(f.v!.avisos_em).then(() => void (copiou = true), () => avisos.ruim('O navegador não deixou copiar. Selecione o endereço e copie.'));
  async function prova(): Promise<void> {
    provando = true;
    try {
      const r = await pede<{ chegou: boolean; erro: string | null }>('POST', '/plataforma/provedores/cobranca/provar', {}, { repete: false });
      if (r.chegou) avisos.mostra('Está tudo certo no Stripe: a chave, os avisos e o portal.');
      else avisos.ruim(`${daCobranca(r.erro).t}.`);
      void f.olha();
    } catch (x) {
      avisos.ruim(recado(x));
    }
    provando = false;
  }
  async function guarda(ligado: boolean, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      f.v = await pede<ProvedorDaCobranca>('PUT', '/plataforma/provedores/cobranca', { versao: f.v!.versao, ligado, ...(ligado && { ...(chave.trim() && { chave: chave.trim() }), ...(aviso.trim() && { aviso: aviso.trim() }), ...(aqui && endereco.trim() && { endereco: endereco.trim() }) }) }, { repete: false });
      fecha();
      avisos.mostra(ligado ? 'Cobrança ligada. Prove para conferir.' : 'Cobrança desligada. Ninguém novo assina.');
    } catch (x) {
      erro = recado(x);
      if (ehErro(x, 'versao_antiga')) void f.olha();
    }
    indo = false;
  }
</script>

{#snippet lugar()}<div class="lugar"><code>{f.v!.avisos_em}</code><button type="button" class="bt" onclick={copia}>{copiou ? 'Copiado' : 'Copiar'}</button></div>{/snippet}

<Espera {f} n={2} />
{#if f.v}{const v = $derived(f.v!)}
  <article>
    <div class="cresce"><h2>Stripe</h2><p>Recebe a mensalidade das clínicas. O cartão é digitado na página dele e nunca passa pela Silvea.</p>
      <p class="como">{#if v.ligado}Ligada{v.teste ? ', em modo de teste' : ''}{v.final ? `. A chave termina em ${v.final}` : ''}{v.mudou_em ? `. Mudou ${ha(v.mudou_em)}` : ''}.{:else}Desligada. As clínicas não veem como assinar, e a mensalidade se marca à mão.{/if}</p>
      {#if v.ligado && v.teste}<p class="mal">Com chave de teste, nenhum dinheiro entra de verdade.</p>{/if}
      {#if v.ligado && v.ultimo_erro}{const x = $derived(daCobranca(v.ultimo_erro))}<div class="mal" role="status"><p><b>{x.t}</b>{v.usado_em ? `, ${ha(v.usado_em)}` : ''}. {x.efeito}</p><p>{x.faz}</p><p class="tecnico">O registro diz: {v.ultimo_erro.replace(/\.$/, '')}.</p></div>{:else if v.ligado && v.usado_em}<p class="como">O Stripe respondeu {ha(v.usado_em)}.</p>{/if}</div>
    {#if posso('equipe') && v.ligado}<button class="bt" disabled={provando} onclick={prova}>{provando ? 'Provando' : 'Provar'}</button>{/if}
    {#if posso('equipe')}<button class={['bt', { tinta: !v.ligado }]} onclick={abre}>{v.ligado ? 'Trocar' : 'Ligar'}</button>{/if}
    {#if v.ligado}<div class="avisos"><p>O Stripe avisa a Silvea neste endereço:</p>{@render lugar()}</div>{/if}
  </article>
{/if}
{#if de}{const v = $derived(f.v!)}<Pop capa="recebe" titulo="Cobrança" sub="As duas senhas saem do painel do Stripe." {de} largura={440} onfecha={() => (de = null)}>{#snippet children(fecha)}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(true, fecha); }}>
  <div class="campo"><span>1. Cadastre lá este endereço, para o Stripe avisar cada pagamento</span>{@render lugar()}<small>Marque estes avisos: {AVISOS.join(', ')}.</small></div>
  <label class="campo"><span>2. O segredo que ele dá ao cadastrar o endereço</span><input class="entrada" type="password" autocomplete="off" required={!v.ligado} maxlength="400" bind:value={aviso} /><small>{v.ligado ? 'Em branco, fica o que já estava.' : 'Prova que o aviso veio mesmo do Stripe.'}</small></label>
  <label class="campo"><span>3. A chave secreta da conta</span><input class="entrada" type="password" autocomplete="off" required={!v.final} maxlength="400" bind:value={chave} /><small>{v.final ? `Em branco, fica a que termina em ${v.final}.` : 'Fica cifrada e não volta para a tela.'}</small></label>
  {#if aqui}<label class="campo"><span>Outro endereço no lugar do Stripe</span><input class="entrada" maxlength="200" autocapitalize="off" spellcheck="false" placeholder="http://127.0.0.1:9000" bind:value={endereco} /><small>Só existe neste computador, para testar.</small></label>{/if}
  <p class="apoio">No portal do cliente do Stripe, deixe ligado: trocar o cartão, ver as faturas e cancelar no fim do período. Provar confere tudo isto.</p>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}<button class="bt tinta todo" disabled={indo}>{v.ligado ? 'Guardar' : 'Ligar'}</button>{#if v.ligado}<button type="button" class="bt critico todo" disabled={indo} onclick={() => guarda(false, fecha)}>Desligar</button>{/if}</form>{/snippet}</Pop>{/if}

<style>
  article {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 16px;
    max-width: 760px;
    margin-bottom: 14px;
    padding: 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  h2 {
    font-size: 16px;
    font-weight: 600;
  }
  article p {
    max-width: 58ch;
    margin-top: 4px;
    color: var(--tinta-2);
  }
  article .como {
    margin-top: 12px;
    color: var(--tinta);
  }
  article .mal {
    margin-top: 10px;
    color: var(--atencao);
  }
  .mal p {
    color: inherit;
  }
  .mal b {
    font-weight: 600;
  }
  .mal .tecnico {
    color: var(--tinta-2);
    font-size: 13px;
  }
  article > .cresce {
    min-width: 240px;
  }
  .avisos {
    flex-basis: 100%;
    padding-top: 12px;
    border-top: 1px solid var(--linha);
  }
  .lugar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 6px;
  }
  code {
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    border-radius: var(--r-p);
    background: var(--bandeja);
    font-size: 13px;
    overflow-wrap: anywhere;
    user-select: all;
  }
</style>
