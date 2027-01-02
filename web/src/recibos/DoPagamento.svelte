<script lang="ts">
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Lista } from '../nucleo/tipos';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import QuemPagou from './QuemPagou.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { faltaNoPapel, noNomeDe, nomeDo } from './regra';
  import type { DoAno, Pagador, Pago, Recebeu, Recibo } from './tipos';

  /** O papel deste pagamento: o que já existe, ou o botão que faz, com o nome de quem vai sair nele à vista. */
  const { p, forte = false }: { p: Pago; forte?: boolean } = $props();
  const da = $derived(sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro'));
  let r = $state.raw<Recibo | null>(null);
  let veio = $state(false);
  let quem = $state.raw<Pagador | null>(null);
  let recebeu = $state.raw<Recebeu[]>([]);
  /** De qual pagamento se pergunta: com várias contas num recibo só, o primeiro que falta. */
  let deQual = $state('');
  let outros = $state.raw<Pagador[]>([]);
  let outro = $state(false);
  let v = $state({ nome: '', cpf: '' });
  let certo = $state(false);
  /** O CPF que falta na ficha de quem paga: entra aqui mesmo e fica guardado nela. */
  let numero = $state({ v: '', vale: true });
  const pedeCpf = $derived(Boolean(quem && !quem.cpf && p.paciente && !p.volta && !pal.bicho && sessao.pode('EditarPaciente')));
  let indo = $state(false);
  let erro = $state('');
  let pop = $state.raw<{ r: Recibo; novo: boolean; de: Origem } | null>(null);
  // O mesmo pedido, se a rede cair e a pessoa tocar de novo, acha o recibo que já nasceu.
  let id = uuid7();

  async function busca(): Promise<void> {
    const alvo = p.id;
    try {
      const l = await le<Lista<Recibo>>(`/recibos?lancamento_id=${alvo}`);
      if (alvo !== p.id) return;
      r = l.itens.find((x) => !x.cancelado_em) ?? null;
      veio = true;
      if (r || !p.paciente || p.volta || !da) return;
      const d = await le<DoAno>(`/pacientes/${p.paciente.id}/pagamentos?ano=${p.dia.slice(0, 4)}`);
      if (alvo !== p.id) return;
      const i = d.itens.find((x) => x.lancamento_id === alvo);
      quem = i ? { nome: i.pagador, cpf: i.cpf } : null;
      const falta = d.itens.find((x) => [alvo, ...(p.mais ?? [])].includes(x.lancamento_id) && faltaNoPapel(x.recebeu)) ?? i;
      recebeu = falta?.recebeu ?? [];
      deQual = falta?.lancamento_id ?? alvo;
      outros = d.pagadores.filter((x) => x.nome !== quem?.nome);
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    void p.id;
    void busca();
    return vigia(['recibo'], busca);
  });
  async function faz(de: Origem): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      if (!outro && pedeCpf && numero.v && quem && p.paciente) {
        const { guardaCpf } = await import('./cpf');
        await guardaCpf(p.paciente.id, quem.nome, numero.v);
        quem = { nome: quem.nome, cpf: numero.v.replace(/\D/g, '') };
        numero.v = '';
      }
      r = await pede<Recibo>('POST', '/recibos', { id, lancamentos: [p.id, ...(p.mais ?? [])], ...(outro && { pagador: { nome: v.nome.trim(), ...(v.cpf && { cpf: v.cpf }) } }) }, { repete: true });
      id = uuid7();
      outro = false;
      pop = { r, novo: true, de };
    } catch (e) {
      erro = e instanceof Error && !('codigo' in e) ? e.message : recado(e);
      if (ehErro(e, 'ja_tem_recibo')) void busca();
      // Comprovante de devolução e pagamento sem pessoa não trazem quem recebeu: o servidor é quem diz que falta.
      if (ehErro(e, 'falta_quem_atendeu')) [erro, recebeu] = ['', [{ cnpj: null, profissional_id: null, nome: null, falta_cpf: true }]];
    } finally {
      indo = false;
    }
  }
  function soube(v: Recebeu[]): void {
    recebeu = v;
    if (p.mais?.length) void busca();
  }
  const diz = $derived(p.volta ? 'Fazer o comprovante da devolução' : 'Dar recibo');
</script>

{#snippet recebedor()}{#await import('./QuemRecebe.svelte') then { default: QuemRecebe }}<QuemRecebe pagamento={deQual || p.id} v={recebeu} onmudou={soube} />{/await}{/snippet}
{#if veio && (r || da)}
  <div class="papel-do sobe">
    {#if r}
      {const x = $derived(r)}
      <button type="button" class="tem" onclick={(e) => (pop = { r: x, novo: false, de: origemDe(e) })}><span class="cresce"><b>{nomeDo(x)}</b><small>{noNomeDe({ nome: x.pagador, cpf: x.pagador_cpf })}</small>{#if x.recebeu_outro}<small class="de-outro">Saiu no nome de quem não recebeu. Abra para fazer de novo</small>{/if}</span></button>
    {:else if faltaNoPapel(recebeu)}{@render recebedor()}
    {:else if outro}
      <form class="pilha" onsubmit={(e) => { e.preventDefault(); if (certo) void faz(origemDe(e.submitter ?? (e.target as Element))); }}>
        <QuemPagou bind:v bind:vale={certo} sugere={outros} />
        <div class="linha"><button type="button" class="bt" onclick={() => (outro = false)}>Voltar</button><button class={['bt cresce', { tinta: forte }]} disabled={!certo || indo}>{diz}</button></div>
      </form>
    {:else}
      {#if pedeCpf && quem}{const nome = $derived(quem.nome)}{#await import('./CampoCpf.svelte') then { default: CampoCpf }}<CampoCpf de={nome} bind:v={numero.v} bind:vale={numero.vale} />{/await}{/if}
      <button type="button" class={['bt todo', { tinta: forte }]} disabled={indo || !numero.vale} {@attach (n) => { if (forte) n.focus({ preventScroll: true }); }} onclick={(e) => { if (p.paciente || quem || p.volta) void faz(origemDe(e)); else outro = true; }}>{indo ? 'Numerando' : diz}</button>
      {@render recebedor()}
      {#if !p.volta}<p class="nome"><span class="cresce">{quem ? noNomeDe(quem) : p.paciente ? '' : 'Diga de quem é antes'}</span><button type="button" class="bt link" onclick={() => (outro = true)}>Outra pessoa pagou</button></p>{/if}
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if r}{#await import('./DaReceita.svelte') then { default: DaReceita }}<DaReceita />{/await}{/if}
  </div>
{/if}

{#if pop}{const x = $derived(pop)}{#await import('./PopRecibo.svelte') then { default: PopRecibo }}<PopRecibo r={x.r} novo={x.novo} de={x.de} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}

<style>
  .papel-do {
    display: grid;
    gap: 6px;
  }
  .tem {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 50px;
    padding: 7px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    transition: background 160ms, border-color 160ms;
  }
  .tem:hover {
    border-color: var(--linha-forte);
    background: var(--nevoa);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small,
  .nome {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .de-outro {
    display: block;
    color: var(--atencao);
  }
  .nome {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 2px;
  }
  .nome .bt {
    padding-inline: 4px;
    font-size: 13px;
    white-space: nowrap;
  }
</style>
