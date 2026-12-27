<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id, Instante } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { type PacoteInteiro, anda } from './dados';

  /**
   * O que a câmera abre quando lê a etiqueta: pode usar ou não, dito grande, e o uso num toque.
   * No Atendimento vai com `atendimento`: a pessoa já é a que está na sala.
   */
  interface Props { codigo: string; atendimento?: { id: Id; nome: string } | undefined; de: Origem; onmudou?: () => void; onlote?: ((id: Id, de: Origem) => void) | undefined; onfecha: () => void }
  const { codigo, atendimento, de, onmudou = () => {}, onlote, onfecha }: Props = $props();
  let p = $state.raw<PacoteInteiro | null>(null);
  let erro = $state('');
  let quem = $state.raw<{ id: Id; nome: string } | null>(null);
  let indo = $state(false);
  let recolhe = $state(false);
  let motivo = $state('');
  const uso = uuid7();
  const caminho = $derived(`/pacotes/${encodeURIComponent(p?.codigo ?? codigo)}`);
  async function busca(): Promise<void> {
    try {
      p = await le<PacoteInteiro>(caminho);
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
  async function faz(f: () => Promise<PacoteInteiro>, diz: string): Promise<void> {
    indo = true;
    erro = '';
    try {
      p = await f();
      recolhe = false;
      onmudou();
      avisos.mostra(diz);
    } catch (e) {
      erro = recado(e);
      // Alguém pode ter usado ou recolhido neste meio tempo: a resposta grande tem de ser a de agora.
      p = await le<PacoteInteiro>(caminho).catch(() => p);
    } finally {
      indo = false;
    }
  }
  const quando = (q: Instante): string => `${diaFalado(partes(q, sessao.fuso).dia, sessao.hoje)}, às ${horaDe(q, sessao.fuso)}`;
  const DIZ = {
    pronto: ['Pode usar', 'Confira se a embalagem está inteira, seca e fechada.'], esperando: ['Ainda não pode usar', 'O lote espera o indicador e a liberação.'], vencido: ['Venceu, não use', 'Separe para esterilizar de novo.'],
    recolhido: ['Recolhido, não use', ''], usado: ['Já foi usado', ''],
  } as const;
</script>

<Pop titulo="Pacote {p?.codigo ?? codigo}" sub={p ? `${p.o_que}. Lote ${p.lote}, ${p.metodo}, ${diaFalado(partes(p.esterilizado_em, sessao.fuso).dia, sessao.hoje)}` : ''} tipo="centro" largura={430} {de} {onfecha}>
  {#if p}
    <div class="pilha">
      <div class={['diz', p.situacao]}><b>{DIZ[p.situacao][0]}</b><p>{p.situacao === 'usado' ? `${p.usado!.paciente.oculto ? `Em ${pal.um} que você não pode ver` : `Em ${p.usado!.paciente.nome}`}. ${alta(quando(p.usado!.quando))}, por ${p.usado!.por.nome}.` : p.situacao === 'recolhido' ? `${p.recolhido!.motivo}. ${alta(quando(p.recolhido!.quando))}.` : DIZ[p.situacao][1]}</p>{#if p.situacao === 'usado' && p.recolhido}<p class="ruim">O lote foi reprovado depois do uso: {p.recolhido.motivo.toLowerCase()}.</p>{/if}</div>
      {#if p.situacao !== 'usado'}<p class="apoio">Vale até {diaCheio(p.vence_em)}.</p>{/if}
      {#if p.situacao === 'pronto' && !recolhe}
        {#if atendimento}<p>Vai ficar no atendimento de <b>{atendimento.nome}</b>.</p>
        {:else if sessao.pode('VerFichaPaciente')}<AchaPaciente rotulo="Em quem vai usar" escolhido={quem} onescolhe={(x) => (quem = x ? { id: x.id, nome: x.nome_social ?? x.nome } : null)} foco />
        {:else}<p class="apoio">Seu acesso não abre a ficha de {pal.dono}: peça a quem atende para registrar o uso.</p>{/if}
      {/if}
      {#if recolhe}<label class="campo sobe"><span>Por que está recolhendo?</span><input class="entrada" maxlength="300" placeholder="Caiu, molhou, rasgou" bind:value={motivo} /></label>{/if}
    </div>
  {:else if !erro}<Osso n={2} />{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#snippet pe()}
    {#if p}
      {#if recolhe}{#if motivo.trim().length < 3}<span class="apoio cresce" role="status">Escreva o motivo.</span>{/if}<button class="bt solto" onclick={() => (recolhe = false)}>Voltar</button><button class="bt critico" disabled={motivo.trim().length < 3 || indo} onclick={() => faz(() => anda(`${caminho}/recolher`, { versao: p!.versao, motivo: motivo.trim() }), 'Pacote recolhido.')}>Recolher</button>
      {:else}
        {#if ['pronto', 'vencido', 'esperando'].includes(p.situacao)}<button class="bt solto" onclick={() => (recolhe = true)}>Recolher</button>{/if}
        {#if onlote}<button class="bt" onclick={(e) => onlote(p!.ciclo_id, origemDe(e))}>Ver o lote</button>{/if}
        {#if p.situacao === 'pronto' && !quem && !atendimento && sessao.pode('VerFichaPaciente')}<span class="apoio" role="status">Escolha em quem foi usado.</span>{/if}
        {#if p.situacao === 'pronto' && (atendimento || sessao.pode('VerFichaPaciente'))}<button class="bt tinta cresce" disabled={(!quem && !atendimento) || indo} onclick={() => faz(() => pede('POST', `${caminho}/usar`, atendimento ? { id: uso, atendimento_id: atendimento.id } : { id: uso, paciente_id: quem!.id }, { repete: true }), 'Uso registrado.')}>Registrar o uso</button>{/if}
      {/if}
    {/if}
  {/snippet}
</Pop>

<style>
  .diz {
    padding: 14px 16px;
    border-radius: var(--r-g);
    background: var(--bandeja);
  }
  .diz b {
    font-size: 23px;
    font-weight: 600;
    letter-spacing: -0.025em;
    line-height: 1.25;
  }
  .diz p {
    margin-top: 3px;
  }
  .recolhido,
  .vencido {
    background: var(--critico-suave);
  }
  .recolhido b,
  .vencido b,
  .ruim {
    color: var(--critico);
  }
  .esperando {
    background: var(--atencao-suave);
  }
  .esperando b {
    color: var(--atencao);
  }
  p b {
    font-weight: 600;
  }
</style>
