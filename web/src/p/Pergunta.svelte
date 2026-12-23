<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  import Regua from './Regua.svelte';
  import { leNumero } from './respostas';
  import type { Pergunta, Resposta } from './tipos';

  /** Uma pergunta da profissão, com a peça do tipo dela. Tocar de novo na escolha tira a resposta. */
  interface Props { p: Pergunta; v: Resposta | undefined; nomeada: string; onresponde: (v: Resposta | null) => void; /** Número que não cabe não é guardado, e a tela não segue. */ onruim: (ruim: boolean) => void }
  const { p, v, nomeada, onresponde, onruim }: Props = $props();
  const ops = $derived(p.tipo === 'sim_nao' ? [[true, 'Sim'], [false, 'Não']] as [Resposta, string][] : (p.opcoes ?? []).map((o): [Resposta, string] => [o.id, o.texto]));
  // svelte-ignore state_referenced_locally
  let t = $state(v === undefined ? '' : String(v).replace('.', ','));
  /** Contas pequenas, como copos e horas, também vão de um em um. */
  const passo = $derived(p.de === 0 && (p.ate ?? 99) <= 40);
  const n = $derived(leNumero(t, p));
  const ruim = $derived(Boolean(t.trim()) && n === null);
  function digita(x: string): void {
    t = x;
    const y = leNumero(x, p);
    onresponde(y);
    onruim(Boolean(x.trim()) && y === null);
  }
  const soma = (d: number): void => digita(String(Math.max(p.de!, Math.min(p.ate!, Math.round(n ?? 0) + d))));
</script>

{#if p.tipo === 'texto'}
  <label class="campo"><span class="so-leitor">{p.texto}</span><textarea class="entrada" rows={p.principal ? 5 : 3} maxlength="2000" placeholder="Do seu jeito" value={typeof v === 'string' ? v : ''} oninput={(e) => onresponde(e.currentTarget.value.trim() ? e.currentTarget.value : null)}></textarea>{#if p.principal}<small class="miudo">Dá para falar em vez de escrever, no microfone do teclado.</small>{/if}</label>
{:else if p.tipo === 'escala'}
  <Regua valor={typeof v === 'number' ? v : null} {nomeada} pontas={p.id === 'dor' ? ['0, sem dor', '10, a pior dor'] : undefined} onmuda={onresponde} />
{:else if p.tipo === 'numero'}
  <div class="campo">
    <div class="linha numero">
      {#if passo}<button class="bt so" aria-label="Menos um" disabled={!n} onclick={() => soma(-1)}><Icone nome="menos" /></button>{/if}
      <label class="cresce"><input class="entrada" inputmode="decimal" autocomplete="off" maxlength="7" placeholder="0" aria-labelledby={nomeada} aria-invalid={ruim} value={t} oninput={(e) => digita(e.currentTarget.value)} />{#if p.unidade}<span>{n === 1 ? p.unidade.replace(/s$/, '') : p.unidade}</span>{/if}</label>
      {#if passo}<button class="bt so" aria-label="Mais um" onclick={() => soma(1)}><Icone nome="mais" /></button>{/if}
    </div>
    {#if ruim}<small class="miudo" role="alert">Escreva só o número{p.ate ? `, até ${p.ate.toLocaleString('pt-BR')}` : ''}.</small>{/if}
  </div>
{:else}
  <div class={['ops', { dois: p.tipo === 'sim_nao' }]} role="radiogroup" aria-labelledby={nomeada}>{#each ops as [k, x] (k)}<button class="op" role="radio" aria-checked={v === k} onclick={() => onresponde(v === k ? null : k)}>{x}{#if v === k}<Icone nome="certo" />{/if}</button>{/each}</div>
{/if}

<style>
  .ops {
    display: grid;
    gap: 10px;
  }
  .dois {
    grid-template-columns: 1fr 1fr;
  }
  textarea {
    resize: vertical;
    line-height: 1.5;
  }
  .numero {
    align-items: stretch;
    gap: 10px;
  }
  .numero .bt {
    width: 4em;
    height: auto;
    border-color: #8b8d91;
    padding: 0;
  }
  .numero label {
    position: relative;
  }
  .numero input {
    width: 100%;
    min-height: 2.6em;
    padding-block: 0;
    font-size: 1.5em;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .numero label span {
    position: absolute;
    right: 1.1em;
    top: 50%;
    transform: translateY(-50%);
    color: var(--tinta-2);
    pointer-events: none;
  }
</style>
