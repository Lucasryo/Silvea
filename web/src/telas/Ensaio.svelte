<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { ajuda } from '../nucleo/ajuda.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaLongo } from '../nucleo/tempo';
  import { CORES } from '../pecas/capas/capas';
  import nuvem from '../pecas/capas/nuvem.avif';
  import Rosto from '../pecas/Rosto.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe } from '../pecas/lugar';
  import { comeco } from '../primeiro/chegada.svelte';
  import { BICHO, cobra, EXEMPLO, GENTE, leu, paradas, VALOR, type Parada } from '../primeiro/ensaio';

  /** Uma consulta inteira de mentira, do chegar ao receber. Tudo acontece só nesta tela: ela não sabe gravar. */
  const quem = $derived(pal.bicho ? BICHO : GENTE);
  const u = $derived(sessao.eu!.usuario);
  const atende = $derived(Boolean(u.profissional_id) && sessao.pode('EditarProntuario'));
  const ORDEM = $derived(paradas(atende, sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro') || pal.sozinho));
  const NOME: Record<Parada, string> = $derived({ chegar: 'Chegar', escrever: 'Escrever', papel: pal.receita ? 'Receitar' : 'Entregar', receber: 'Receber' });
  const ONDE: Record<Parada, { onde: string; como: string }> = $derived({
    chegar: { onde: pal.sozinho ? 'Hoje' : 'Agenda', como: atende ? 'O seu dia abre em Hoje, com Atender em cada nome.' : 'Toque no horário e diga que a pessoa chegou. Quem atende vê na hora.' },
    escrever: { onde: 'Atendimento', como: 'Escreva ou dite, do seu jeito. Só o texto é obrigatório para encerrar.' },
    papel: { onde: pal.receita ? 'Receita' : 'Documentos', como: 'Assina com o seu PIN. Sai no papel e no celular de quem foi atendido.' },
    receber: { onde: 'Caixa', como: 'O que entrou já aparece no dia, e o recibo sai junto.' },
  });
  let n = $state(0);
  const fim = $derived(n >= ORDEM.length);
  const agora = $derived(ORDEM[n]);
  let chegou = $state(false);
  let texto = $state('');
  let assinou = $state(false);
  let forma = $state('');
  let paga = $state<'particular' | 'convenio' | null>(null);
  const jeito = $derived(cobra(comeco.v?.recebe ?? null, paga));
  const achou = $derived(leu(texto));
  let titulo = $state<HTMLElement>();
  let t: ReturnType<typeof setInterval> | undefined;
  onMount(() => {
    void comeco.olha(sessao.clinica!.id);
    return () => clearInterval(t);
  });
  async function segue(): Promise<void> {
    clearInterval(t);
    n++;
    if (n >= ORDEM.length) comeco.vi('ensaio');
    scrollTo({ top: 0 });
    await tick();
    titulo?.focus({ preventScroll: true });
  }
  function denovo(): void {
    n = 0;
    chegou = assinou = false;
    texto = forma = '';
    paga = null;
  }
  /** O exemplo se escreve na frente da pessoa, como no ditado. Com o movimento desligado, aparece inteiro. */
  function escreve(): void {
    clearInterval(t);
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return void (texto = EXEMPLO);
    const p = EXEMPLO.split(' ');
    let i = 0;
    texto = '';
    t = setInterval(() => {
      texto = p.slice(0, ++i).join(' ');
      if (i >= p.length) clearInterval(t);
    }, 55);
  }
</script>

<div class="selo sem-papel" role="note"><b>Ensaio</b><span class="cresce">{quem.nome} não existe, e nada fica gravado.</span><button class="bt" onclick={() => rota.vai('/hoje')}>Sair<span class="resto"> do ensaio</span></button></div>
<div class="pagina palco">
  <ol class="trilho" aria-label="O caminho">{#each ORDEM as p, i (p)}<li class={{ ok: i < n, aqui: i === n }} aria-current={i === n ? 'step' : undefined}><i>{#if i < n}<Icone nome="certo" />{:else}{i + 1}{/if}</i>{NOME[p]}</li>{/each}</ol>

  {#key n}
    <section class="cena surge">
      {#if !fim}
        <header class="quem"><Rosto nome={quem.nome} t={38} /><span class="cresce"><b>{quem.nome}</b><small>{quem.idade}, às {quem.hora}</small></span>{#if chegou}<span class="ja surge">{n > 0 && agora !== 'receber' ? 'Em atendimento' : agora === 'receber' ? 'De saída' : 'Chegou agora'}</span>{/if}</header>
      {/if}
      {#if agora === 'chegar'}
        <h1 tabindex="-1" bind:this={titulo}>{chegou ? (atende ? 'Agora é com você' : 'Quem atende já viu') : `${quem.nome} acabou de chegar`}</h1>
        <p class="apoio">{chegou ? (atende ? 'Toque em Atender, e a consulta abre com a ficha ao lado.' : 'O nome apareceu na tela de quem atende, com a hora. Quando a consulta acabar, a pessoa volta para você receber.') : 'Diga que chegou, e a espera começa a contar.'}</p>
        <div class="gestos">{#if !chegou}<button class="bt tinta grande" onclick={() => (chegou = true)}>Chegou</button>{:else}<button class="bt tinta grande" onclick={segue}>{atende ? 'Atender' : 'A consulta acabou'}</button>{/if}</div>
      {:else if agora === 'escrever'}
        <h1 tabindex="-1" bind:this={titulo}>Escreva do seu jeito</h1>
        <p class="apoio">Uma caixa só, sem título para preencher. Na consulta de verdade, dá para ditar.</p>
        <textarea class="entrada" rows="6" maxlength="2000" aria-label="A evolução do ensaio" placeholder="O que aconteceu na {pal.ato}" bind:value={texto} oninput={() => clearInterval(t)}></textarea>
        {#if achou}<p class="leu surge"><span>A Silvea leu</span><b>{achou}</b></p>{/if}
        <div class="gestos"><button class="bt tinta grande" disabled={!texto.trim()} onclick={segue}>Encerrar</button>{#if !texto.trim()}<button class="bt grande" onclick={escreve}>Escrever um exemplo</button>{/if}</div>
      {:else if agora === 'papel'}
        <h1 tabindex="-1" bind:this={titulo}>{assinou ? 'Assinado' : pal.receita ? 'A receita' : 'A declaração'}</h1>
        <p class="apoio">{assinou ? 'De verdade, ela vai para a impressora e para o celular, com código de conferência.' : 'É assim que sai, com o nome da clínica no alto.'}</p>
        <article class={['folha sempre-claro', { assinou }]} aria-label="A folha do ensaio">
          <em aria-hidden="true">Ensaio</em>
          <header><b>{sessao.clinica!.nome}</b><small>{diaLongo(sessao.hoje)}</small></header>
          <p class="para">{quem.nome}</p>
          {#if pal.receita}<p><b>Remédio de exemplo</b><br />O modo de usar é você quem escreve.</p>{:else}<p>Declaro que {quem.nome} esteve aqui hoje, às {quem.hora}.</p>{/if}
          <footer>{#if assinou}<svg class="risca" viewBox="0 0 180 44" aria-hidden="true"><path pathLength="1" d="M8 34C16 10 26 2 30 9c5 9-16 24-9 27 8 3 14-16 20-16 5 0-4 15 2 15 7 0 9-15 15-15s-5 14 2 14c8 0 12-26 19-27 6 0-11 27-3 27 7 0 9-12 15-12 5 0-3 11 3 11 9 0 16-13 26-12 8 1-2 11 8 10 11-1 22-9 44-10" /></svg>{/if}<small>{u.nome}</small></footer>
        </article>
        <div class="gestos">{#if !assinou}<button class="bt tinta grande" onclick={() => (assinou = true)}>Assinar</button><span class="apoio">De verdade, pede o seu PIN.</span>{:else}<button class="bt tinta grande" onclick={segue}>{ORDEM.includes('receber') ? 'Ir para a conta' : 'Terminar'}</button>{/if}</div>
      {:else if agora === 'receber'}
        <h1 tabindex="-1" bind:this={titulo}>{forma ? 'Recebido' : jeito === 'pergunta' ? 'Quem paga?' : jeito === 'convenio' ? 'Nada a cobrar agora' : 'Falta receber'}</h1>
        {#if jeito === 'pergunta'}
          <p class="apoio">De verdade, isto já vem dito desde a hora de marcar.</p>
          <div class="formas"><button class="forma" onclick={() => (paga = 'particular')}><b>Particular</b><small>{quem.nome} paga agora</small></button><button class="forma" onclick={() => (paga = 'convenio')}><b>Convênio</b><small>A consulta vai para o lote do mês</small></button></div>
        {:else if jeito === 'convenio'}
          <p class="apoio">A consulta entra no lote do convênio. No fim do mês, a Silvea mostra o que mandar e avisa quando o pagamento atrasa.</p>
          <div class="conta"><span class="cresce">Consulta, convênio de exemplo</span><b>No lote do mês</b></div>
          <div class="gestos"><button class="bt tinta grande" onclick={segue}>Pôr no lote</button></div>
        {:else}
          <p class="apoio">{forma ? 'O recibo já pode sair, no papel ou no celular.' : 'Diga como foi pago.'}</p>
          <div class="conta"><span class="cresce">Consulta de exemplo</span><b>{reais(VALOR)}</b>{#if forma}<span class="ja surge">{forma}</span>{/if}</div>
          {#if forma}<div class="gestos"><button class="bt tinta grande" onclick={segue}>Terminar</button></div>
          {:else}<div class="formas tres">{#each ['Pix', 'Cartão', 'Dinheiro'] as f (f)}<button class="forma" onclick={() => (forma = f)}><b>{f}</b></button>{/each}</div>{/if}
        {/if}
      {:else}
        <img class="ceu" src={nuvem} alt="" style:background-color={CORES.nuvem} />
        <h1 tabindex="-1" bind:this={titulo}>Você já sabe o caminho</h1>
        <p class="apoio">{quem.nome} sumiu, e a clínica ficou como estava. Com o primeiro {pal.um} de verdade, é isto:</p>
        <dl>{#each ORDEM as p, i (p)}<div class="sobe" style:--i={i}><dt>{NOME[p]}</dt><dd>{ONDE[p].como}</dd></div>{/each}</dl>
        <div class="gestos"><button class="bt tinta grande" onclick={() => rota.vai('/hoje')}>Ir para Hoje</button><button class="bt grande" onclick={denovo}>Ensaiar de novo</button></div>
      {/if}
    </section>
  {/key}
  <p class="pe">{#if agora}<span class="cresce">No dia a dia, em <a href="/{agora === 'chegar' ? (pal.sozinho ? 'hoje' : 'agenda') : agora === 'escrever' ? 'atendimento' : agora === 'papel' ? (pal.receita ? 'receita' : 'documentos') : 'caixa'}" {@attach liga}>{ONDE[agora].onde}</a>.</span>{/if}<button class="bt link" onclick={(e) => ajuda.abre({ assunto: 'Consulta de ensaio', texto: agora ? `Estou no ensaio, em "${NOME[agora]}", e ` : 'Terminei o ensaio e ', de: origemDe(e) })}>Falar com a Silvea</button></p>
</div>

<style>
  .selo {
    position: sticky;
    top: 0;
    z-index: 3;
    display: flex;
    align-items: center;
    gap: 6px 12px;
    padding: 9px 20px;
    border-bottom: 2px dashed var(--cor);
    background: var(--suave);
  }
  .selo b {
    padding: 3px 10px;
    border-radius: 99px;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 13px;
    font-weight: 650;
  }
  .palco {
    display: grid;
    gap: 20px;
    max-width: 680px;
    margin: 0 auto;
  }
  .trilho {
    display: flex;
    gap: 4px;
  }
  .trilho li {
    position: relative;
    display: grid;
    flex: 1;
    justify-items: center;
    gap: 6px;
    color: var(--tinta-3);
    font-size: 13px;
    font-weight: 500;
  }
  .trilho li:not(:last-child)::after {
    content: '';
    position: absolute;
    top: 13px;
    left: calc(50% + 18px);
    width: calc(100% - 32px);
    height: 2px;
    background: linear-gradient(var(--cor), var(--cor)) no-repeat left / 0 100% var(--linha);
    transition: background-size 420ms var(--curva);
  }
  .trilho .ok:not(:last-child)::after {
    background-size: 100% 100%;
  }
  .trilho i {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 1.5px solid var(--linha-forte);
    border-radius: 50%;
    background: var(--papel);
    font-size: 13px;
    font-style: normal;
    font-weight: 600;
  }
  .trilho .aqui {
    color: var(--tinta);
  }
  .trilho .aqui i {
    border-color: var(--cor);
    box-shadow: 0 0 0 4px var(--suave);
  }
  .trilho .ok i {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .cena {
    display: grid;
    gap: 10px;
    padding: 20px 24px 24px;
    border: 1px solid var(--linha);
    border-radius: 20px;
    background: var(--papel);
    box-shadow: var(--sombra);
    overflow: hidden;
  }
  .quem {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 8px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--linha);
  }
  .quem b,
  .quem small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  .quem small,
  .forma small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ja {
    padding: 4px 10px;
    border-radius: 99px;
    background: var(--feito-suave);
    color: var(--feito);
    font-size: 12.5px;
    font-weight: 600;
  }
  h1 {
    font-size: 24px;
    font-weight: 600;
    letter-spacing: -0.025em;
    line-height: 1.25;
    outline: none;
  }
  .gestos {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin-top: 10px;
  }
  .grande {
    min-height: var(--alvo-g);
    padding-inline: 22px;
  }
  textarea {
    height: auto;
    margin-top: 6px;
    padding-block: 12px;
    font-size: 15px;
    line-height: 1.6;
    resize: vertical;
  }
  .leu {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
    padding: 10px 14px;
    border-left: 3px solid var(--cor);
    border-radius: 0 var(--r) var(--r) 0;
    background: var(--suave);
  }
  .leu span {
    color: var(--tinta-2);
  }
  .folha {
    position: relative;
    display: grid;
    gap: 14px;
    justify-self: center;
    width: min(100%, 380px);
    margin: 10px 0 4px;
    padding: 24px 26px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: 4px;
    background: var(--papel);
    box-shadow: var(--sombra);
    overflow: hidden;
    font-size: 13.5px;
    line-height: 1.55;
  }
  .folha em {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--linha);
    font-size: 74px;
    font-style: normal;
    font-weight: 700;
    letter-spacing: -0.04em;
    rotate: -24deg;
    pointer-events: none;
  }
  .folha > :not(em) {
    position: relative;
  }
  .folha header {
    display: grid;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--linha-forte);
  }
  .folha small {
    color: var(--tinta-2);
    font-size: 12px;
  }
  .folha footer {
    display: grid;
    justify-items: center;
    align-content: end;
    min-height: 58px;
  }
  .folha footer small {
    width: 70%;
    padding-top: 5px;
    border-top: 1px solid var(--tinta-3);
    text-align: center;
  }
  /* A assinatura se escreve sozinha, uma vez. */
  .risca {
    width: 168px;
    height: 41px;
    margin-bottom: -8px;
    overflow: visible;
    fill: none;
    stroke: var(--tinta);
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-dasharray: 1;
    animation: risca 900ms var(--curva) both;
  }
  @keyframes risca {
    from {
      stroke-dashoffset: 1;
    }
  }
  .conta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    margin-top: 6px;
    padding: 14px 16px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .conta b {
    font-size: 17px;
    font-variant-numeric: tabular-nums;
  }
  .formas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    gap: 10px;
    margin-top: 8px;
  }
  .formas.tres {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .forma {
    display: grid;
    gap: 2px;
    min-height: 60px;
    padding: 12px 16px;
    border: 1px solid var(--linha-forte);
    border-radius: 14px;
    align-content: center;
    text-align: left;
    transition: translate 220ms var(--curva), border-color 180ms, box-shadow 220ms;
  }
  .tres .forma {
    justify-items: center;
  }
  .forma:hover {
    translate: 0 -2px;
    border-color: var(--cor);
    box-shadow: var(--sombra);
  }
  .ceu {
    width: calc(100% + 48px);
    height: 150px;
    margin: -20px -24px 10px;
    object-fit: cover;
  }
  dl {
    display: grid;
    margin: 6px 0;
  }
  dl div {
    display: grid;
    grid-template-columns: 92px minmax(0, 1fr);
    gap: 12px;
    padding: 11px 0;
  }
  dl div + div {
    border-top: 1px solid var(--linha);
  }
  dt {
    font-weight: 600;
  }
  dd {
    margin: 0;
    color: var(--tinta-2);
    line-height: 1.5;
  }
  .pe {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 16px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .pe a {
    color: var(--link);
    font-weight: 600;
  }
  @media (max-width: 760px) {
    .selo {
      padding: 8px 14px;
      font-size: 13px;
    }
    .cena {
      padding: 16px 16px 20px;
      border-radius: 16px;
    }
    .ceu {
      width: calc(100% + 32px);
      height: 110px;
      margin: -16px -16px 8px;
    }
    .gestos .grande {
      flex: 1;
    }
  }
  @media (max-width: 370px) {
    .resto {
      display: none;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .forma,
    .trilho li::after {
      transition: none;
    }
  }
</style>
