<script lang="ts">
  import { formaDe } from '../caixa/rio';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import type { Forma, Lancamento } from '../dinheiro/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Centavos, Id } from '../nucleo/tipos';
  import { passos } from '../desfazer/passos.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import DoPagamento from '../recibos/DoPagamento.svelte';
  import Recebido from '../recibos/Recebido.svelte';
  import type { Pago } from '../recibos/tipos';
  import { liga } from '../nucleo/rota.svelte';
  import { contas, troco, type Balcao, type Caiu, type Conta } from './chave';
  import Codigo from './Codigo.svelte';
  import Credito from './Credito.svelte';

  /** Receber de quem está na frente: o que ela deve, como vai pagar, pronto. Quem confirma viu o dinheiro. */
  const { compromisso, b, de, onfecha, onmudou, inicial }: { compromisso: Id; b: Balcao; de: Origem; onfecha: () => void; onmudou: () => void; /** O que já foi dito: quanto e como. */ inicial?: { valor: Centavos | null; forma: Forma | null } | undefined } = $props();
  const FORMAS: { v: Forma; t: string }[] = [{ v: 'pix', t: 'Pix' }, { v: 'credito', t: 'Crédito' }, { v: 'debito', t: 'Débito' }, { v: 'dinheiro', t: 'Dinheiro' }];
  let devolvendo = $state.raw<{ id: Id; de: Origem } | null>(null);
  async function devolve(id: Id, o: Origem): Promise<void> {
    if (sessao.pode('EditarFinanceiro')) devolvendo = { id, de: o };
    else if (!(await passos.voltaDa(id, o))) erro = 'Quem cuida do caixa devolve este valor, na tela Caixa.';
  }
  const todas = $derived(contas(b));
  // svelte-ignore state_referenced_locally
  let k = $state((inicial?.valor ? contas(b).find((c) => c.valor === inicial.valor)?.k : contas(b)[0]?.k) ?? 'outro');
  const conta = $derived<Conta | undefined>(todas.find((c) => c.k === k));
  // svelte-ignore state_referenced_locally
  let livre = $state<Centavos | null>(k === 'outro' ? (inicial?.valor ?? null) : null);
  let que = $state('');
  // svelte-ignore state_referenced_locally
  let forma = $state<Forma | null>(inicial?.forma && ['pix', 'credito', 'debito', 'dinheiro'].includes(inicial.forma) ? inicial.forma : null);
  let veio = $state<Centavos | null>(null);
  /** A cobrança que o QR mostra. Nasce quando a pessoa pede o código. */
  let cobranca = $state.raw<{ id: Id; versao: number; valor: Centavos } | null>(null);
  let id = uuid7();
  let erro = $state('');
  let indo = $state(false);
  const valor = $derived(cobranca?.valor ?? conta?.valor ?? livre);
  const volta = $derived(forma === 'dinheiro' && valor ? troco(valor, veio) : null);
  const vale = $derived(Boolean(valor) && !indo && (forma !== 'dinheiro' || veio === null || veio >= valor!));
  /** O servidor recusa se outra pessoa mexeu no dinheiro deste horário depois que esta tela leu. */
  const vistos = $derived([...b.abertas, ...b.recebidas].filter((l) => l.daqui).length);
  const novo = $derived({ valor, vistos, ...(conta ? { ...(conta.feitos && { feitos: conta.feitos, descricao: conta.nome }) } : que.trim().length > 1 ? { descricao: que.trim() } : {}) });

  async function faz(f: () => Promise<void>): Promise<void> {
    indo = true;
    erro = '';
    try {
      await f();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_invalido', 'balcao_mudou')) onmudou();
    } finally {
      indo = false;
    }
  }
  async function abreConta(): Promise<{ id: Id; versao: number; valor: Centavos }> {
    if (conta?.aberta) return conta.aberta;
    const l = await pede<Lancamento>('POST', `/balcao/${compromisso}`, { id, ...novo }, { repete: true });
    id = uuid7();
    onmudou();
    return l;
  }
  const mostraQr = (): Promise<void> => faz(async () => void (cobranca = await abreConta()));
  /** O crédito entra na conta escolhida. Se não cobre tudo, a janela segue com o que falta. */
  const credito = $derived(conta?.aberta?.usa_credito === false ? 0 : (b.credito ?? 0));
  const usaCredito = (): Promise<void> =>
    faz(async () => {
      const c = cobranca ?? (await abreConta());
      // A que nasceu agora fica: tocar de novo não cria outra.
      if (!conta?.aberta) cobranca = c;
      const r = await pede<{ lancamento: Lancamento; usado: Centavos; falta: Lancamento | null }>('POST', `/caixa/${c.id}/credito`, { versao: c.versao }, { repete: true });
      if (r.falta) cobranca = r.falta;
      else entrou = { p: { id: r.lancamento.id, valor: r.usado, dia: sessao.hoje, paciente: b.paciente }, diz: `${primeiro(b.paciente.nome)}, com o crédito que tinha.` };
      onmudou();
    });
  /** Entrou agora: a janela vira a pergunta do recibo. */
  let entrou = $state.raw<{ p: Pago; diz: string } | null>(null);
  /** Recibo de um que já tinha entrado hoje. */
  let ver = $state<Id | null>(null);
  /** O banco contou que caiu, ou alguém confirmou em outra tela: ninguém precisa tocar. */
  function caiu(_: boolean, foi: Caiu | null): void {
    if (entrou || !cobranca) return;
    entrou = { p: { id: cobranca.id, valor: cobranca.valor, dia: sessao.hoje, paciente: b.paciente }, diz: `${primeiro(b.paciente.nome)}, no Pix. O banco confirmou.${foi?.credito ? ` Pagou ${reais(foi.credito)} a mais, e ficou de crédito.` : ''}` };
    onmudou();
  }
  const recebe = (): Promise<void> =>
    faz(async () => {
      const ja = cobranca ?? conta?.aberta;
      const quanto = valor!;
      const troca = volta;
      const l = ja ? await pede<Lancamento>('POST', `/caixa/${ja.id}/confirmar`, { versao: ja.versao, forma }, { repete: true }) : await pede<Lancamento>('POST', `/balcao/${compromisso}`, { id, ...novo, forma }, { repete: true });
      entrou = { p: { id: l.id, valor: quanto, dia: sessao.hoje, paciente: b.paciente }, diz: troca ? `Troco de ${reais(troca)} para ${primeiro(b.paciente.nome)}` : `${primeiro(b.paciente.nome)}, ${forma === 'pix' ? 'no Pix' : `${forma === 'dinheiro' ? 'em' : 'no'} ${formaDe(forma).toLowerCase()}`}` };
      onmudou();
    });
