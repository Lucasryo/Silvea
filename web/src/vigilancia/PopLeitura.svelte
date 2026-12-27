<script lang="ts">
  import { ErroApi, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { type Aparelho, cria, faltouVirgula, fora, grau, type Leitura, muda, numero, type Ocorrencia, tecla, temExtremos, TURNO, type Turno } from './dados';
  import Regua from './Regua.svelte';

  /** Abrir, tocar no número, guardar. A faixa fica à vista, e quem guardou já cai no próximo da ronda. */
  interface Props { fila: Aparelho[]; turno: Turno; corrige?: Leitura | undefined; de: Origem | undefined; onmudou: (a: Aparelho) => void; onfecha: () => void }
  const { fila, turno, corrige, de, onmudou, onfecha }: Props = $props();
  type Campo = 'atual' | 'minima' | 'maxima';
  const NOME: Record<Campo, string> = { atual: 'Agora', minima: 'Mínima', maxima: 'Máxima' };
  // svelte-ignore state_referenced_locally
  const ronda = fila;
  let vez = $state(0);
  let campo = $state<Campo>('atual');
  let v = $state<Record<Campo, string>>({ atual: '', minima: '', maxima: '' });
  let motivo = $state('');
  let indo = $state(false);
  let erro = $state('');
  /** O número está longe demais da faixa: a pessoa olha de novo o visor antes de guardar. */
  let estranha = $state('');
  let saiu = $state.raw<Ocorrencia | null>(null);
  let fiz = $state('');
  const a = $derived(ronda[vez]!);
  const atual = $derived(numero(v.atual));
  const minima = $derived(numero(v.minima));
  const maxima = $derived(numero(v.maxima));
  const virgula = $derived(faltouVirgula(v[campo], a.faixa));
  const ruim = $derived([atual, minima, maxima].some((x) => x !== null && fora(x, a.faixa)));
  const trocado = $derived(atual !== null && ((minima !== null && minima > atual) || (maxima !== null && maxima < atual)));
  const pedeExtremos = $derived(!corrige && a.tipo === 'geladeira_vacina' && !temExtremos(a));
  const motivoCerto = $derived(!corrige || motivo.trim().length > 2);
  const resta = $derived(ronda.length - vez - 1);
  const MOTIVOS = ['Digitei errado', 'Li o aparelho errado'];
  const FIZ = ['Fechei a porta', 'Passei tudo para outra geladeira', 'Avisei a gerência'];

  function toca(k: string): void {
    v[campo] = tecla(v[campo], k);
    erro = estranha = '';
  }
  function teclado(e: KeyboardEvent): void {
    if (saiu || e.ctrlKey || e.metaKey || e.altKey || (e.target as Element).closest('input, textarea')) return;
    const k = e.key === '.' ? ',' : e.key === 'Backspace' ? 'apaga' : e.key;
    if (/^\d$/.test(k) || k === ',' || k === '-' || k === 'apaga') {
      e.preventDefault();
      toca(k);
    } else if (e.key === 'Enter' && !(e.target as Element).closest('button')) {
      e.preventDefault();
      void guarda();
    }
  }
  const parado = (e: PointerEvent): void => e.preventDefault();
  let fecha: () => void = () => {};
  function segue(): void {
    saiu = null;
    fiz = '';
    if (!resta) return fecha();
    vez++;
    campo = 'atual';
    v = { atual: '', minima: '', maxima: '' };
    estranha = '';
  }
  // O mesmo pedido, se a rede falhar no meio: tocar de novo não grava duas.
  let pedido: { chave: string; id: Id } | null = null;
  async function guarda(): Promise<void> {
    if (atual === null || trocado || indo || !motivoCerto) return;
    indo = true;
    erro = '';
    try {
      const corpo = { atual, minima, maxima, ...(corrige && { corrige: corrige.id, motivo: motivo.trim() }) };
      const chave = `${a.id}${JSON.stringify(corpo)}`;
      if (pedido?.chave !== chave) pedido = { chave, id: uuid7() };
      const r = await cria<{ leitura: Leitura; aparelho: Aparelho; ocorrencia: Ocorrencia | null }>(`/aparelhos/${a.id}/leituras`, { ...corpo, id: pedido.id, ...(estranha && { confirmo: true }) });
      onmudou(r.aparelho);
      estranha = '';
      if (r.ocorrencia) saiu = r.ocorrencia;
      else {
        const nome = a.nome;
        const fim = !resta && ronda.length > 1;
        segue();
        avisos.mostra(fim ? `Ronda da ${TURNO[turno]} completa.` : `${nome}: ${grau(r.leitura.atual)} °C guardado.`);
      }
    } catch (e) {
      if (e instanceof ErroApi && e.codigo === 'confirme_a_temperatura') estranha = e.message;
      else erro = recado(e);
    } finally {
      indo = false;
    }
  }
  async function guardaAcao(): Promise<void> {
    if (!saiu || fiz.trim().length < 3 || indo) return;
    indo = true;
    erro = '';
    try {
      // Se a ocorrência já estava aberta, o que foi feito antes continua escrito.
      const acao = [saiu.acao, fiz.trim()].filter(Boolean).join('\n');
      await muda(`/ocorrencias/${saiu.id}`, { versao: saiu.versao, acao, responsavel_id: saiu.responsavel?.id ?? sessao.eu!.usuario.id });
      avisos.mostra('Anotado. Depois, confira se voltou para a faixa.');
      segue();
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

<svelte:window onkeydown={teclado} />
<Pop titulo={saiu ? `${a.nome} saiu da faixa` : a.nome} sub={saiu ? `A ocorrência já está aberta, com a hora e o seu nome.` : [corrige ? `Corrigir a leitura da ${TURNO[corrige.turno]}, ${grau(corrige.atual)} °C` : `Leitura da ${TURNO[turno]}`, a.onde].filter(Boolean).join('. ')} largura={400} {de} {onfecha}>
  {#snippet children(f)}
    <span hidden {@attach () => void (fecha = f)}></span>
    {#if ronda.length > 1}<div class="ronda" role="progressbar" aria-label="Ronda" aria-valuemin="0" aria-valuemax={ronda.length} aria-valuenow={vez}>{#each ronda as x, i (x.id)}<i class={{ foi: i < vez || (i === vez && saiu) }}></i>{/each}</div>{/if}
    {#if saiu}
      <div class="pilha surge">
        <p class="fora o-que">{saiu.o_que}</p>
        <label class="campo"><span>O que você fez agora?</span><textarea class="entrada" rows="3" maxlength="900" bind:value={fiz}></textarea></label>
        <div class="linha quebra">{#each FIZ as t (t)}<button class="pilula" onclick={() => (fiz = fiz.trim() ? `${fiz.trim()}. ${t}` : t)}>{t}</button>{/each}</div>
      </div>
    {:else}
      {#key vez}
        <div class="visor sobe">
          <p class={['numero', { fora: atual !== null && fora(atual, a.faixa), vazio: !v.atual }]} aria-live="polite"><span>{v.atual ? v.atual.replace('-', '\u2212') : '0'}</span><small>°C</small></p>
          {#if a.faixa}<Regua faixa={a.faixa} valor={atual} {minima} {maxima} grande />{/if}
          <p class="diz" role="status">
            {#if virgula}<button class="bt" onclick={() => { v[campo] = virgula; estranha = ''; }}>Quis dizer {virgula}?</button>
            {:else if trocado}<b class="fora">A mínima não passa da atual, e a máxima não fica abaixo dela.</b>
            {:else if ruim}<b class="fora">Fora da faixa</b>
            {:else if atual !== null && a.faixa}Dentro da faixa
            {:else if !a.faixa}Este aparelho ainda não tem faixa.{/if}
          </p>
        </div>
      {/key}
      {#if a.tipo !== 'autoclave'}
        <div class="campos" role="radiogroup" tabindex="-1" aria-label="O que está digitando" onpointerdown={parado}>
          {#each ['atual', 'minima', 'maxima'] as const as c (c)}
            <button role="radio" aria-checked={campo === c} onclick={() => (campo = c)}><span>{NOME[c]}</span><b>{v[c] ? v[c].replace('-', '\u2212') : pedeExtremos && c !== 'atual' ? 'falta hoje' : c === 'atual' ? '' : 'opcional'}</b></button>
          {/each}
        </div>
      {/if}
      <!-- O toque não rouba o foco: quem mistura mouse e teclado ainda guarda com Enter. -->
      <div class="teclas" role="group" aria-label="Teclado" onpointerdown={parado}>
        {#each ['1', '2', '3', '4', '5', '6', '7', '8', '9'] as k (k)}<button onclick={() => toca(k)}>{k}</button>{/each}
        <button aria-label="vírgula" onclick={() => toca(',')}>,</button><button onclick={() => toca('0')}>0</button><button class="menor" aria-label="Apagar o último" onclick={() => toca('apaga')}>Apagar</button>
      </div>
      {#if !a.faixa || a.faixa.de < 3}<button class="menos" aria-pressed={v[campo].startsWith('-')} onclick={() => toca('-')}>Abaixo de zero</button>{/if}
      {#if corrige}
        <label class="campo motivo"><span>Por que está corrigindo?</span><input class="entrada" maxlength="300" bind:value={motivo} /></label>
        <div class="linha quebra motivos">{#each MOTIVOS as t (t)}<button class="pilula" aria-pressed={motivo === t} onclick={() => (motivo = t)}>{t}</button>{/each}</div>
      {/if}
    {/if}
    {#if saiu ? fiz.trim().length < 3 : corrige && atual !== null && !motivoCerto}<p class="miudo" role="status">{saiu ? 'Escreva o que você fez, para guardar.' : 'Escolha ou escreva o motivo da correção.'}</p>{/if}
    {#if estranha}<p class="erro" role="alert">{estranha}</p>{/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {/snippet}
  {#snippet pe()}
    {#if saiu}<button class="bt g" onclick={segue}>Escrever depois</button><button class="bt tinta g cresce" disabled={fiz.trim().length < 3 || indo} onclick={guardaAcao}>Guardar</button>
    {:else}<button class="bt tinta g cresce" disabled={atual === null || trocado || indo || !motivoCerto} onclick={guarda}>{indo ? 'Guardando' : estranha ? `É isso mesmo, ${grau(atual!)} °C` : corrige ? 'Guardar a correção' : 'Guardar'}{#if resta && !corrige && !estranha}<small>{resta === 1 ? 'falta mais 1' : `faltam mais ${resta}`}</small>{/if}</button>{/if}
  {/snippet}
</Pop>

<style>
  .ronda {
    display: flex;
    gap: 4px;
    margin: -4px 0 12px;
  }
  .ronda i {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: var(--linha);
    transition: background-color 280ms;
  }
  .ronda .foi {
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .numero {
    display: flex;
    align-items: baseline;
    justify-content: center;
    gap: 6px;
    margin-bottom: 8px;
    font-size: 58px;
    font-weight: 600;
    letter-spacing: -0.045em;
    line-height: 1.05;
  }
  .numero small {
    color: var(--tinta-3);
    font-size: 21px;
    font-weight: 500;
    letter-spacing: 0;
  }
  .numero.vazio span {
    color: var(--linha-forte);
  }
  .fora {
    color: var(--critico);
  }
  .o-que {
    font-size: 15px;
    font-weight: 600;
  }
  .diz {
    display: grid;
    place-items: center;
    min-height: 36px;
    margin: 2px 0 8px;
    color: var(--tinta-2);
    text-align: center;
  }
  .campos {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    margin-bottom: 8px;
  }
  .campos button {
    display: grid;
    gap: 1px;
    min-height: 48px;
    padding: 5px 10px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .campos span {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .campos b {
    min-height: 20px;
    font-size: 14px;
    font-weight: 600;
  }
  .campos [aria-checked='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  /* Tecla de luva: grande, com folga entre elas, e a cor da gota no toque. */
  .teclas {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 7px;
  }
  .teclas button,
  .menos {
    min-height: 58px;
    border-radius: 10px;
    background: var(--bandeja);
    font-size: 25px;
    font-weight: 550;
    text-align: center;
    touch-action: manipulation;
    user-select: none;
    transition: background-color 300ms;
  }
  .teclas button:active,
  .menos:active {
    background: var(--cor);
    color: var(--sobre-cor);
    transition-duration: 0ms;
  }
  .teclas .menor,
  .menos {
    font-size: 15px;
  }
  .menos {
    width: 100%;
    min-height: 44px;
    margin-top: 7px;
  }
  .menos[aria-pressed='true'] {
    background: var(--suave);
    box-shadow: inset 0 0 0 1px var(--cor);
  }
  .motivo {
    margin-top: 14px;
  }
  .motivos {
    margin-top: 8px;
  }
  .g {
    min-height: 52px;
    font-size: 16px;
  }
  .g small {
    font-size: 13px;
    font-weight: 500;
  }
  .erro {
    margin-top: 10px;
  }
</style>
