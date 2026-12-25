<script lang="ts">
  import { untrack } from 'svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { guardaNoAparelho, pega } from '../nucleo/envio';
  import Chips from '../dinheiro/Chips.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import Data from '../pecas/novas/Data.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Falta from './Falta.svelte';
  import ParaQuem from './ParaQuem.svelte';
  import PopMotivo from './PopMotivo.svelte';
  import { classeDe, desdeQuando, documento, editavel, estadoDe, lugarFalado, nomeDa, ONDE, trava } from './regra';
  import type { Nota, Onde, Respostas, Tomador } from './tipos';

  /** A nota inteira: conferir, corrigir, emitir e o que ainda dá para fazer depois que ela saiu. */
  const { n: dada, de, onfecha, onmudou, onabre }: { n: Nota; de: Origem; onfecha: () => void; onmudou?: () => void; onabre?: (q: 'config' | 'certificado', de: Origem) => void } = $props();
  // svelte-ignore state_referenced_locally
  let n = $state.raw(dada);
  let r = $state.raw<Respostas | null>(null);
  let muda = $state(false);
  let t = $state.raw<Tomador | null>(null);
  let descricao = $state('');
  let dia = $state<Dia>('');
  let onde = $state<Onde>('clinica');
  let retido = $state(false);
  let erro = $state('');
  let indo = $state(false);
  let pop = $state.raw<{ q: 'cancelar' | 'trocar' | 'config' | 'certificado'; de: Origem } | null>(null);
  const edita = $derived(sessao.pode('EditarFinanceiro'));
  const faz = $derived(edita && sessao.tem('nota_fiscal'));
  const estado = $derived(estadoDe(n));
  const travas = $derived(r ? trava(r.falta) : []);
  const teste = $derived((n.ambiente ?? r?.config?.ambiente) === 2);
  const semEnvio = $derived(Boolean(r?.falta.some((f) => f.o_que === 'emissor')));
  const lugares = $derived(r?.servicos.find((s) => s.codigo === r?.config?.servico)?.onde ?? []);
  const leva = $derived(Boolean(r?.config && n.competencia >= desdeQuando(r.config, r.ibscbs)));
  /** Antes de sair, o que a configuração diz. Depois, o que está escrito no arquivo. */
  const classe = $derived(n.imposto ? classeDe(r, r?.config?.servico, n.imposto.nbs, n.imposto.classe) : leva ? classeDe(r, r?.config?.servico, r?.config?.nbs, r?.config?.classe) : undefined);
  const soCodigo = $derived(!classe && n.imposto?.classe ? `Classificação ${n.imposto.classe}` : '');
  const quando = (q: string): string => `${diaCheio(partes(q, sessao.fuso).dia)}, ${horaDe(q, sessao.fuso)}`;

  async function busca(): Promise<void> {
    try {
      const x = await le<Nota>(`/notas/${n.id}`);
      if (x.id === n.id && (x.versao !== n.versao || (x.imposto && !n.imposto)) && !muda) n = x;
    } catch {
      /* A que está na tela continua, e o próximo aviso tenta de novo. */
    }
  }
  const buscaR = (): Promise<void> => le<Respostas>('/notas/configuracao').then((x) => void (r = x), (e: unknown) => void (erro = recado(e)));
  $effect(() => {
    void buscaR();
    // A lista não traz o imposto: ele vem do arquivo, só com a nota aberta.
    untrack(() => void busca());
    return vigia(['nota'], () => { void busca(); void buscaR(); });
  });
  function abreMuda(): void {
    descricao = n.descricao;
    dia = n.competencia;
    onde = n.onde;
    retido = n.iss_retido;
    erro = '';
    muda = true;
  }
  /** O que toda ação faz com a resposta. Quem chegou atrasado lê a nota de agora, e não um código. */
  function veio(x: Nota): void {
    n = x;
    muda = false;
    onmudou?.();
  }
  async function tenta(f: () => Promise<void>): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await f();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) {
        muda = false;
        void busca();
      }
    } finally {
      indo = false;
    }
  }
  const guarda = (): Promise<void> => tenta(async () => veio(await pede<Nota>('PUT', `/notas/${n.id}`, { versao: n.versao, tomador: t, descricao: descricao.trim(), competencia: dia, onde, iss_retido: retido && (t?.documento.length ?? 0) > 11 })));
  const recolhe = (): Promise<void> => tenta(async () => veio(await pede<Nota>('POST', `/notas/${n.id}/recolher`, { versao: n.versao })));
  async function emite(pin: string): Promise<void> {
    try {
      veio(await pede<Nota>('POST', `/notas/${n.id}/emitir`, { versao: n.versao, pin }, { repete: true }));
      if (n.situacao === 'emitida') avisos.mostra(`${nomeDa(n)} emitida${teste ? ', em teste' : ''}`);
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'passo_invalido')) void busca();
      if (ehErro(e, 'falta_configurar', 'falta_cadastro', 'falta_certificado', 'falta_classificacao', 'falta_aliquota')) void buscaR();
      throw e;
    }
  }
  const xml = (): Promise<void> => tenta(async () => {
    const a = await pega(`/notas/${n.id}/xml`);
    guardaNoAparelho(a.blob, a.nome || `nota-${n.id}.xml`);
  });
  const outra = (id: string): Promise<void> => tenta(async () => { n = await le<Nota>(`/notas/${id}`); });
  async function copia(): Promise<void> {
    try {
      await navigator.clipboard.writeText(n.chave!);
      avisos.mostra('Chave copiada');
    } catch {
      avisos.ruim('Não deu para copiar. Escolha o texto e copie à mão.');
    }
  }
  const abre = (q: 'config' | 'certificado', o: Origem): void => (onabre ? onabre(q, o) : void (pop = { q, de: o }));
