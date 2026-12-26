<script lang="ts">
  import { recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import Pagar from './Pagar.svelte';
  import { chama, insiste } from './porta';
  import { tela } from './tela.svelte';
  import type { Aberto, ContaDaVez } from './tipos';

  /** Pagar a própria consulta, antes ou depois dela. O valor é o da clínica, e quem confirma que caiu é ela, ou o banco dela. */
  const { a: inicial, ato, clinica, forte }: { a: ContaDaVez; forte: boolean; ato: 'consulta' | 'sessão'; clinica: string } = $props();
  // svelte-ignore state_referenced_locally
  let a = $state.raw<ContaDaVez | null>(inicial);
  let indo = $state(false);
  let erro = $state('');
  async function paga(): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      a = await insiste(() => chama<ContaDaVez>('POST', '/pagar'), (e) => (tela.semRede = e));
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  // Com o banco da clínica ligado, a baixa leva segundos. Depois de dez minutos parado, quem volta à tela pergunta de novo.
  $effect(() => {
    if (!a?.pix?.sozinho) return;
    let n = 0;
    const t = setInterval(() => void (n++ < 60 ? volta() : clearInterval(t)), 10_000);
    return () => clearInterval(t);
  });
  /** Voltou do banco: a clínica pode já ter conferido. */
  async function volta(): Promise<void> {
    if (document.hidden || !a?.pix) return;
    const r = await chama<Aberto>('POST', '/abrir').catch(() => null);
    const v = r?.assunto === 'chegada' ? r.chegada : r?.assunto === 'preconsulta' ? r.preconsulta : null;
    if (!v) return;
    const novo = v.a_pagar ?? null;
    // O código que a pessoa já copiou não some da tela enquanto a conta é a mesma.
    a = novo && !novo.pago && !novo.pix && novo.valor === a?.valor ? { ...novo, pix: a.pix } : novo;
  }
</script>

<svelte:document onvisibilitychange={volta} />
{#if a?.pago}<p class="pago sobe" role="status"><b>{ato === 'sessão' ? 'Sessão' : 'Consulta'} paga.</b> {reais(a.valor)}, para a {clinica}.{#if a.credito}{' '}Você tem {reais(a.credito)} de crédito na clínica.{/if}</p>
{:else if a?.pix}<Pagar {a} {clinica} {forte} titulo={a.entrou ? `Recebemos ${reais(a.entrou)}. Falta` : ato === 'sessão' ? 'A sua sessão' : 'A sua consulta'} />
{:else if a}
  <section class="sobe" aria-labelledby="t-paga">
    <span class="cresce"><span id="t-paga" class="apoio">{ato === 'sessão' ? 'A sessão' : 'A consulta'} {a.entrou ? 'ainda tem' : 'custa'}</span><b>{reais(a.valor)}</b></span>
    <button class={['bt', { tinta: forte }]} disabled={indo} onclick={paga}>{indo ? 'Preparando' : 'Pagar com Pix'}</button>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </section>
{/if}

<style>
  section {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
    padding: 14px 20px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
  }
  b {
    display: block;
    font-size: 1.25em;
    font-variant-numeric: tabular-nums;
  }
  .pago {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .pago b {
    display: inline;
    font-size: 1em;
  }
</style>
