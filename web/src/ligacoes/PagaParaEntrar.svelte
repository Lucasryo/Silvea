<script lang="ts">
  import { naAba } from '../nucleo/caixa';
  import { onMount } from 'svelte';
  import { pede, recado } from '../nucleo/api';
  import { DIRETO } from '../nucleo/direto';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Eu } from '../nucleo/tipos';
  import { CORES } from '../pecas/capas/capas';
  import luz from '../pecas/capas/luz.avif';
  import Espera from '../pecas/novas/Espera.svelte';
  import { origemDe } from '../pecas/lugar';
  import Logo from '../pecas/Logo.svelte';
  import { escolhe, escolhidoAntes, oQuePaga, PAGINA, planoDeSaida, situa, type Conta, type Volta } from './assinatura';
  import Assinatura from './Assinatura.svelte';

  /** A clínica nasceu pelo site e o primeiro pagamento ainda não entrou. Só esta tela abre, e ela dá lugar ao sistema quando o servidor diz que pagou. */
  const { eu }: { eu: Eu } = $props();
  const cuida = $derived(sessao.pode('ConfigurarModulos'));
  const f = new Fonte<Conta>(() => '/assinatura');
  let volta = $state<Volta>('');
  /** Vem da abertura com o plano escolhido e os termos aceitos: não há o que perguntar de novo antes do pagamento. */
  let levando = $state(naAba.le(DIRETO) !== null && !rota.parametros.has('pagou'));
  const indo = $derived(f.v?.planos.find((p) => p.id === planoDeSaida(f.v!)));
  /** O que o servidor disse quando a página do Stripe não abriu: sem isto a pessoa volta para os planos sem saber por quê. */
  let naoAbriu = $state('');
  const dita = $derived(
    volta === 'conferindo' ? { frase: 'Conferindo o pagamento.', resto: 'Costuma levar menos de um minuto. A clínica abre sozinha.' }
      : volta === 'demora' ? { frase: 'Esperando o pagamento chegar.', resto: 'Pode deixar esta página aberta, ou voltar mais tarde.' }
        : f.v && situa(f.v, sessao.hoje, sessao.fuso),
  );
  /** A resposta da Silvea se lê daqui mesmo: quem não consegue pagar é quem mais precisa dela. */
  const naAjuda = $derived(rota.pedacos[0] === 'ajuda');
  const PASSOS = [`Você digita o cartão na ${PAGINA}.`, 'A clínica abre sozinha, em menos de um minuto.', 'Poucos passos levam ao primeiro horário marcado.'];
  function chegou(c: Conta): void {
    f.v = c;
    // O servidor já soltou a clínica: a sessão nova traz o sistema no lugar desta tela.
    if (!c.a_pagar) void sessao.abre().catch(() => {});
  }
  onMount(() => {
    if (!cuida) return;
    naAba.tira(DIRETO);
    void f.olha().then(() => {
      if (!f.v) return void (levando = false);
      chegou(f.v);
      if (levando) void leva(f.v);
    });
  });
  async function leva(c: Conta): Promise<void> {
    const plano = planoDeSaida(c);
    // Só o plano que a pessoa escolheu lá. Qualquer dúvida volta para a tela, que mostra tudo.
    // Sem os dados da nota não se paga: a tela pergunta antes.
    if (c.a_pagar && c.nota !== null && escolhe(c) && !c.abertas && plano && plano === escolhidoAntes(c)) {
      try {
        const { ir } = await pede<{ ir: string }>('POST', '/assinatura/pagar', { plano, termos: c.termos.versao }, { repete: false });
        location.assign(ir);
        await new Promise((r) => setTimeout(r, 4000));
        await f.olha();
      } catch (e) {
        naoAbriu = recado(e);
      }
    }
    levando = false;
  }
  $effect(() => (cuida ? ajuda.liga((onde) => rota.vai(onde)) : undefined));
</script>