</script>

<Pop titulo={nomeDa(n)} sub="{reais(n.valor)}, para {n.tomador.nome}" tipo="gaveta" {de} largura={480} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      <p class="alto"><b class="valor">{reais(n.valor)}</b><span class={['etiqueta', estado.tom]}>{estado.t}</span>{#if teste}<span class="etiqueta atencao">Teste, não vale</span>{/if}</p>
      {#if n.situacao === 'recusada'}
        <div class="quadro ruim" role="status"><b>O governo recusou{n.recusa_codigo ? ` (${n.recusa_codigo})` : ''}</b><p>{n.recusa_texto}</p><small>Corrija aqui e emita de novo. O número continua o mesmo.</small></div>
      {:else if n.situacao === 'rascunho' && n.recusa_codigo === 'sem_assinatura'}
        <div class="quadro ruim" role="status"><b>Voltou da fila sem sair</b><p>{n.recusa_texto}</p></div>
      {:else if n.situacao === 'na_fila'}
        <div class="quadro espera" role="status"><b>{n.saindo ? 'Enviada, esperando a resposta' : 'Esperando para sair'}</b><p>{n.saindo ? 'O governo ainda não respondeu. Esta tela muda sozinha quando ele responder.' : semEnvio ? 'O envio ao governo ainda não está ligado. O número está guardado.' : 'Sai sozinha em instantes. Dá para tirar da fila antes disso.'}</p></div>
      {:else if n.situacao === 'cancelada' && n.cancelada_motivo}
        <div class="quadro"><b>{estado.t}{n.cancelada_em ? ` em ${quando(n.cancelada_em)}` : ''}</b><p>{n.cancelada_motivo}</p></div>
      {/if}
      {#if n.substitui && editavel(n)}<p class="apoio">Esta entra no lugar de outra, que vale até esta sair. <button class="bt link" onclick={() => outra(n.substitui!)}>Ver a outra</button></p>{/if}
      {#if n.substituida_por}<p class="apoio">{n.situacao === 'substituida' ? 'Outra nota entrou no lugar desta.' : 'Já há outra pronta para entrar no lugar desta.'} <button class="bt link" onclick={() => outra(n.substituida_por!)}>Abrir</button></p>{/if}

      {#if muda}
        <form id="muda" class="pilha" onsubmit={(e) => { e.preventDefault(); if (t && descricao.trim().length > 2) void guarda(); }}>
          <ParaQuem valor={n.tomador} bind:t />
          <label class="campo"><span>O que sai escrito</span><textarea class="entrada" rows="3" maxlength="2000" bind:value={descricao}></textarea><small class="apoio">Não escreva doença nem exame: a nota circula fora da clínica.</small></label>
          <div class="campo"><span>Dia do serviço</span><Data nome="Dia do serviço" valor={dia} max={sessao.hoje} onmuda={(d) => (dia = d)} /></div>
          {#if lugares.length > 1}<div><Chips nome="Onde foi o atendimento?" opcoes={lugares.map((v) => ({ v, t: ONDE[v] }))} valor={onde} onmuda={(v) => (onde = v)} />{#if onde === 'distancia'}<small>O IBS vai para a cidade de quem recebe a nota: o endereço da pessoa é obrigatório.</small>{/if}</div>{/if}
          {#if (t?.documento.length ?? 0) > 11 && r?.config?.simples !== 'mei' && !r?.config?.regime_especial}<label class="marca"><input type="checkbox" bind:checked={retido} /><span>A empresa retém o ISS<small>Só quando a cidade dela manda. O valor da nota é o cheio, sem descontar o ISS.</small></span></label>{/if}
        </form>
      {:else}
        <section class="folha" aria-label="O que sai na nota">
          <header><h3 class="cresce">O que sai na nota</h3>{#if faz && editavel(n)}<button class="bt solto" onclick={abreMuda}>Mudar</button>{/if}{#if n.numero}<button class="bt solto" disabled={indo} onclick={xml}>XML</button>{/if}</header>
          <dl>
            <div><dt>Para</dt><dd>{n.tomador.nome}<small>{n.tomador.documento.length > 11 ? 'CNPJ' : 'CPF'} {documento(n.tomador.documento)}</small></dd></div>
            <div><dt>Endereço</dt><dd class={{ apagado: !n.tomador.endereco }}>{lugarFalado(n.tomador) || 'Sem endereço'}</dd></div>
            {#if n.tomador.email}<div><dt>E-mail</dt><dd>{n.tomador.email}</dd></div>{/if}
            <div><dt>Serviço</dt><dd>{n.descricao}</dd></div>
            <div><dt>Dia</dt><dd>{diaCheio(n.competencia)}</dd></div>
            {#if n.onde !== 'clinica'}<div><dt>Onde</dt><dd>{ONDE[n.onde]}</dd></div>{/if}
            {#if n.iss_retido || n.imposto?.iss !== undefined}<div><dt>ISS</dt><dd>{n.imposto?.iss !== undefined ? reais(n.imposto.iss) : 'Retido pela empresa que paga'}{#if n.iss_retido && n.imposto?.iss !== undefined}<small>Retido pela empresa. A clínica recebe {reais(n.imposto.liquido ?? n.valor)}</small>{/if}</dd></div>{/if}
            {#if classe || soCodigo}<div><dt>IBS e CBS</dt><dd>{n.imposto?.cbs !== undefined ? `CBS ${reais(n.imposto.cbs)} e IBS ${reais(n.imposto.ibs ?? 0)}` : (classe?.nome ?? soCodigo)}<small>{n.imposto?.cbs !== undefined ? `Calculado pelo governo. ${classe ? `${classe.nome}, ${classe.efeito.toLowerCase()}` : soCodigo}` : classe ? `${classe.efeito}. O governo calcula o valor` : ''}</small></dd></div>{/if}
            {#if n.emitida_em}<div><dt>Emitida</dt><dd>{quando(n.emitida_em)}</dd></div>{/if}
            {#if n.chave}<div><dt>Chave</dt><dd class="chave">{n.chave}<button class="bt solto so" aria-label="Copiar a chave" onclick={copia}><Icone nome="copia" /></button></dd></div>{/if}
            {#if n.lancamentos.length}<div><dt>Vem de</dt><dd>{plural(n.lancamentos.length, 'pagamento', 'pagamentos')}{n.paciente ? ` de ${n.paciente}` : ''}</dd></div>{/if}
          </dl>
        </section>
        {#if faz && editavel(n) && r}
          {#if travas.length}<section><h3>Falta para emitir</h3><Falta falta={travas} onabre={abre} /></section>
          {:else}
            <Pin acao={teste ? 'Emitir em teste' : 'Emitir a nota'} onassina={emite} />
            <p class="apoio">{semEnvio ? 'Ela ganha número e espera na fila: o envio ao governo ainda não está ligado.' : 'Depois de emitida, só o governo cancela.'}</p>
          {/if}
        {/if}
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !muda}<Aconteceu alvo={n.id} />{/if}
    </div>
  {/snippet}
  {#snippet pe(fecha)}
    {#if muda}<button class="bt" onclick={() => (muda = false)}>Voltar</button><span class="cresce"></span><button class="bt tinta" form="muda" disabled={indo || !t || descricao.trim().length < 3}>Guardar</button>
    {:else}
      {#if edita && (faz ? editavel(n) || n.situacao === 'na_fila' && !n.saindo : false)}<button class="bt" onclick={(e) => (pop = { q: 'cancelar', de: origemDe(e) })}>Descartar</button>{/if}
      {#if edita && n.situacao === 'emitida'}<button class="bt" onclick={(e) => (pop = { q: 'cancelar', de: origemDe(e) })}>Cancelar a nota</button>{#if faz && !n.substituida_por}<button class="bt" onclick={(e) => (pop = { q: 'trocar', de: origemDe(e) })}>Trocar por outra</button>{/if}{/if}
      <span class="cresce"></span>
      {#if faz && n.situacao === 'na_fila' && !n.saindo}<button class="bt" disabled={indo} onclick={recolhe}>Tirar da fila</button>
      {:else if n.situacao !== 'emitida' && (!faz || !editavel(n))}<button class="bt" onclick={fecha}>Fechar</button>{/if}
    {/if}
  {/snippet}
</Pop>
{#if pop}{#key pop}
  <!-- svelte-ignore state_referenced_locally -->
  {const x = pop}
  {#if x.q === 'cancelar' || x.q === 'trocar'}<PopMotivo {n} trocar={x.q === 'trocar'} de={x.de} onfecha={() => (pop = null)} onfeito={(y) => { pop = null; veio(y); }} />
  {:else if x.q === 'config'}{#await import('./PopConfig.svelte') then { default: PopConfig }}<PopConfig de={x.de} onfecha={() => (pop = null)} onmudou={buscaR} />{/await}
  {:else}{#await import('./PopCertificado.svelte') then { default: PopCertificado }}<PopCertificado de={x.de} onfecha={() => { pop = null; void buscaR(); }} />{/await}{/if}
{/key}{/if}

<style>
  .alto {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .alto .valor {
    margin-right: auto;
  }
  .quadro {
    display: grid;
    gap: 3px;
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .quadro.ruim {
    background: var(--critico-suave);
  }
  .quadro.ruim b {
    color: var(--critico);
  }
  .quadro.espera {
    background: var(--atencao-suave);
  }
  .quadro.espera b {
    color: var(--atencao);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  .folha {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .folha header {
    display: flex;
    align-items: center;
    min-height: 48px;
    padding: 2px 4px 2px 14px;
    border-bottom: 1px solid var(--linha);
  }
  dl {
    padding: 4px 14px;
  }
  dl > div {
    display: grid;
    grid-template-columns: 84px 1fr;
    gap: 10px;
    padding: 8px 0;
  }
  dl > div + div {
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .chave {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .apagado {
    color: var(--tinta-3);
  }
  textarea {
    resize: vertical;
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
  }
  .marca input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
</style>
