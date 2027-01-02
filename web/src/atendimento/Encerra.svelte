<script lang="ts">
  import { untrack } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { pendentes } from '../areas/pendente.svelte';
  import type { ParteId } from '../areas/sistemas';
  import { dizCurto } from '../ia/ajuda';
  import type { Tratamento } from '../areas/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { uuid7 } from '../nucleo/id';
  import { plural, primeiro } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import type { Falta } from './evolucao';
  import type { Ficha } from './ficha.svelte';
  import { levaParaReceita } from '../receita/ficou';
  import type { Papel } from './saida';
  import Saida from './Saida.svelte';

  /** O fim da consulta: o que ainda falta, a sessão que conta no tratamento e o PIN. Desce logo depois da consulta, para abrir também sem internet. */
  interface Props { f: Ficha; nome: string; falta: Falta[]; nLacunas: number; tratamentos: Tratamento[]; fecha: () => void; onresolve: (x: Falta, de: Origem) => void; onparte: (p: ParteId | null, ficha: string, de: Origem) => void; onguardou: (p: ParteId | null) => void; /** Abre um papel para ler ou completar. */ onpapel: (p: Papel) => void; /** Abre a receita desta consulta. */ onreceita?: () => void; /** Saiu assinado junto: hora de ver e imprimir. */ onassinou: () => void }
  const { f, nome, falta, nLacunas, tratamentos, fecha, onresolve, onparte, onguardou, onpapel, onreceita = () => {}, onassinou }: Props = $props();
  const id = $derived(f.dados.id);
  const branca = $derived(falta.find((x) => x.tipo === 'texto'));
  const soltas = $derived(pendentes.de(id));
  const trava = $derived(Boolean(branca) || soltas.length > 0);
  let naRede = $state(navigator.onLine);
  let indo = $state('');
  let erro = $state('');
  /** Com um tratamento só, conta sozinho. Com dois, quem atendeu diz em qual. */
  let escolha = $state<string | null>(null);
  const conta = $derived(escolha ?? (tratamentos.length === 1 ? tratamentos[0]!.id : ''));
  const t = $derived(tratamentos.find((x) => x.id === conta));
  /**
   * Sem horário marcado, quem atendeu diz o que fez antes do PIN: dali sai o que falta receber, e nada vem escolhido.
   * Quem só faz uma coisa não escolhe. Enquanto o servidor não diz quais são, o PIN espera.
   */
  const pergunta = $derived(!f.dados.compromisso_id);
  const faz = $derived((pergunta && f.servicos?.itens) || []);
  const marcado = $derived(pergunta ? f.servicos?.marcado : null);
  let foi = $state('');
  /** O que aparece escolhido, por ela ou pela recepção. É isto que vai para o servidor: trocado do outro lado, vale o que ela viu. */
  const naTela = $derived(marcado?.fechado ? '' : foi || marcado?.tipo_id || '');
  let semLista = $state('');
  /** Papel de quem atende só se assina com registro e permissão. Sem isso, nem pergunta. */
  const assinaPapel = sessao.pode('Prescrever');
  let lendo = $state(assinaPapel && navigator.onLine);
  const sabe = $derived(!pergunta || Boolean(f.servicos));
  let presa = $state(false);
  let vistas = $state(false);
  const pronto = $derived(!trava && !presa && !lendo && sabe && (faz.length < 2 || Boolean(naTela || marcado)));
  async function busca(): Promise<void> {
    semLista = '';
    try {
      await f.buscaServicos();
      // O que ela escolheu pode ter saído de uso enquanto a janela estava aberta.
      if (foi && !faz.some((x) => x.id === foi)) foi = '';
    } catch (e) {
      semLista = recado(e);
    }
  }
  $effect(() => {
    if (naRede && pergunta) void untrack(busca);
  });
  let saida = $state<Saida>();
  let quantos = $state(0);
  /** O que já saiu, mesmo que o encerramento só valha na segunda vez. */
  let sairam = 0;
  const sessaoId = uuid7();
  const depois = (x: Falta) => (e: MouseEvent): void => {
    const de = origemDe(e);
    fecha();
    setTimeout(() => onresolve(x, de), 150);
  };
  async function guarda(p: (typeof soltas)[number]): Promise<void> {
    indo = p.id;
    erro = '';
    try {
      await p.guarda();
      avisos.mostra(`${p.nome}: guardado`);
      onguardou(p.parte);
    } catch (e) {
      erro = recado(e);
    }
    indo = '';
  }
  async function contei(): Promise<void> {
    indo = 'ia';
    erro = '';
    try {
      await f.contaDaIa(!f.dados.ajuda_ia_contada_em);
    } catch (e) {
      erro = recado(e);
    }
    indo = '';
  }
  /** A consulta já encerrou: se a conta falhar, o recado traz o botão de tentar de novo, com a mesma sessão. */
  async function contaSessao(x: Tratamento): Promise<void> {
    try {
      const r = await pede<Tratamento>('POST', `/tratamentos/${x.id}/sessoes`, { id: sessaoId, como: 'feita', atendimento_id: id }, { repete: true });
      onguardou('tratamento');
      if (r.feitas >= r.total) avisos.mostra(`${r.nome}: chegou à última sessão`);
    } catch (e) {
      avisos.ruim(`A sessão não entrou na conta de ${x.nome}. ${recado(e)}`, () => void contaSessao(x));
    }
  }
  async function encerra(pin: string): Promise<void> {
    const x = t;
    let valeu: string | null;
    // O papel vai primeiro: se um não sai, a consulta continua aberta para resolver.
    sairam += (await saida?.assina(pin)) ?? 0;
    try {
      // Sem nada escolhido na tela, é serviço único ou horário já fechado: o servidor sabe qual é.
      valeu = await f.encerra(pin, naTela, vistas);
    } catch (e) {
      if (ehErro(e, 'falta_servico', 'servico_de_outro')) void busca();
      throw e;
    }
    fecha();
    // O Desfazer do que se fez antes não vale mais: o papel saiu.
    if (sairam) avisos.fecha();
    scrollTo(0, 0);
    festa.mostra('Atendimento encerrado', sairam ? `${plural(sairam, 'papel assinado', 'papéis assinados')}. ${primeiro(nome)} já pode ir` : `${primeiro(nome)} ${pal.sozinho ? 'já pode ir' : 'já pode ir para a recepção'}`);
    if (sairam) onassinou();
    if (valeu) avisos.mostra(`A recepção já tinha fechado este horário como ${valeu}. É o que vale na conta.`);
    if (x) await contaSessao(x);
  }
