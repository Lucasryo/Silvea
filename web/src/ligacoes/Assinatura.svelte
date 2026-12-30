<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import CampoCupom from './CampoCupom.svelte';
  import { COBRADA, comoPaga, cupomParado, escolhe, leva, noDia, nuncaPagou, pendente, planoDeSaida, porQuanto, porQueNao, respondeu, situa, voltaA, VOLTAS, type Conta, type Volta } from './assinatura';

  /** A assinatura da Silvea. O cartão se digita na página do Stripe, e quem diz que pagou é o servidor, nunca a volta do navegador. */
  interface Props { c: Conta; /** Na tela de pagar para entrar, a frase do alto é da tela, e quem comemora é o sistema que abre. */ entrada?: boolean; volta?: Volta; onmudou: (c: Conta) => void }
  let { c, entrada = false, volta = $bindable(''), onmudou }: Props = $props();
  const dita = $derived(situa(c, sessao.hoje, sessao.fuso));
  const s = $derived(c.assinatura);
  const falta = $derived(pendente(c));
  let tocado = $state<string | null>(null);
  const plano = $derived(c.planos.some((p) => p.id === tocado && p.cabe) ? tocado : planoDeSaida(c));
  const escolhido = $derived(c.planos.find((p) => p.id === plano));
  let indo = $state<'pagar' | 'portal' | null>(null);
  let erro = $state('');
  /** A página de fora, para tocar quando o navegador ou o aplicativo não foi sozinho. */
  let ir = $state('');
  let lendo = $state.raw<Origem | null>(null);
  let saiu = false;
  /** Foi à página da cobrança em outra janela: na volta, a tela pergunta. */
  let foi = false;

  async function abre(q: 'pagar' | 'portal'): Promise<void> {
    if (indo) return;
    indo = q;
    erro = ir = volta = '';
    try {
      const r = await pede<{ ir: string }>('POST', `/assinatura/${q}`, q === 'pagar' ? { plano, termos: c.termos.versao } : {}, { repete: false });
      location.assign(r.ir);
      setTimeout(() => ((ir = r.ir), (indo = null)), 2500);
    } catch (e) {
      erro = recado(e);
      indo = null;
      // O servidor sabe de algo que esta tela ainda não mostrava.
      if (ehErro(e, 'cobranca_desligada', 'ja_assina', 'plano_nao_cabe', 'plano_desconhecido', 'termos_mudaram', 'sem_assinatura')) await pergunta().catch(() => {});
    }
  }
  async function pergunta(): Promise<Conta> {
    const n = await pede<Conta>('POST', '/assinatura/conferir', {}, { repete: true });
    if (!saiu) onmudou(n);
    return n;
  }
  /** Pergunta por perto de um minuto. Só diz que deu certo quando o servidor responde que sim. */
  async function confere(): Promise<void> {
    volta = 'conferindo';
    erro = '';
    for (const s of VOLTAS) {
      await new Promise((r) => setTimeout(r, s * 1000));
      if (saiu) return;
      const n = await pergunta().catch(() => null);
      if (saiu) return;
      if (!n || !respondeu(n)) continue;
      volta = '';
      if (entrada) return;
      if (n.assinatura) festa.mostra('Assinatura feita', situa(n, sessao.hoje, sessao.fuso).resto);
      return void sessao.abre().catch(() => {});
    }
    volta = falta ? '' : 'demora';
  }
  onMount(() => {
    const pagou = rota.parametros.get('pagou');
    if (pagou) rota.vai(location.pathname, true);
    if (pagou === 'sim') void confere();
    else if (pagou === 'nao') volta = 'sem';
    // Voltou pela seta do navegador, ou pagou em outra janela: a tela que ficou aqui pode estar velha.
    const chegou = (): void => {
      if (document.hidden || volta === 'conferindo') return;
      if (foi) return void ((foi = false), void confere());
      if (!indo && !ir) return;
      indo = null;
      ir = '';
      void pergunta().catch(() => {});
    };
    addEventListener('pageshow', chegou);
    document.addEventListener('visibilitychange', chegou);
    return () => {
      saiu = true;
      removeEventListener('pageshow', chegou);
      document.removeEventListener('visibilitychange', chegou);
    };
  });
</script>

