<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { deQuemAtende } from '../agenda/servico';
  import { pal } from '../areas/palavras.svelte';
  import { pendentes } from '../areas/pendente.svelte';
  import type { ParteId } from '../areas/sistemas';
  import { dizCurto } from '../ia/ajuda';
  import type { Tratamento } from '../areas/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { primeiro } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import type { Falta } from './evolucao';
  import type { Ficha } from './ficha.svelte';

  /** O fim da consulta: o que ainda falta, a sessão que conta no tratamento e o PIN. Desce logo depois da consulta, para abrir também sem internet. */
  interface Props { f: Ficha; nome: string; falta: Falta[]; nLacunas: number; tratamentos: Tratamento[]; fecha: () => void; onresolve: (x: Falta, de: Origem) => void; onparte: (p: ParteId | null, ficha: string, de: Origem) => void; onguardou: (p: ParteId | null) => void }
  const { f, nome, falta, nLacunas, tratamentos, fecha, onresolve, onparte, onguardou }: Props = $props();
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
  /** Sem horário marcado, quem atendeu diz o que fez antes do PIN: dali sai o que falta receber, e nada vem escolhido. Quem só faz uma coisa não escolhe. */
  const faz = $derived(f.dados.compromisso_id ? [] : deQuemAtende(agenda.prof(f.dados.profissional.id), agenda.tipos));
  let foi = $state('');
  const servico = $derived(foi || (faz.length === 1 ? faz[0]! : ''));
  const pronto = $derived(!trava && (faz.length < 2 || Boolean(foi)));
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
    await f.encerra(pin, servico);
    fecha();
    scrollTo(0, 0);
    festa.mostra('Atendimento encerrado', `${primeiro(nome)} ${pal.sozinho ? 'já pode ir' : 'já pode ir para a recepção'}`);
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
  {#each falta.filter((x) => x.tipo === 'receita' || x.tipo === 'achado') as x (x.tipo)}<p class="aviso">{x.texto}. <button class="bt link" onclick={depois(x)}>{x.acao}</button></p>{/each}
  {#if faz.length > 1}{#await import('./OQueFoi.svelte') then { default: OQueFoi }}<OQueFoi paciente={f.dados.paciente.id} prof={f.dados.profissional.id} tipo={foi} onescolhe={(t) => (foi = t)} />{:catch}<p class="aviso" role="alert">A lista de serviços não abriu. O texto está guardado. <button class="bt link" onclick={() => location.reload()}>Tentar de novo</button></p>{/await}{/if}
  {#if tratamentos.length}
    <div class="campo"><span>No tratamento</span><div class="linha quebra" role="group" aria-label="Conta no tratamento">
      {#each tratamentos as x (x.id)}<button type="button" class="pilula" aria-pressed={conta === x.id} onclick={() => (escolha = x.id)}>Conta como sessão {x.feitas + 1} de {x.total}{tratamentos.length > 1 ? `, ${x.nome}` : ''}</button>{/each}
      <button type="button" class="pilula" aria-pressed={!t} onclick={() => (escolha = '')}>Não conta</button>
    </div></div>
  {/if}
  {#if f.dados.ajuda_ia.length}
    <div class="campo"><span>{dizCurto(f.dados.ajuda_ia)} deste texto</span><div class="linha quebra"><button type="button" class="pilula" aria-pressed={Boolean(f.dados.ajuda_ia_contada_em)} disabled={Boolean(indo)} onclick={() => void contei()}>Contei ao {pal.dono}</button></div></div>
  {/if}
  <Pin acao="Assinar e encerrar" {pronto} foco={pronto} onassina={encerra} />
</div>

<style>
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