</script>

<Pop capa="recebe" titulo="Receber de {primeiro(b.paciente.nome)}" sub={b.convenio ? `${b.tipo}, ${b.convenio}` : b.tipo} {de} largura={430} {onfecha}>
  {#snippet children(fecha)}
    {#if entrou}<Recebido p={entrou.p} diz={entrou.diz} {fecha} />
    {:else}<form class="pilha" onsubmit={(e) => { e.preventDefault(); if (vale && forma) void recebe(); }}>
      {#if !cobranca}
        <div class="contas" data-mao role="radiogroup" aria-label="O que vai pagar">
          {#each todas as c (c.k)}
            <label class={['conta', { sim: k === c.k }]}><input type="radio" name="conta" value={c.k} bind:group={k} /><span class="cresce"><b>{c.nome}</b>{#if c.diz}<small class={{ venceu: c.aberta?.atrasado }}>{c.diz}</small>{/if}</span><span class="quanto">{reais(c.valor)}</span></label>
          {/each}
          <label class={['conta', { sim: k === 'outro' }]}><input type="radio" name="conta" value="outro" bind:group={k} /><span class="cresce"><b>Outro valor</b></span></label>
        </div>
        {#if k === 'outro'}
          <div class="linha sobe livre" data-mao><div class="quanto-campo"><CampoReais rotulo="Quanto" valor={livre} onmuda={(v) => (livre = v)} foco={!todas.length} /></div><label class="campo cresce"><span>Do que é</span><input class="entrada" maxlength="200" placeholder={b.tipo} bind:value={que} /></label></div>
        {/if}
      {/if}
      {#if credito && valor}<Credito {credito} {valor} {indo} onusa={usaCredito} />{/if}
      <div data-mao data-mao-falta={forma ? undefined : ''} tabindex="-1"><Chips nome="Como vai pagar" opcoes={FORMAS} valor={forma} onmuda={(f) => (forma = f)} /></div>
      {#if forma === 'pix' && b.tem_pix}
        {#if cobranca}<Codigo id={cobranca.id} onfalta={(f) => { cobranca = f; onmudou(); }} onpago={caiu} />
        {:else}<button type="button" class="bt todo" disabled={!vale} onclick={mostraQr}>Mostrar o QR{valor ? ` de ${reais(valor)}` : ''}</button>{/if}
      {:else if forma === 'pix'}<p class="apoio sobe">A clínica ainda não tem chave Pix aqui. {#if sessao.pode('ConfigurarFaturamento')}<a href="/clinica" {@attach liga}>Cadastrar a chave</a> e o QR aparece nesta janela.{:else}A gerência cadastra em Dados da clínica, e o QR passa a aparecer aqui.{/if}</p>
      {:else if forma === 'dinheiro'}
        <div class="linha sobe troco"><div class="quanto-campo"><CampoReais rotulo="Entregou" valor={veio} onmuda={(v) => (veio = v)} foco /></div><p class="cresce" role="status">{#if volta}<small>Troco</small><b>{reais(volta)}</b>{:else if veio !== null && valor && veio < valor}<small>Ainda falta</small><b class="venceu">{reais(valor - veio)}</b>{/if}</p></div>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" data-mao-fim disabled={!vale || !forma}>{forma === 'pix' ? 'Vi o Pix cair, receber' : `Receber${valor ? ` ${reais(valor)}` : ''}`}</button>
      {#if b.recebidas.length}
        <ul class="ja">{#each b.recebidas as r (r.id)}<li><span class="cresce">{r.descricao}, {r.forma === 'pix' ? 'Pix' : formaDe(r.forma).toLowerCase()} às {horaDe(r.quando, sessao.fuso)}{#if r.devolvido}. {r.devolvido < r.valor ? `${reais(r.devolvido)} já voltaram` : 'Devolvido'}{/if}</span>{reais(r.valor)}<button type="button" class="bt solto" aria-expanded={ver === r.id} aria-label="Recibo de {r.descricao}, {reais(r.valor)}" onclick={() => (ver = ver === r.id ? null : r.id)}>Recibo</button>{#if r.valor > r.devolvido}<button type="button" class="bt solto" aria-label="Devolver {r.descricao}, {reais(r.valor)}" onclick={(e) => devolve(r.id, origemDe(e))}>Devolver</button>{/if}</li>{#if ver === r.id}<li class="do"><DoPagamento p={{ id: r.id, valor: r.valor, dia: sessao.hoje, paciente: b.paciente }} /></li>{/if}{/each}</ul>
      {/if}
    </form>{/if}
  {/snippet}
</Pop>
{#each devolvendo ? [devolvendo] : [] as v (v)}{#await import('./PopDevolver.svelte') then { default: PopDevolver }}<PopDevolver id={v.id} de={v.de} onfecha={() => (devolvendo = null)} {onmudou} />{/await}{/each}

<style>
  .contas {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .conta {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 48px;
    padding: 7px 14px;
    cursor: pointer;
    transition: background 160ms;
  }
  .conta + .conta {
    border-top: 1px solid var(--linha);
  }
  .conta:hover {
    background: var(--nevoa);
  }
  .sim {
    background: var(--suave);
  }
  .conta:has(:focus-visible) {
    outline: 2px solid var(--cor);
    outline-offset: -2px;
  }
  input[type='radio'] {
    accent-color: var(--cor);
    width: 16px;
    height: 16px;
  }
  .conta b {
    display: block;
    font-weight: 550;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .quanto,
  .ja {
    font-variant-numeric: tabular-nums;
  }
  .quanto {
    font-weight: 600;
  }
  .livre,
  .troco {
    align-items: flex-end;
    gap: 12px;
  }
  .quanto-campo {
    width: 140px;
  }
  .troco p b {
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  .venceu {
    color: var(--critico);
  }
  .ja {
    display: grid;
    gap: 6px;
    padding-top: 12px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ja li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ja :global(svg) {
    color: var(--feito);
  }
  .ja li.do {
    display: block;
    padding-bottom: 6px;
  }
</style>
