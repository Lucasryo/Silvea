<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, ErroApi, pede, recado } from '../nucleo/api';
  import type { Clinica } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import Logo from '../pecas/Logo.svelte';
  import { chama, insiste, type Chave, type Porta } from './porta';
  import { erroDaData, leData, mascaraData, quatro } from './respostas';
  import { tela } from './tela.svelte';
  import type { Aberto } from './tipos';

  const { tem, porta }: { tem: boolean; porta: Porta | null } = $props();
  let clinica = $state.raw<Clinica | null>(null);
  let aberto = $state.raw<Aberto | null>(null);
  let pedeData = $state(false);
  /** Gente abre com a data de nascimento. O animal, com o fim do telefone do tutor: a idade dele costuma ser estimada. */
  let qual = $state<'nascimento' | 'telefone'>('nascimento');
  let data = $state('');
  let fim = $state('');
  let erro = $state('');
  let errou = $state(false);
  /** Cinco erros: o link fechou de vez, e insistir não adianta. */
  let acabou = $state(false);
  /** A clínica está só para leitura: não é erro da pessoa, e pedir a data de novo só a faria gastar tentativas. */
  let agoraNao = $state('');
  let indo = $state(false);

  async function abre(chave?: Chave): Promise<void> {
    indo = true;
    erro = '';
    try {
      aberto = await insiste(() => chama<Aberto>('POST', '/abrir', chave ?? {}), (e) => (tela.semRede = e));
    } catch (e) {
      if (ehErro(e, 'agora_nao')) return void ((agoraNao = recado(e)), (indo = false));
      // Sem a chave ainda, o servidor só diz que não abre e o que perguntar. Aí a tela pergunta.
      if (chave || !ehErro(e, 'link_fechado')) erro = recado(e);
      if (e instanceof ErroApi && (e.corpo as { erro?: { chave?: string } } | undefined)?.erro?.chave === 'telefone') qual = 'telefone';
      errou = Boolean(chave);
      acabou = errou && qual === 'telefone' && ehErro(e, 'muitas_tentativas') && !(e as ErroApi).segundos;
      pedeData = true;
    }
    indo = false;
  }
  /** Veio pela sala: já está aqui, então a chegada é marcada no mesmo toque. */
  async function chegou(chave: Chave): Promise<void> {
    const a = await insiste(() => chama<Aberto>('POST', '/abrir', chave), (e) => (tela.semRede = e));
    if (a.assunto === 'chegada') a.chegada = { ...a.chegada, ...(await insiste(() => chama<typeof a.chegada>('POST', '/chegada'), (e) => (tela.semRede = e))) };
    aberto = a;
    navigator.vibrate?.(30);
  }
  onMount(() => {
    void insiste(() => pede<Clinica>('GET', '/clinica', undefined, { publica: true }), (e) => (tela.semRede = e)).then((c) => {
      clinica = c;
      document.title = c.nome;
    }, (e) => (erro = recado(e)));
    if (tem) void abre();
  });
  const dia = $derived(leData(data));
  const torta = $derived(erroDaData(data));
  const chave = $derived<Chave | null>(qual === 'telefone' ? (fim.length === 4 ? { telefone_final: fim } : null) : dia ? { nascimento: dia } : null);
</script>

