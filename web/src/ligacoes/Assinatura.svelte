<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { voltaAoCadastro } from '../acesso/deixada.svelte';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { naAba } from '../nucleo/caixa';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import CampoCupom from './CampoCupom.svelte';
  import Compra from './Compra.svelte';
  import ListaDePlanos from './ListaDePlanos.svelte';
  import { andamento, COBRADA, comoPaga, cupomParado, diaDoAumento, escolhe, escolhidoAntes, leva, MARCADO, noDia, nuncaPagou, oQuePaga, PAGINA, pendente, planoDeSaida, porQuanto, porQueNao, respondeu, situa, sobra, voltaA, VOLTAS, voltouParte, type Conta, type Volta } from './assinatura';
  import { DE_VOLTA } from './tipos';
  import { dizTroca } from './mudar';

  /** A assinatura da Silvea. O cartão se digita na página do Stripe, e quem diz que pagou é o servidor, nunca a volta do navegador. */
  interface Props { c: Conta; /** Na tela de pagar para entrar, a frase do alto é da tela, e quem comemora é o sistema que abre. */ entrada?: boolean; /** O que já deu errado antes de esta tela aparecer. */ houve?: string; volta?: Volta; /** A janela de mudar o plano, aberta daqui ou de um limite cheio. */ mudar?: { gente: boolean; de?: Origem } | null; onmudou: (c: Conta) => void }
  let { c, entrada = false, houve = '', volta = $bindable(''), mudar = $bindable(null), onmudou }: Props = $props();
  const dita = $derived(situa(c, sessao.hoje, sessao.fuso));
  const s = $derived(c.assinatura);
  const falta = $derived(pendente(c));
  /** Guardado nesta aba: quem marca um plano, vai ao Stripe e volta encontra o que marcou. */
  let tocado = $state(naAba.le(MARCADO));
  const plano = $derived(planoDeSaida(c, tocado));
  const escolhido = $derived(c.planos.find((p) => p.id === plano));
  let indo = $state<'pagar' | 'portal' | null>(null);
  // svelte-ignore state_referenced_locally
  let erro = $state(houve);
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
      if (ehErro(e, 'cobranca_desligada', 'ja_assina', 'plano_nao_cabe', 'plano_desconhecido', 'termos_mudaram', 'sem_assinatura', 'falta_nota')) await pergunta().catch(() => {});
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
      return void sessao.abre().catch(() => {}).then(voltaAoCadastro);
    }
    volta = falta ? '' : 'demora';
  }
  let largando = $state(false);
  let doPlano = $state<HTMLButtonElement>();
  /** Desiste da troca marcada: o plano de hoje segue como está. */
  async function larga(): Promise<void> {
    largando = true;
    erro = '';
    try {
      onmudou(await pede<Conta>('DELETE', '/assinatura/mudar', undefined, { repete: false }));
      avisos.mostra('Você desistiu da troca. O plano continua como está.');
      void tick().then(() => doPlano?.focus({ preventScroll: true }));
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'nada_marcado', 'sem_assinatura', 'cobranca_desligada', 'conferindo')) await pergunta().catch(() => {});
    }
    largando = false;
  }
  /** O cartão ainda não respondeu sobre a troca: pergunta de tempos em tempos, e o sistema se acerta quando ela vale. */
  $effect(() => {
    if (!c.mudando) return;
    const t = setInterval(() => void (document.hidden || pergunta().then((n) => (n.mudando ? undefined : sessao.abre().then(voltaAoCadastro))).catch(() => {})), 20_000);
    return () => clearInterval(t);
  });
  onMount(() => {
    // Quem chega de um limite cheio já encontra a janela aberta, com lugar para mais uma pessoa.
    if (rota.parametros.has('mais')) {
      rota.vai(location.pathname, true);
      if (c.muda) mudar = { gente: true };
    }
    const pagou = rota.parametros.get('pagou');
    if (pagou) rota.vai(location.pathname, true);
    if (pagou === 'sim') void confere();
    else if (pagou === 'nao') volta = 'sem';
    // Voltou da página onde se cancela e se troca o cartão: o que está guardado aqui é de antes.
    if (rota.parametros.has('conferir')) {
      rota.vai(location.pathname, true);
      void pergunta().catch(() => {});
    }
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

{#if c.aumento && volta !== 'conferindo'}<div class="volta" role="status"><p><b>{diaDoAumento(c.aumento)}</b> Até lá, nada muda. Se não quiser continuar, cancele antes, daqui mesmo.</p></div>{/if}
{#if c.mudando}<div class="volta" role="status"><span class="girando"></span><p><b>Conferindo o pagamento.</b> Se passou, o plano muda sozinho em alguns minutos.</p></div>{/if}
{#if c.troca && volta !== 'conferindo'}{const t = $derived(dizTroca(c.troca, c))}
  <div class="devolve marcada linha quebra"><p class="cresce"><b>{t.forte}</b> {t.resto}</p><button class="bt" disabled={largando || !!indo} onclick={larga}>{largando ? 'Desistindo' : 'Desistir da troca'}</button></div>
{:else if c.muda && !entrada && volta !== 'conferindo'}
  <div class="linha quebra acoes"><button bind:this={doPlano} class="bt tinta" onclick={(e) => (mudar = { gente: false, de: origemDe(e) })}>Mudar o plano</button><p class="apoio">Outro plano, ou pessoas a mais. A conta aparece antes.</p></div>
{/if}

{#if sessao.jeito === 'sozinho' && !entrada && !c.so_leitura && sobra(c) && sessao.pode('GerenciarUsuarios')}
  <!-- Quem trabalha sozinho não tem Equipe no menu. Comprou lugar para mais gente, o caminho é este. -->
  <div class="devolve marcada linha quebra"><p class="cresce"><b>{sobra(c) === 1 ? 'Cabe mais uma pessoa' : `Cabem mais ${sobra(c)} pessoas`} na clínica.</b> Cada uma entra com o acesso dela, e você escolhe o que ela vê.</p><button class="bt" onclick={() => rota.vai('/equipe')}>Chamar alguém</button></div>
{/if}

{#if escolhe(c) && volta !== 'conferindo' && volta !== 'demora'}
  <section aria-labelledby="assinar">
    <h2 id="assinar">{s ? 'Assinar de novo' : entrada ? 'O plano' : 'Assinar'}</h2>
    <ListaDePlanos planos={c.planos} valor={plano} nome="plano" preso={!!indo} cabe={(p) => p.cabe} onmuda={(p) => naAba.poe(MARCADO, (tocado = p.id))}
      diz={(p) => (p.cabe ? leva(p) + (entrada ? (p.id === (tocado ?? escolhidoAntes(c)) ? ', o que você escolheu' : '') : p.id === c.plano?.id ? ', o de hoje' : '') : porQueNao(p, c.pessoas))}>
      {#snippet preco(p)}{#if p.desconto && p.cheio}<s><span class="so-leitor">De </span>{reais(p.cheio)}</s><span class="so-leitor"> por </span>{/if}{reais(p.valor)}{/snippet}
    </ListaDePlanos>
    <CampoCupom cupom={c.cupom ?? null} parado={cupomParado(c, escolhido)} preso={!!indo} {onmudou} />
    <Compra {c} {entrada} preso={!!indo} {onmudou} onpronto={() => abre('pagar')} />
    {#if escolhido && c.nota !== null}
      <p class="quando"><b>{oQuePaga(escolhido)}.</b>{' '}{#if escolhido.desconto}<b>{porQuanto(escolhido)}</b>{' '}{/if}{c.comeca_em ? `A primeira cobrança é em ${noDia(c.comeca_em)}, depois do teste. Daí em diante, uma por mês.` : 'A primeira cobrança é agora. Daí em diante, uma por mês.'} Dá para cancelar quando quiser.{#if nuncaPagou(c)}{' '}Não gostou nos primeiros 7 dias, a Silvea devolve tudo.{/if}</p>
      <div class="linha quebra"><button class="bt tinta" disabled={!!indo} onclick={() => abre('pagar')}>{#if indo === 'pagar'}<span class="girando"></span>Abrindo{:else}{c.abertas ? 'Continuar o pagamento' : 'Ir para o pagamento'}{/if}</button></div>
      <p class="miudo">O cartão é digitado na {PAGINA}, e a Silvea não vê o número. Ao continuar, você aceita os <button type="button" class="trecho" onclick={(e) => (lendo = origemDe(e))}>termos de uso</button> em nome da clínica.</p>
    {:else if !escolhido}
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
    <p class="miudo">{indo ? 'Abrindo' : 'Abre'} a {PAGINA}.</p>
    {#if s.devolve_ate && !s.pediu}<div class="devolve linha quebra"><p class="cresce"><b>Não era o que você esperava?</b> Até {noDia(s.devolve_ate)}, a Silvea devolve tudo o que você pagou.</p><button class="bt" onclick={(e) => ajuda.abre({ ...DE_VOLTA, de: origemDe(e), mandou: () => void le<Conta>('/assinatura').then(onmudou, () => {}) })}>Pedir de volta</button></div>{/if}
  </section>
{/if}
{#if s?.pediu && volta !== 'conferindo'}{const a = $derived(andamento(s.pediu, sessao.fuso))}<div class="devolve pediu linha quebra" role="status"><p class="cresce"><b>{a.forte}</b> {a.resto}</p><button class="bt" onclick={() => rota.vai(`/ajuda/${s.pediu!.id}`)}>{a.botao}</button></div>{/if}
{#if ir}<p class="abriu" role="status">A página do pagamento não abriu? <a href={ir} rel="noopener noreferrer">Abrir a página</a></p>{/if}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

{#if c.faturas.length}
  <section aria-labelledby="cobrancas">
    <h2 id="cobrancas">Últimas cobranças</h2>
    <ul>{#each c.faturas.slice(0, 6) as f (f.id)}{const e = $derived(COBRADA[f.situacao])}<li><span class="cresce"><b>{reais(f.valor)}</b><small>{diaCurto(f.de)} a {diaCurto(f.ate)}</small></span><span class={['etiqueta', e.tom]}>{e.t}{f.situacao === 'paga' && f.paga_em ? ` em ${diaCurto(f.paga_em)}` : ''}</span>{#if voltouParte(f)}<span class="etiqueta">{voltouParte(f)}</span>{/if}{#if f.ver}<a class="ver" href={f.ver} target="_blank" rel="noopener noreferrer" aria-label="{e.ver} de {diaCheio(f.de)}">{e.ver}</a>{/if}</li>{/each}</ul>
  </section>
{/if}

{#if c.nota !== undefined && !escolhe(c) && volta !== 'conferindo'}<Compra {c} {entrada} {onmudou} />{/if}

{#if mudar}{#await import('./MudaPlano.svelte') then { default: MudaPlano }}<MudaPlano {c} gente={mudar!.gente} de={mudar!.de} onfecha={() => (mudar = null)} {onmudou} onpergunta={pergunta} oncartao={() => abre('portal')} ontermos={(o) => (lendo = o)} />{/await}{/if}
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
  li b,
  li small {
    display: block;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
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
  .marcada {
    max-width: 640px;
    margin: 0 0 26px;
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
    /* Sozinho na linha, o botão sem moldura alinha pela letra. */
    .paga .solto {
      padding-inline: 0;
    }
  }
  .pediu {
    margin-bottom: 24px;
  }
</style>