</script>

<svelte:window ononline={() => (naRede = true)} onoffline={() => (naRede = false)} />
<div class="pilha">
  {#if f.texto.trim()}<p class="resumo sobe">{f.texto.trim()}</p>{/if}
  {#if branca}<p class="aviso">A evolução está em branco. <button class="bt link" onclick={depois(branca)}>Escrever</button></p>
  {:else if nLacunas}<p class="aviso">{nLacunas === 1 ? 'Uma lacuna ficou' : `${nLacunas} lacunas ficaram`} em aberto no texto. <button class="bt link" onclick={depois({ tipo: 'lacuna', texto: '', acao: '', impede: false })}>Completar</button></p>{/if}
  {#each soltas as p (p.id)}
    <div class="solta" role="group" aria-label={p.nome}>
      <p><b>{p.nome}: falta guardar.</b> {p.falta || 'Depois de encerrar, não entra mais.'}</p>
      <div class="linha quebra">
        {#if !p.falta}<button class="bt tinta" disabled={Boolean(indo)} onclick={() => guarda(p)}>{indo === p.id ? 'Guardando' : 'Guardar'}</button>{/if}
        <button class="bt" disabled={Boolean(indo)} onclick={(e) => { const de = origemDe(e); fecha(); setTimeout(() => onparte(p.parte, p.id, de), 150); }}>Abrir</button>
        <button class="bt solto" disabled={Boolean(indo)} onclick={() => p.larga()}>Deixar de fora</button>
      </div>
    </div>
  {/each}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if f.estado === 'sem_conexao' || !naRede}<p class="aviso" role="status">Sem internet. O texto está guardado neste computador, e dá para encerrar quando ela voltar.</p>{/if}
  {#each falta.filter((x) => (x.tipo === 'receita' && !assinaPapel) || x.tipo === 'achado') as x (x.tipo)}<p class="aviso">Falta: {x.texto[0]!.toLowerCase()}{x.texto.slice(1)}. <button class="bt link" onclick={depois(x)}>{x.acao}</button></p>{/each}
  {#if semLista && !f.servicos}<p class="aviso" role="alert">A lista de serviços não abriu. {semLista} <button class="bt link" onclick={() => void busca()}>Tentar de novo</button></p>
  {:else if !sabe && naRede}<p class="miudo" role="status">Vendo os serviços desta consulta.</p>
  {:else if marcado?.fechado}<p class="miudo">A recepção já fechou este horário como {marcado.nome}.</p>
  {:else if faz.length > 1 || (marcado && !faz.some((x) => x.id === marcado.tipo_id))}{#await import('./OQueFoi.svelte') then { default: OQueFoi }}<OQueFoi paciente={f.dados.paciente.id} prof={f.dados.profissional.id} servicos={faz} {marcado} tipo={naTela} onescolhe={(t) => (foi = t)} />{:catch}<p class="aviso" role="alert">A lista de serviços não abriu. O texto está guardado. <button class="bt link" onclick={() => location.reload()}>Tentar de novo</button></p>{/await}{/if}
  {#if tratamentos.length}
    <div class="campo"><span>No tratamento</span><div class="linha quebra" role="group" aria-label="Conta no tratamento">
      {#each tratamentos as x (x.id)}<button type="button" class="pilula" aria-pressed={conta === x.id} onclick={() => (escolha = x.id)}>Conta como sessão {x.feitas + 1} de {x.total}{tratamentos.length > 1 ? `, ${x.nome}` : ''}</button>{/each}
      <button type="button" class="pilula" aria-pressed={!t} onclick={() => (escolha = '')}>Não conta</button>
    </div></div>
  {/if}
  {#if f.dados.ajuda_ia.length}
    <div class="campo"><span>{dizCurto(f.dados.ajuda_ia)} deste texto</span><div class="linha quebra"><button type="button" class="pilula" aria-pressed={Boolean(f.dados.ajuda_ia_contada_em)} disabled={Boolean(indo)} onclick={() => void contei()}>Contei ao {pal.dono}</button></div></div>
  {/if}
  {#if sessao.eu?.usuario.tem_conselho === false && sessao.pode('GerenciarUsuarios') && naRede}<div class="registro"><p><b>Falta o seu registro no conselho.</b> Ele sai no papel desta consulta.</p>{#await import('../cadastro/MeuRegistro.svelte') then { default: MeuRegistro }}<MeuRegistro />{:catch}{''}{/await}</div>{/if}
  {#if assinaPapel && naRede}<Saida bind:this={saida} a={f.dados} bind:quantos bind:lendo bind:presa bind:vistas texto={f.texto} salva={() => f.guardaTudo()} onabreitem={(x, l) => { fecha(); levaParaReceita(x, l); setTimeout(onreceita, 150); }} onescreve={(linha) => f.escreve(`${f.texto.replace(/\s+$/, '')}\n${linha}`.trim())} onalergia={() => f.recarrega()} onabre={(p) => { fecha(); setTimeout(() => onpapel(p), 150); }} />{/if}
  {#key sabe && !lendo}<Pin acao={quantos ? `Assinar a ${pal.ato} e ${plural(quantos, 'papel', 'papéis')}` : 'Assinar e encerrar'} {pronto} foco={pronto} onassina={encerra} />{/key}
</div>

<style>
  .registro {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--suave);
    font-size: 13.5px;
  }
  .registro b {
    font-weight: 600;
  }
  .resumo {
    max-height: 180px;
    font-size: 13px;
    line-height: 1.55;
    overflow-wrap: anywhere;
    overflow: auto;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    white-space: pre-line;
  }
  .aviso {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 46px;
    padding: 6px 6px 6px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .solta {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .solta b {
    color: var(--atencao);
  }
</style>