{#snippet espera()}<div class="espera" role="status"><Gota t={44} /><span class="so-leitor">Abrindo</span></div>{/snippet}
{#snippet caiu()}<div class="corpo"><h1>A internet caiu no meio.</h1><button class="bt tinta" onclick={() => location.reload()}>Tentar de novo</button></div>{/snippet}
<div class={['agua', { cheia: tela.nivel >= 1 }]} aria-hidden="true" style:transform="translateY({Math.round((1 - tela.nivel) * 100)}%)"><svg viewBox="0 0 760 28" preserveAspectRatio="none" style:transform="translateX({tela.vira ? -8 : 0}%)"><path d="M0 28V15C63 0 127 0 190 13S317 27 380 14 507 0 570 13 697 27 760 14V28Z" /></svg></div>
<main class={['p', { letra: tela.letra, cheia: tela.nivel >= 1 }]}>
  {#if clinica}
    {#if !tela.passo}<header class="linha"><Logo t={22} nome={false} /><b>{clinica.nome}</b></header>{/if}
    {#if aberto?.assunto === 'preconsulta'}{#await import('./Preconsulta.svelte')}{@render espera()}{:then m}<m.default {clinica} nome={aberto.paciente} telefone={aberto.telefone} inicial={aberto.preconsulta} />{:catch}{@render caiu()}{/await}
    {:else if aberto?.assunto === 'chegada'}{#await import('./Vez.svelte')}{@render espera()}{:then m}<m.default {clinica} paciente={aberto.paciente} telefone={aberto.telefone} inicial={aberto.chegada} />{:catch}{@render caiu()}{/await}
    {:else if aberto?.assunto === 'documento'}{#await import('./Documento.svelte')}{@render espera()}{:then m}<m.default {clinica} inicial={aberto.documento} />{:catch}{@render caiu()}{/await}
    {:else if aberto?.assunto === 'orcamento'}{#await import('./Orcamento.svelte')}{@render espera()}{:then m}<m.default {clinica} nome={aberto.paciente} o={aberto.orcamento} />{:catch}{@render caiu()}{/await}
    {:else if aberto?.assunto === 'opiniao'}{#await import('./Opiniao.svelte')}{@render espera()}{:then m}<m.default {clinica} nome={aberto.paciente} inicial={aberto.opiniao} />{:catch}{@render caiu()}{/await}
    {:else if aberto?.assunto === 'agendar'}{#await import('./Marcar.svelte')}{@render espera()}{:then m}<m.default {clinica} nome={aberto.paciente} inicial={aberto.agendar} />{:catch}{@render caiu()}{/await}
    {:else if aberto?.assunto === 'receita'}{#await aberto.receita.cuidado ? import('./Cuidado.svelte') : import('./Receita.svelte')}{@render espera()}{:then m}<m.default {clinica} nome={aberto.paciente} r={aberto.receita} />{:catch}{@render caiu()}{/await}
    {:else if aberto?.assunto === 'plano_alimentar'}{#await import('./Plano.svelte')}{@render espera()}{:then m}<m.default {clinica} nome={aberto.paciente} p={aberto.plano_alimentar} />{:catch}{@render caiu()}{/await}
    {:else if aberto?.assunto === 'para_casa'}{#await import('./Casa.svelte')}{@render espera()}{:then m}<m.default {clinica} nome={aberto.paciente} inicial={aberto.para_casa} />{:catch}{@render caiu()}{/await}
    {:else if porta}{#await import('./Aqui.svelte')}{@render espera()}{:then m}<m.default {clinica} {porta} onachou={chegou} />{:catch}{@render caiu()}{/await}
    {:else if !tem}
      <div class="corpo sobe"><h1>Falta um pedaço do endereço.</h1><p class="diz">Aponte a câmera para o código de novo, ou toque outra vez na mensagem que a clínica mandou.</p></div>
    {:else if agoraNao}
      <div class="corpo sobe"><h1>Agora não dá para abrir.</h1><p class="diz" role="status">{agoraNao}</p><button class="bt" onclick={() => location.reload()}>Tentar de novo</button></div>
    {:else if acabou}
      <div class="corpo sobe"><h1>Este endereço fechou.</h1><p class="diz">{erro}</p></div>
    {:else if pedeData}
      <form class="corpo sobe" onsubmit={(e) => { e.preventDefault(); if (chave && !indo) void abre(chave); }}>
        <h1>É você?</h1>
        {#if qual === 'telefone'}
          <p class="diz">Diga os quatro últimos números do seu telefone, o que você deu na clínica. Assim, só você abre.</p>
          <label class="campo"><span>Fim do telefone</span><!-- svelte-ignore a11y_autofocus --><input class="entrada data" inputmode="numeric" autocomplete="off" maxlength="4" placeholder="0000" autofocus value={fim} oninput={(e) => (fim = e.currentTarget.value = quatro(e.currentTarget.value))} /></label>
        {:else}
          <p class="diz">Diga sua data de nascimento. Assim, só você abre.</p>
          <label class="campo"><span>Dia, mês e ano</span><!-- svelte-ignore a11y_autofocus --><input class="entrada data" inputmode="numeric" autocomplete="off" placeholder="00/00/0000" autofocus value={data} oninput={(e) => { data = mascaraData(e.currentTarget.value); e.currentTarget.value = data; erro = ''; }} aria-invalid={torta ? true : undefined} /></label>
          {#if torta}<p class="erro" role="alert">{torta}</p>{/if}
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if errou && erro}<p class="apoio">Depois de cinco {qual === 'telefone' ? 'tentativas erradas' : 'datas erradas'}, este endereço para de abrir.</p>{/if}
        <div class="chao"><button class="bt tinta todo" disabled={!chave || indo}>{indo ? 'Abrindo' : 'Abrir'}</button></div>
      </form>
    {:else}{@render espera()}{/if}
    <footer class="linha sem-papel"><Gota t={15} /><span>silvea</span>{#if aberto?.telefone}<a href="tel:{aberto.telefone.replace(/\D/g, '')}">Ligar para a clínica</a>{/if}{#if aberto?.encarregado_dados}<span class="dados">Seus dados: {aberto.encarregado_dados}</span>{/if}</footer>
  {:else if erro}<div class="corpo"><h1>Não deu para abrir.</h1><p class="erro" role="alert">{erro}</p><button class="bt tinta" onclick={() => location.reload()}>Tentar de novo</button></div>
  {:else}{@render espera()}{/if}
</main>
{#if tela.semRede}<p class="rede" role="status"><Icone nome="semrede" />Sem internet. Assim que voltar, continua sozinho.</p>{/if}

<style>
  .agua {
    position: fixed;
    inset: 0;
    background: var(--suave);
    transition: transform 1500ms var(--curva), background-color 700ms;
  }
  /* Cheia, a água passa do topo. Sem isto, a mesma medida faltava embaixo. */
  .agua::after {
    content: '';
    position: absolute;
    inset: calc(100% - 1px) 0 -20%;
    background: inherit;
  }
  .agua svg {
    position: absolute;
    left: 0;
    bottom: calc(100% - 1px);
    width: 112%;
    height: 28px;
    fill: var(--suave);
    transition: transform 1500ms var(--curva), fill 700ms;
  }
  .cheia.agua {
    background: var(--cor);
  }
  .cheia.agua svg {
    fill: var(--cor);
  }
  header b {
    font-weight: 600;
    font-size: 1.06em;
  }
  .espera {
    display: grid;
    place-items: center;
    flex: 1;
    animation: surge 300ms 500ms backwards;
  }
  .data {
    font-size: 1.5em;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.04em;
  }
  footer {
    flex-wrap: wrap;
    gap: 6px;
    padding-top: 22px;
    font-size: 12.5px;
  }
  footer a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    margin-left: auto;
    font-weight: 600;
    color: var(--link);
  }
  .cheia footer a {
    color: inherit;
  }
  /* Com o telefone na linha da marca, os dados descem para a de baixo. */
  .dados {
    margin-left: auto;
  }
  a ~ .dados {
    flex-basis: 100%;
  }
  .rede {
    position: fixed;
    left: 12px;
    right: 12px;
    top: max(12px, env(safe-area-inset-top));
    z-index: 5;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    max-width: 456px;
    margin: 0 auto;
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--tinta);
    color: #fff;
    font-size: 14px;
    animation: sobe 320ms var(--curva);
  }
  @media print {
    .agua {
      display: none;
    }
  }
</style>