{#snippet falar(principal: boolean)}<button class={['bt', { tinta: principal }]} onclick={(e) => ajuda.abre({ assunto: 'Começar a usar a Silvea', texto: volta ? 'Já paguei, a clínica ainda não abriu e ' : 'Estou no pagamento e ', de: origemDe(e) })}>Falar com a Silvea</button>{/snippet}

<svelte:window onpageshow={(e) => { if (e.persisted) { levando = false; void f.olha(); } }} />
<header class="linha"><Logo t={28} /><strong class="corta">{eu.clinica.nome}</strong><span class="cresce"></span>{#if ajuda.respostas && !naAjuda}<a class="bt" href="/ajuda" {@attach liga}>Ler a resposta</a>{/if}<button class="bt solto" onclick={() => sessao.sai()}>Sair</button></header>

{#if cuida && naAjuda}
  <main class="ajuda"><a class="bt solto volta" href="/meu-plano" {@attach liga}>Voltar ao pagamento</a>{#await import('./Ajuda.svelte') then { default: Ajuda }}<Ajuda />{/await}</main>
{:else if cuida && levando}
  <main class="so"><div class="sobe conta" role="status"><span class="girando"></span><h1>Abrindo o pagamento.</h1>{#if indo}<p class="plano">{oQuePaga(indo)}</p>{/if}<p class="chama">O cartão é digitado na {PAGINA}. Quando o pagamento passar, a clínica abre sozinha.</p></div></main>
{:else if cuida}
  <main class="dupla">
    <div class="conta">
      {#if !f.v}<Espera {f} n={5} />
      {:else if !f.v.ligada}
        <div class="sobe"><h1>Falta só combinar o pagamento.</h1><p class="chama">A clínica já está montada. A Silvea não está recebendo por aqui agora: uma pessoa combina com você e abre a clínica.</p></div>
        <div class="linha sobe" style:--i="1">{@render falar(true)}</div>
      {:else}
        <div class="sobe" role="status">{#if volta === 'conferindo'}<span class="girando"></span>{/if}<h1>{dita!.frase}</h1><p class="chama">{dita!.resto}</p></div>
        {#if volta === 'conferindo' || volta === 'demora'}{#await import('../primeiro/Adianta.svelte') then { default: Adianta }}<Adianta />{:catch}{''}{/await}{/if}
        <div class="sobe" style:--i="1"><Assinatura c={f.v} entrada houve={naoAbriu} bind:volta onmudou={chegou} /></div>
        <p class="duvida">Ficou com alguma dúvida? {@render falar(false)}</p>
      {/if}
    </div>
    {#if f.v?.ligada}
      <aside class="sobe" style:--i="2">
        <img src={luz} alt="" style:background-color={CORES.luz} />
        <div class="depois"><h2>O que acontece agora</h2><ol>{#each PASSOS as p, i (p)}<li><b>{i + 1}</b><span>{p}</span></li>{/each}</ol></div>
      </aside>
    {/if}
  </main>
{:else}
  <main class="so"><div class="sobe"><h1>A clínica ainda não abriu.</h1><p class="chama">Falta o primeiro pagamento. Quem cuida do sistema na clínica resolve isso, e aí você entra com esta mesma senha.</p><button class="bt" onclick={() => location.reload()}>Ver se já abriu</button></div></main>
{/if}
{#if ajuda.pedido}{#await import('./PedeAjuda.svelte') then { default: PedeAjuda }}<PedeAjuda tela={undefined} />{/await}{/if}

<style>
  header {
    gap: 12px;
    padding: 20px 28px;
    color: var(--tinta-2);
  }
  strong {
    min-width: 0;
    padding-left: 12px;
    border-left: 1px solid var(--linha-forte);
    font-weight: 500;
  }
  main {
    padding: 24px 28px 56px;
  }
  .dupla {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 400px);
    gap: 32px 64px;
    align-items: start;
    max-width: 1120px;
    margin: 0 auto;
  }
  .dupla:not(:has(aside)) {
    grid-template-columns: minmax(0, 640px);
    justify-content: center;
  }
  .conta .girando {
    display: block;
    width: 20px;
    height: 20px;
    margin-bottom: 14px;
  }
  h1 {
    font-size: 28px;
    letter-spacing: -0.025em;
    line-height: 1.2;
    text-wrap: balance;
  }
  .plano {
    margin-top: 6px;
    font-size: 17px;
    font-weight: 600;
  }
  .chama {
    max-width: 52ch;
    margin: 8px 0 24px;
    color: var(--tinta-2);
    font-size: 16px;
    line-height: 1.5;
  }
  .duvida {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
    padding-top: 16px;
    border-top: 1px solid var(--linha);
    max-width: 640px;
    color: var(--tinta-2);
  }
  aside {
    border: 1px solid var(--linha);
    border-radius: 20px;
    overflow: hidden;
  }
  img {
    width: 100%;
    display: block;
    height: 190px;
    object-fit: cover;
  }
  .depois {
    padding: 18px 22px 14px;
  }
  h2 {
    margin-bottom: 8px;
    font-size: 15px;
    font-weight: 600;
  }
  li {
    display: flex;
    gap: 12px;
    padding: 8px 0;
    line-height: 1.45;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li b {
    width: 1ch;
    flex: none;
    color: var(--tinta-2);
    font-weight: 600;
  }
  .so {
    display: grid;
    place-content: center;
    min-height: calc(100dvh - 90px);
    max-width: 480px;
    margin: 0 auto;
  }
  .ajuda {
    max-width: 960px;
    margin: 0 auto;
  }
  .volta {
    margin-bottom: 8px;
    padding-inline: 0;
  }
  @media (max-width: 900px) {
    header {
      padding: 14px 16px;
    }
    main {
      padding: 14px 16px 40px;
    }
    .dupla {
      grid-template-columns: minmax(0, 1fr);
    }
    img {
      height: 120px;
    }
    h1 {
      font-size: 24px;
    }
  }
</style>
