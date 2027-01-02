<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { instalado } from '../nucleo/aparelho';
  import { avisos } from '../nucleo/avisos.svelte';
  import { noAndroid } from '../nucleo/noapp';
  import { sessao } from '../nucleo/sessao.svelte';
  import { ate, comeca, dizHoras, HORAS, mostra, podeIr, ROTA, type Nuvem } from './nuvem';

  /**
   * O certificado em nuvem. Escolhe o aplicativo, autoriza no celular, e por algumas horas o PIN basta.
   * `noPin` é a mesma peça dentro da janela do PIN, quando a autorização acabou: só o que resolve, e `onpronto` segue.
   */
  const { noPin = false, temArquivo = false, onpronto }: { noPin?: boolean; temArquivo?: boolean; onpronto?: (() => void) | undefined } = $props();
  let n = $state.raw<Nuvem | null>(null);
  let qual = $state('');
  let horas = $state(HORAS);
  let erro = $state('');
  let indo = $state(false);
  let vai = $state('');
  /** Esta tela mandou a pessoa ao celular: se o pedido sumir sem virar autorização, ela conta. */
  let foi = false;
  function recebe(v: Nuvem): void {
    n = v;
    qual ||= comeca(v);
    if (v.estado === 'pedida') return;
    if (foi && v.estado === 'viva') {
      avisos.mostra(`Autorizado até ${ate(v, sessao.fuso)}. Agora é só o PIN.`);
      onpronto?.();
    } else if (foi) erro = 'A autorização não veio. Nada mudou. Tente de novo.';
    foi = false;
    vai = '';
  }
  async function busca(): Promise<void> {
    try {
      recebe(await le<Nuvem>(ROTA));
    } catch (e) {
      if (!n) erro = recado(e);
    }
  }
  onMount(() => void busca());
  // Enquanto espera o celular, pergunta a cada três segundos. Voltou para esta aba, pergunta na hora.
  $effect(() => {
    if (n?.estado !== 'pedida') return;
    const t = setInterval(() => void (document.hidden || busca()), 3000);
    const volta = (): void => void (document.hidden || busca());
    document.addEventListener('visibilitychange', volta);
    return () => {
      clearInterval(t);
      document.removeEventListener('visibilitychange', volta);
    };
  });
  async function autoriza(): Promise<void> {
    if (!qual || indo) return;
    indo = true;
    erro = '';
    // A aba abre no toque, antes da resposta: depois dela o navegador barra. Instalada, a Silvea não tem abas.
    const aba = instalado() ? null : window.open('', '_blank');
    try {
      const r = await pede<{ vai: string }>('POST', ROTA, { prestador: qual, horas }, { repete: false });
      if (!podeIr(r.vai)) throw new Error('endereço do prestador');
      vai = r.vai;
      foi = true;
      if (aba) {
        aba.opener = null;
        aba.location.replace(vai);
      } else location.assign(vai);
      await busca();
    } catch (e) {
      aba?.close();
      erro = recado(e);
    }
    indo = false;
  }
  async function manda(metodo: 'POST' | 'DELETE', rota: string, corpo: object, diz: string): Promise<boolean> {
    if (indo) return false;
    indo = true;
    erro = '';
    foi = false;
    try {
      recebe(await pede<Nuvem>(metodo, rota, corpo));
      if (diz) avisos.mostra(diz);
      return true;
    } catch (e) {
      erro = recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  async function noPapel(): Promise<void> {
    if (await manda('POST', `${ROTA}/papel`, {}, 'Nesta entrada, o papel sai com a linha para assinar à mão.')) onpronto?.();
  }
  const escolhido = $derived(n?.prestadores.find((p) => p.id === qual));
</script>

{#snippet escolhe()}
  {#if noAndroid}<p>No aplicativo ainda não dá para autorizar. Entre na Silvea pelo navegador para assinar com ele.</p>
  {:else if n!.prestadores.length}
    {#if n!.prestadores.length > 1}<div class="linha quebra" role="group" aria-label="Onde está o seu certificado">{#each n!.prestadores as p (p.id)}<button type="button" class="pilula" aria-pressed={qual === p.id} onclick={() => (qual = p.id)}>{p.nome}</button>{/each}</div>{/if}
    {#if escolhido}<p>{escolhido.como}</p>{/if}
    <div class="linha quebra" role="group" aria-label="Por quanto tempo"><small>Vale por</small>{#each n!.horas as h (h)}<button type="button" class="pilula" aria-pressed={horas === h} onclick={() => (horas = h)}>{dizHoras(h)}</button>{/each}</div>
    <button type="button" class="bt tinta" disabled={!qual || indo} onclick={autoriza}>{#if indo}<span class="girando"></span>{/if}Autorizar no celular</button>
  {:else}<p>O {n!.certificado?.nome ?? 'prestador'} não está disponível agora. O papel sai com a linha para assinar à mão{temArquivo ? ', ou com o arquivo' : ''}.</p>{/if}
{/snippet}

{#if n && mostra(n)}
  <section class={{ cartao: !noPin }} aria-label="Certificado em nuvem" aria-live="polite">
    {#if n.estado === 'pedida'}
      <div class="linha larga"><b>Esperando o seu sim</b><span class="girando"></span></div>
      <p>Abra o {n.nome} no celular e confirme. Esta tela muda sozinha.</p>
      <div class="linha">{#if vai}<a class="bt" href={vai} target="_blank" rel="noreferrer">Abrir a página de novo</a>{/if}<button type="button" class="bt" disabled={indo} onclick={() => manda('DELETE', ROTA, {}, '')}>Desistir</button></div>
    {:else if n.estado === 'viva'}
      <div class="linha larga"><b>{n.certificado?.titular}</b><span class="etiqueta feito">assinando</span></div>
      <small>{n.certificado?.documento}, pelo {n.nome}</small>
      <p>Até {ate(n, sessao.fuso)}, o PIN basta. Saiu da Silvea, acaba na hora.{temArquivo ? ' Enquanto durar, é ele que assina no lugar do arquivo.' : ''}</p>
      {#if !noPin}<div class="linha"><button type="button" class="bt" disabled={indo} onclick={() => manda('DELETE', ROTA, {}, 'Encerrado. Para assinar de novo, autorize no celular.')}>Encerrar agora</button></div>{/if}
    {:else}
      <b>{noPin ? 'Falta o seu sim no celular' : 'Certificado em nuvem'}</b>
      {#if n.estado === 'papel'}<p>Nesta entrada, o papel sai com a linha para assinar à mão. Para voltar a assinar com o certificado, autorize.</p>
      {:else if noPin}<p>Nada foi assinado, e o que você escreveu continua aqui.</p>
      {:else if !n.certificado}<p>Ele mora num aplicativo do celular. Autorize uma vez, e {pal.receita ? 'receita, atestado' : 'atestado, relatório'} e consulta saem assinados só com o PIN.</p>{/if}
      {@render escolhe()}
      {#if n.certificado && n.estado !== 'papel'}<button type="button" class="bt link" disabled={indo} onclick={noPapel}>Assinar no papel desta vez</button>{/if}
      {#if n.certificado && !noPin}<button type="button" class="bt link" disabled={indo} onclick={() => manda('DELETE', ROTA, { esquece: true }, 'Pronto. O que já foi assinado continua valendo.')}>Não uso mais este certificado</button>{/if}
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </section>
{:else if erro && noPin}<p class="erro" role="alert">{erro}</p>{/if}

<style>
  section {
    display: grid;
    gap: 10px;
    justify-items: start;
  }
  .cartao {
    margin-bottom: 12px;
    padding: 16px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
  }
  .larga {
    width: 100%;
  }
  b {
    font-weight: 600;
  }
  p {
    color: var(--tinta-2);
  }
  .erro {
    color: var(--critico);
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
