<script lang="ts">
  import { untrack } from 'svelte';
  import { Fonte } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Lote from '../pecas/novas/Lote.svelte';
  import { Marca } from '../pecas/novas/marca.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { combinado, estadoDe } from './regra';
  import type { Conta, Linha, Parada, Quando } from './tipos';

  /** O que está parado numa parada, com o lote no mouse e no teclado. */
  interface Props { l: Linha; parada: Exclude<Parada, 'negado'>; mes: Quando; onmudou: () => void }
  const { l, parada, mes, onmudou }: Props = $props();
  const f = new Fonte(async () => {
    const r = await le<Lista<Conta>>(`/convenios/linhas?convenio_id=${l.id}&parada=${parada}${mes ? `&mes=${mes}` : ''}`);
    return { itens: r.itens, corta: Boolean(r.cursor) };
  });
  const marca = new Marca();
  // O caminho mudou, a lista também: quem conta é o servidor.
  $effect(() => {
    void [l, parada, mes];
    untrack(() => void f.busca());
  });
  let busca = $state('');
  let quantos = $state(50);
  let corpo = $state<HTMLElement>();
  const v = $derived.by(() => {
    const p = semAcento(busca).split(/\s+/);
    return (f.dado?.itens ?? []).filter((c) => p.every((x) => semAcento(`${c.paciente.nome} ${c.servico} ${c.profissional} ${c.senha ?? ''} ${c.protocolo ?? ''}`).includes(x)));
  });
  const ordem = $derived(v.map((c) => c.id));
  const marcados = $derived((f.dado?.itens ?? []).filter((c) => marca.ids.has(c.id)));
  const soma = (x: Conta[]): number => x.reduce((s, c) => s + c.valor, 0);
  const envia = sessao.pode('GerenciarLotesTiss') || sessao.pode('EditarFinanceiro');
  const recebe = sessao.pode('BaixarGuia') || sessao.pode('EditarFinanceiro');
  const nega = sessao.pode('RegistrarGlosa') || sessao.pode('EditarFinanceiro');
  const mexe = $derived(parada === 'feito' ? envia || recebe : parada === 'enviado' && (recebe || nega));
  type Faz = 'enviar' | 'receber' | 'negar';
  let pop = $state.raw<{ q: Faz; itens: Conta[]; de: Origem } | { q: 'conta'; c: Conta; de: Origem } | null>(null);
  const cabe = (q: Faz): boolean => (q === 'enviar' ? envia && parada === 'feito' : q === 'receber' ? recebe && parada !== 'pago' : nega && parada === 'enviado');
  const abre = (q: Faz, itens: Conta[], de: Origem): void => void (itens.length && cabe(q) && (pop = { q, itens, de }));
  const TECLA: Record<string, Faz> = { e: 'enviar', p: 'receber', n: 'negar' };
  /** Setas andam, espaço marca, T marca tudo. E, P e N fazem com os marcados ou, sem nenhum, com a linha da vez. */
  function tecla(e: KeyboardEvent): void {
    if (e.ctrlKey || e.metaKey || e.altKey || (e.target as Element).matches('input:not([type=checkbox]), select, textarea')) return;
    const linhas = [...(corpo?.querySelectorAll<HTMLElement>('tr[data-id]') ?? [])];
    const aqui = (e.target as Element).closest<HTMLElement>('tr[data-id]');
    const i = aqui ? linhas.indexOf(aqui) : -1;
    const k = e.key.toLowerCase();
    if (k === 'arrowdown' || k === 'arrowup') linhas[Math.max(0, Math.min(linhas.length - 1, i + (k === 'arrowdown' ? 1 : -1)))]?.querySelector<HTMLElement>('.nome')?.focus();
    else if (k === ' ' && aqui && mexe) marca.toca(aqui.dataset.id!, ordem, e.shiftKey);
    else if (k === 't' && mexe) marca.tudo(ordem);
    else if (TECLA[k]) {
      const um = v.find((c) => c.id === aqui?.dataset.id);
      abre(TECLA[k], marcados.length ? marcados : um ? [um] : [], origemDe(aqui ?? corpo!));
    } else return;
    e.preventDefault();
  }
  const feito = (): void => {
    marca.limpa();
    onmudou();
  };
  const TITULO = { feito: 'Feito, à espera de envio', enviado: 'Enviado, à espera do pagamento', pago: 'Pago' };
  const VAZIO = { feito: 'Nada à espera de envio. Quando um atendimento deste convênio acaba, ele aparece aqui sozinho.', enviado: 'Nada à espera de pagamento.', pago: 'Nada pago neste período ainda.' };
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="contas" bind:this={corpo} onkeydown={tecla}>
  <header class="topo"><h2>{l.nome}<span>{TITULO[parada]}</span></h2>{#if (f.dado?.itens.length ?? 0) > 6}<Acha nome="Procurar atendimento" dica="Nome, serviço ou senha" bind:valor={busca} />{/if}</header>
  {#if f.dado}
    {#if v.length}
      <Tabela nome="{l.nome}, {TITULO[parada].toLowerCase()}" vez={v}>
        {#snippet alto()}{#if mexe}<th class="marca"><Caixinha nome="Marcar todos" sim={ordem.every((x) => marca.ids.has(x))} meio={marcados.length > 0} onmuda={() => marca.tudo(ordem)} /></th>{/if}<th>Atendimento</th><th class="larga">Dia</th><th class="larga">Com quem</th><th class="larga">Senha</th><th>{parada === 'pago' ? 'Entrou em' : 'Prazo'}</th><th class="num">Valor</th>{/snippet}
        {#snippet linhas()}
          {#each v.slice(0, quantos) as c (c.id)}
            {const d = $derived(estadoDe(c, parada, sessao.hoje))}
            <tr data-id={c.id} class={['toca', { sim: marca.ids.has(c.id) }]} onclick={naLinha((e) => (pop = { q: 'conta', c, de: origemDe(e.target as Element) }))}>
              {#if mexe}<td class="marca"><Caixinha nome="Marcar {c.paciente.nome}, {diaCurto(c.dia)}" sim={marca.ids.has(c.id)} onmuda={(t) => marca.toca(c.id, ordem, t)} /></td>{/if}
              <td class="um"><button class="nome" onclick={(e) => (pop = { q: 'conta', c, de: origemDe(e) })}>{c.paciente.nome}<span>{c.servico}</span></button></td>
              <td class="larga apagado">{diaCurto(c.dia)}</td>
              <td class="larga apagado">{c.profissional}</td>
              <td class="larga apagado">{c.senha ?? ''}</td>
              <td class={['tres', d.tom || 'apagado']}><span class="so-estreita">{diaCurto(c.dia)}.{' '}</span>{d.t}</td>
              <td class="dois num">{combinado(c.valor)}</td>
            </tr>
          {/each}
        {/snippet}
      </Tabela>
      {#if v.length > quantos}<button class="bt mais" onclick={() => (quantos += 50)}>Mostrar mais {Math.min(50, v.length - quantos)}</button>{/if}
      {#if f.dado.corta}<p class="apoio">São os primeiros 500. Escolha um mês para ver os outros.</p>{/if}
      {#if mexe}<p class="miudo teclas"><kbd>↑</kbd><kbd>↓</kbd> anda <kbd>espaço</kbd> marca <kbd>T</kbd> todos {#if cabe('enviar')}<kbd>E</kbd> enviei {/if}{#if cabe('receber')}<kbd>P</kbd> pagaram {/if}{#if cabe('negar')}<kbd>N</kbd> negaram{/if}</p>{/if}
    {:else}<p class="nada">{busca ? 'Nada com esse nome.' : VAZIO[parada]}</p>{/if}
  {:else if f.erro}<p class="erro" role="alert">{f.erro} <button class="bt link" onclick={f.busca}>Tentar de novo</button></p>
  {:else}<Osso n={4} />{/if}
</div>

{#if marcados.length && !pop}
  <Lote diz={plural(marcados.length, 'atendimento', 'atendimentos')} sub={reais(soma(marcados))} onlimpa={() => marca.limpa()}>
    {#if cabe('enviar')}<button class="bt tinta" onclick={(e) => abre('enviar', marcados, origemDe(e))}>Enviei ao convênio</button>{/if}
    {#if cabe('receber')}<button class={['bt', { tinta: parada === 'enviado' }]} onclick={(e) => abre('receber', marcados, origemDe(e))}>Pagaram</button>{/if}
    {#if cabe('negar')}<button class="bt" onclick={(e) => abre('negar', marcados, origemDe(e))}>Negaram</button>{/if}
  </Lote>
{/if}

{#if pop?.q === 'conta'}{const p = $derived(pop)}
  {#await import('./PopConta.svelte') then { default: PopConta }}<PopConta c={f.dado?.itens.find((x) => x.id === p.c.id) ?? p.c} {l} {parada} de={p.de} onfecha={() => (pop = null)} {onmudou} />{/await}
{:else if pop}{const p = $derived(pop)}
  {#await import('./PopLote.svelte') then { default: PopLote }}<PopLote faz={p.q} itens={p.itens} {l} de={p.de} onfecha={() => (pop = null)} onpronto={feito} />{/await}
{/if}

<style>
  .contas {
    display: grid;
    gap: 12px;
  }
  .topo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: var(--alvo);
  }
  h2 span {
    margin-left: 10px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 450;
  }
  .atencao {
    color: var(--atencao);
    font-weight: 550;
  }
  .critico {
    color: var(--critico);
    font-weight: 550;
  }
  .so-estreita {
    display: none;
  }
  .mais {
    justify-self: start;
  }
  .nada {
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
  .teclas {
    display: none;
  }
  kbd {
    margin-left: 10px;
    padding: 1px 5px;
    border: 1px solid var(--linha-forte);
    border-radius: 5px;
    font: inherit;
    font-size: 11.5px;
  }
  kbd + kbd {
    margin-left: 3px;
  }
  @media (hover: hover) and (min-width: 1181px) {
    .teclas {
      display: block;
    }
  }
  @media (max-width: 1180px) {
    /* O prazo é o que importa: quebra a linha, e nunca vira reticências. */
    td.tres {
      white-space: normal;
    }
    .so-estreita {
      display: inline;
    }
  }
  @media (max-width: 760px) {
    h2 span {
      display: block;
      margin: 0;
    }
  }
</style>
