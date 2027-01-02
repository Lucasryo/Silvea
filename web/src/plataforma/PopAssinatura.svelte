<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { diaCheio, diaCurto, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { comoCobra, dizAumento, dizPedida, dizTroca, estado, naoVoltou, OLHAR, planoCom, sobe, valorVelho, type Assinante, type Faz, type Junto } from './assinaturas';
  import { ha } from './console';
  import { FUSO } from './dados';
  import { daCobranca } from './explica';
  import { posso } from './posso.svelte';

  /** Uma assinatura por inteiro. O que mexe com a clínica diz antes o que acontece, e só sai no segundo toque. */
  interface Props { a: Assinante; dias: number; de: Origem; onfecha: () => void; onfaz: (q: Faz, junto?: Junto) => Promise<string>; onclinica: (id: Id) => void }
  const { a, dias, de, onfecha, onfaz, onclinica }: Props = $props();
  let passo = $state<'' | 'leitura' | 'cancela' | 'devolve'>('');
  let quais = $state<string[]>([]);
  let motivo = $state('');
  let codigo = $state('');
  const pagas = $derived(a.devolver?.pagas ?? []);
  const volta = $derived(pagas.filter((p) => quais.includes(p.id)).reduce((t, p) => t + p.valor, 0));
  function devolver(): void {
    passo = 'devolve';
    erro = motivo = codigo = '';
    quais = pagas.slice(0, 1).map((p) => p.id);
  }
  let aviso = $state('O pagamento da Silvea ainda não passou. Nada se perdeu: dá para ler, imprimir e levar tudo. Depois que o pagamento entra, tudo volta sozinho.');
  let indo = $state(false);
  let erro = $state('');
  async function faz(q: Faz, fecha?: () => void): Promise<void> {
    indo = true;
    erro = await onfaz(q, q === 'leitura' ? { aviso: aviso.trim() } : q === 'devolve' ? { faturas: quais, motivo: motivo.trim(), codigo: codigo.trim() } : undefined);
    indo = false;
    codigo = '';
    if (erro) return;
    passo = '';
    // A devolução recusada fica à vista, com o motivo: fechar a janela esconderia que o dinheiro não voltou.
    if (q !== 'devolve' || !naoVoltou(a)) fecha?.();
  }
  const quando = $derived(a.leitura_em ? `${diaCheio(partes(a.leitura_em, FUSO).dia)}, às ${horaDe(a.leitura_em, FUSO)}` : '');
  const cobra = $derived(['marcada', 'ativa', 'atrasada'].includes(a.situacao));
  const faltam = $derived(dias - a.dias_atraso);
  const linhas = $derived([
    ['Paga com', comoCobra(a)], ['Próxima cobrança', a.cobra_em && !a.cancela_em ? diaCheio(a.cobra_em) : ''], ['Com desconto até', a.volta_em && a.volta_para ? `${diaCheio(a.volta_em)}, depois ${reais(a.volta_para)}` : ''], ['Pago até', a.pago_ate ? diaCheio(a.pago_ate) : ''],
    ['Conferida', a.visto_em ? ha(a.visto_em) : 'Ainda não'],
  ].filter((l) => l[1]));
</script>

<Pop titulo={a.nome} sub="{planoCom(a)}, {reais(a.valor)} por mês. {estado(a).t}." {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if passo === 'leitura'}
      <form class="pilha surge" onsubmit={(e) => { e.preventDefault(); void faz('leitura', fecha); }}>
        <p>Vale na próxima madrugada, às 3 horas da clínica. Se o pagamento entrar antes, nada acontece. Até lá dá para desistir.</p>
        <label class="campo"><span>O que a clínica vai ler</span><textarea class="entrada" rows="4" required minlength="3" maxlength="300" data-foco bind:value={aviso}></textarea></label>
        <p class="apoio">Ela continua lendo, imprimindo, levando os dados e pagando. Só não grava.</p>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha"><button class="bt critico cresce" disabled={indo || aviso.trim().length < 3}>Marcar para esta madrugada</button><button type="button" class="bt" onclick={() => { passo = ''; erro = ''; }}>Voltar</button></div>
      </form>
    {:else if passo === 'devolve'}
      <form class="pilha surge" onsubmit={(e) => { e.preventDefault(); void faz('devolve', fecha); }}>
        <p>{cobra ? 'A Silvea para de cobrar primeiro, e só depois pede a devolução. Assim ela não é cobrada de novo.' : 'Ela já não é cobrada. A Silvea pede a devolução ao Stripe.'} {naoVoltou(a) ? 'A última tentativa não passou. Se o banco recusar de novo, combine com ela outro jeito de receber.' : 'Se o banco aceitar, o dinheiro vai para o mesmo cartão, e isso não tem volta.'}</p>
        <fieldset><legend>O que devolver</legend>{#each pagas as p (p.id)}<label class="qual"><input type="checkbox" value={p.id} bind:group={quais} /><span class="cresce">{reais(p.valor)}<small>Paga em {diaCheio(p.em)}{p.no_prazo ? ', dentro dos 7 dias' : ''}{p.devolvido ? `. Já voltaram ${reais(p.devolvido)}` : ''}</small></span></label>{/each}</fieldset>
        <label class="campo"><span>Por quê</span><input class="entrada" required minlength="3" maxlength="300" data-foco bind:value={motivo} /></label>
        <label class="campo"><span>O código do seu aplicativo, agora</span><input class="entrada codigo" required inputmode="numeric" autocomplete="one-time-code" maxlength="12" bind:value={codigo} /></label>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha"><button class="bt critico cresce" disabled={indo || !quais.length || motivo.trim().length < 3 || codigo.trim().length < 6}>{cobra ? 'Parar de cobrar e devolver' : 'Devolver'} {reais(volta)}</button><button type="button" class="bt" onclick={() => { passo = ''; erro = ''; }}>Voltar</button></div>
      </form>
    {:else if passo === 'cancela'}
      <div class="pilha surge">
        <p>O Stripe para de cobrar agora, e o que já foi pago não volta. Para devolver também, use Devolver. A clínica continua funcionando, e depois de {plural(dias, 'dia', 'dias')} sem assinatura já pode ficar só para leitura, se alguém decidir.</p>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha"><button class="bt critico cresce" disabled={indo} data-foco onclick={() => faz('cancela', fecha)}>Parar de cobrar agora</button><button class="bt" onclick={() => { passo = ''; erro = ''; }}>Voltar</button></div>
      </div>
    {:else}
      <div class="pilha">
        {#if a.olhar}<div class="fala"><p><b>{OLHAR[a.olhar]}</b></p>{#if posso('cobranca')}<div class="linha quebra">{#if pagas.length}<button class="bt" onclick={devolver}>{a.olhar === 'encerrada' ? 'Devolver' : 'Parar e devolver o resto'}</button>{/if}{#if a.olhar !== 'encerrada'}<button class="bt" onclick={() => { passo = 'cancela'; erro = ''; }}>Só parar de cobrar</button>{/if}<button class="bt solto" disabled={indo} onclick={() => faz('visto')}>{a.olhar === 'encerrada' ? 'Já resolvi' : 'Foi combinado, segue'}</button></div>{/if}</div>{/if}
        {#each a.devolver?.pedidas ?? [] as p, i (i)}<div class="fala"><p>{dizPedida(p)}</p><small>{p.motivo}{p.porque ? `. O Stripe disse: ${p.porque.replace(/\.$/, '')}.` : ''}</small></div>{/each}
        {#if a.so_leitura}<p class="fala">Está só para leitura. Volta sozinha quando o pagamento entrar.</p>
        {:else if a.leitura_em}<div class="fala"><p>Fica só para leitura em {quando}, se não pagar antes.</p>{#if posso('cobranca')}<button class="bt tinta" disabled={indo} onclick={() => faz('desiste')}>Desistir</button>{/if}</div>
        {:else if a.pode_leitura}<div class="fala"><p>{a.situacao === 'cancelada' ? 'Está sem assinatura' : 'Não paga'} há {plural(a.dias_atraso, 'dia', 'dias')}. Já pode ficar só para leitura.</p>{#if posso('cobranca')}<button class="bt" onclick={() => (passo = 'leitura')}>Deixar só para leitura</button>{/if}</div>
        {:else if (a.situacao === 'atrasada' || a.situacao === 'cancelada') && faltam > 0}<p class="fala">Está tudo funcionando. {faltam === 1 ? 'Falta 1 dia' : `Faltam ${faltam} dias`} para alguém poder deixar só para leitura.</p>{/if}
        {#if valorVelho(a)}<div class="fala"><p>O Stripe cobra {reais(a.valor)}, e o contrato diz {reais(a.valor_contrato)}.</p>{#if posso('cobranca')}<button class="bt" disabled={indo || a.valor_contrato <= 0} onclick={() => faz('valor')}>{sobe(a) ? 'Avisar e passar a cobrar' : 'Passar a cobrar'} {reais(a.valor_contrato)}</button><small>{sobe(a) ? 'O preço sobe com 30 dias de aviso, como está nos termos. A gerência recebe um e-mail agora.' : 'Vale a partir da próxima cobrança.'}</small>{/if}</div>{/if}
        {#if a.aumento}<div class="fala"><p>{dizAumento(a)}.</p><small>{a.aumento.avisados ? 'A gerência foi avisada por e-mail.' : 'Ninguém de lá confirmou o e-mail: avise por telefone ou WhatsApp.'} Até {diaCurto(a.aumento.em)}, vale o preço de agora.</small>{#if posso('cobranca')}<button class="bt" disabled={indo} onclick={() => faz('mantem')}>Desistir do aumento</button>{/if}</div>{/if}
        {#if a.troca}<p class="fala">{dizTroca(a)} por mês. Foi a clínica que marcou.</p>{/if}
        {#if a.falhas}{const x = $derived(daCobranca(a.falhou_porque))}<div class="fala"><p><b>{x.t}</b>{a.falhas === 1 ? ', na última vez.' : `, nas últimas ${a.falhas} vezes.`} {x.efeito}</p><small>{x.faz}{#if a.falhou_porque}{" "}O registro diz: {a.falhou_porque.replace(/\.$/, '')}.{/if}</small>{#if x.ir && x.ir.h !== 'assinaturas' && posso('equipe', 'cobranca')}<a class="bt" href="#{x.ir.h}" onclick={fecha}>{x.ir.t}</a>{/if}</div>{/if}
        <dl>{#each linhas as [t, d] (t)}<div><dt>{t}</dt><dd>{d}</dd></div>{/each}</dl>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha quebra resto">{#if posso('cobranca')}<button class="bt" disabled={indo} onclick={() => faz('conferir')}>Conferir agora</button>{/if}<button class="bt solto" onclick={() => { fecha(); onclinica(a.clinica); }}>Ver a ficha</button>{#if posso('cobranca') && pagas.length}<button class="bt solto" onclick={devolver}>Devolver</button>{/if}{#if posso('cobranca') && cobra}<button class="bt solto" onclick={() => { passo = 'cancela'; erro = ''; }}>Parar de cobrar</button>{/if}</div>
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  .fala {
    display: grid;
    gap: 10px;
    justify-items: start;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .fala b {
    font-weight: 600;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  dt,
  small {
    color: var(--tinta-2);
  }
  small {
    font-size: 13px;
  }
  dd {
    margin: 0;
    text-align: right;
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 4px;
    font-weight: 550;
  }
  .qual {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
    cursor: pointer;
  }
  .qual input {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .qual small {
    display: block;
  }
  .codigo {
    max-width: 180px;
    font-size: 17px;
    letter-spacing: 0.12em;
  }
  textarea {
    height: auto;
    padding-block: 10px;
    resize: vertical;
  }
</style>