{#if volta === 'conferindo'}
  {#if !entrada}<div class="volta" role="status"><span class="girando"></span><p><b>Conferindo o pagamento.</b> Costuma levar menos de um minuto.</p></div>{/if}
{:else if volta === 'demora'}
  <div class="volta" role="status"><p class="cresce"><b>O pagamento ainda não chegou aqui.</b> Às vezes leva alguns minutos. Não precisa pagar de novo: a Silvea continua conferindo sozinha.</p><button class="bt" onclick={confere}>Conferir agora</button></div>
{:else if volta === 'sem'}
  <div class="volta" role="status"><p><b>Você voltou sem concluir o pagamento.</b> Quando quiser, é só continuar daqui.</p></div>
{/if}

{#if volta !== 'conferindo' && !entrada}
  <p class={['frase', { pede: dita.pede }]}>{dita.frase} <span>{dita.resto}</span></p>
{/if}

{#if escolhe(c) && volta !== 'conferindo' && volta !== 'demora'}
  <section aria-labelledby="assinar">
    <h2 id="assinar">{s ? 'Assinar de novo' : entrada ? 'O plano' : 'Assinar'}</h2>
    <fieldset disabled={!!indo}>
      <legend class="so-leitor">Plano</legend>
      {#each c.planos as p (p.id)}
        <label class={{ fora: !p.cabe }}><input type="radio" name="plano" value={p.id} checked={p.id === plano} disabled={!p.cabe} onchange={() => (tocado = p.id)} /><span class="cresce"><b>{p.nome}</b><small>{p.cabe ? leva(p) : porQueNao(p, c.pessoas)}{p.cabe && p.id === c.plano?.id ? (entrada ? ', o que você escolheu' : ', o de hoje') : ''}</small></span><em>{#if p.desconto && p.cheio}<s><span class="so-leitor">De </span>{reais(p.cheio)}</s><span class="so-leitor"> por </span>{/if}{reais(p.valor)}<small> por mês</small></em></label>
      {/each}
    </fieldset>
    <CampoCupom cupom={c.cupom ?? null} parado={cupomParado(c, escolhido)} preso={!!indo} {onmudou} />
    {#if escolhido}
      <p class="quando">{#if escolhido.desconto}<b>{porQuanto(escolhido)}</b>{' '}{/if}{c.comeca_em ? `A primeira cobrança é em ${noDia(c.comeca_em)}, depois do teste. Daí em diante, uma por mês.` : 'A primeira cobrança é agora. Daí em diante, uma por mês.'} Dá para cancelar quando quiser.{#if nuncaPagou(c)}{' '}Não gostou nos primeiros 7 dias, a Silvea devolve tudo.{/if}</p>
      <div class="linha quebra"><button class="bt tinta" disabled={!!indo} onclick={() => abre('pagar')}>{#if indo === 'pagar'}<span class="girando"></span>Abrindo{:else}{c.abertas ? 'Continuar o pagamento' : 'Ir para o pagamento'}{/if}</button></div>
      <p class="miudo">O cartão é digitado na página do Stripe, e a Silvea não vê o número. Ao continuar, você aceita os <button type="button" class="trecho" onclick={(e) => (lendo = origemDe(e))}>termos de uso</button> em nome da clínica.</p>
    {:else}
      <p class="quando">A equipe não cabe nos planos daqui. Uma pessoa da Silvea resolve com você.</p>
      <div class="linha"><button class="bt tinta" onclick={(e) => ajuda.abre({ assunto: 'Assinar a Silvea', de: origemDe(e) })}>Falar com a Silvea</button></div>
    {/if}
  </section>
{:else if falta && volta !== 'conferindo'}
  <div class="linha quebra acoes">{#if falta.ver}<a class="bt tinta" href={falta.ver} target="_blank" rel="noopener noreferrer" onclick={() => (foi = true)}>Tentar de novo</a>{/if}<button class="bt" onclick={confere}>Conferir agora</button></div>
{/if}

{#if c.so_leitura && s?.situacao === 'ativa' && volta !== 'conferindo'}<div class="linha acoes"><button class="bt tinta" onclick={(e) => ajuda.abre({ assunto: 'Só para leitura, com o pagamento em dia', de: origemDe(e) })}>Falar com a Silvea</button></div>{/if}

{#if s && s.situacao !== 'cancelada' && volta !== 'conferindo'}
  <section class="paga" aria-label="Pagamento">
    {#if comoPaga(s)}<p class="como">{comoPaga(s)}</p>{/if}
    {#if voltaA(s)}<p class="depois">{voltaA(s)}</p>{/if}
    <div class="linha quebra">
      {#if s.situacao === 'atrasada'}<button class="bt tinta" disabled={!!indo} onclick={() => abre('portal')}>Resolver o pagamento</button>
      {:else}<button class="bt" disabled={!!indo} onclick={() => abre('portal')}>Trocar o cartão</button>{/if}
      <button class="bt" disabled={!!indo} onclick={() => abre('portal')}>Ver recibos</button>
      <button class="bt solto" disabled={!!indo} onclick={() => abre('portal')}>{s.cancela_em ? 'Desistir de cancelar' : 'Cancelar a assinatura'}</button>
    </div>
    <p class="miudo">{indo ? 'Abrindo a página do Stripe.' : 'Abre a página do Stripe, que cuida do pagamento.'}</p>
    {#if s.devolve_ate}<div class="devolve linha quebra"><p class="cresce"><b>Não era o que você esperava?</b> Até {noDia(s.devolve_ate)}, a Silvea devolve tudo o que você pagou.</p><button class="bt" onclick={(e) => ajuda.abre({ assunto: 'Quero o dinheiro de volta', de: origemDe(e) })}>Pedir de volta</button></div>{/if}
  </section>
{/if}
{#if ir}<p class="abriu" role="status">A página do pagamento não abriu? <a href={ir} rel="noopener noreferrer">Abrir a página</a></p>{/if}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

{#if c.faturas.length}
  <section aria-labelledby="cobrancas">
    <h2 id="cobrancas">Últimas cobranças</h2>
    <ul>{#each c.faturas.slice(0, 6) as f (f.id)}{const e = $derived(COBRADA[f.situacao])}<li><span class="cresce"><b>{reais(f.valor)}</b><small>{diaCurto(f.de)} a {diaCurto(f.ate)}</small></span><span class={['etiqueta', e.tom]}>{e.t}{f.situacao === 'paga' && f.paga_em ? ` em ${diaCurto(f.paga_em)}` : ''}</span>{#if f.ver}<a class="ver" href={f.ver} target="_blank" rel="noopener noreferrer" aria-label="{e.ver} de {diaCheio(f.de)}">{e.ver}</a>{/if}</li>{/each}</ul>
  </section>
{/if}

{#if lendo}
  {#snippet pe(fecha: () => void)}<span class="cresce miudo">Versão de {diaCheio(c.termos.versao)}</span><button class="bt" onclick={fecha}>Fechar</button>{/snippet}
  <Pop capa="papel" titulo="Termos de uso" tipo="centro" largura={560} de={lendo} onfecha={() => (lendo = null)} {pe}>
    <div class="pilha">{#each c.termos.partes as [t, texto] (t)}<section class="termo"><h3>{t}</h3><p>{texto}</p></section>{/each}</div>
  </Pop>
{/if}

<style>
  .frase {
    max-width: 62ch;
    margin-bottom: 18px;
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.35;
  }
  .frase span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  .volta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    margin-bottom: 18px;
    padding: 14px 16px;
    border-radius: var(--r-g);
    background: var(--suave);
    animation: surge 300ms var(--curva) backwards;
  }
  .volta p {
    max-width: 62ch;
  }
  .volta .cresce {
    min-width: 220px;
  }
  .volta p:not(.cresce) {
    flex: 1;
  }
  b {
    font-weight: 600;
  }
  section {
    max-width: 640px;
    margin-bottom: 26px;
  }
  h2 {
    margin-bottom: 10px;
    font-size: 15px;
    font-weight: 600;
  }
  fieldset {
    padding: 0;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  label {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 9px 16px;
    cursor: pointer;
    transition: background-color 180ms;
  }
  label + label {
    border-top: 1px solid var(--linha);
  }
  label:hover:not(.fora) {
    background: var(--nevoa);
  }
  label:has(:checked) {
    background: var(--suave);
  }
  label:has(:focus-visible) {
    outline: 2px solid var(--tinta);
    outline-offset: -3px;
    border-radius: var(--r-g);
  }
  .fora {
    color: var(--tinta-2);
    cursor: default;
  }
  input {
    width: 17px;
    height: 17px;
    flex: none;
    margin: 0;
    appearance: none;
    border: 1.5px solid var(--tinta-3);
    border-radius: 50%;
    background: var(--papel);
    outline: none;
    transition: border 160ms var(--curva);
  }
  input:checked {
    border: 5.5px solid var(--cor);
  }
  input:disabled {
    border-color: var(--linha-forte);
  }
  label b,
  label small,
  li b,
  li small {
    display: block;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  em {
    font-style: normal;
    font-weight: 600;
    text-align: right;
  }
  .fora em {
    font-weight: 400;
  }
  s {
    margin-right: 6px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .depois {
    margin-bottom: 12px;
  }
  .devolve {
    margin-top: 16px;
    padding: 12px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .devolve .cresce {
    min-width: 200px;
  }
  .quando {
    margin: 14px 0 12px;
  }
  .miudo {
    max-width: 62ch;
    margin-top: 10px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .acoes {
    margin-bottom: 26px;
  }
  .como {
    margin-bottom: 10px;
    font-weight: 600;
  }
  .abriu,
  .erro {
    margin: -10px 0 24px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 14px;
    min-height: 54px;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  .ver {
    display: grid;
    align-items: center;
    min-width: 104px;
    min-height: var(--alvo);
    text-align: right;
  }
  .termo {
    margin: 0;
  }
  .termo p {
    margin-top: 3px;
    color: var(--tinta-2);
    line-height: 1.55;
  }
  @media (pointer: coarse) {
    .miudo .trecho {
      margin-block: -13px;
      padding-block: 13px;
    }
  }
  @media (max-width: 480px) {
    label em small {
      display: block;
    }
    /* Sozinho na linha, o botão sem moldura alinha pela letra. */
    .paga .solto {
      padding-inline: 0;
    }
  }
</style>
