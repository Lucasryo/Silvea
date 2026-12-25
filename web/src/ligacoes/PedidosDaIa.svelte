<script lang="ts">
  import { slide } from 'svelte/transition';
  import { passos } from '../desfazer/passos.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id, Instante, Lista } from '../nucleo/tipos';
  import Osso from '../pecas/novas/Osso.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Fita from './Fita.svelte';
  import { acerta, campo, FIM, frase, prazo, valor, type PedidoIa } from './ia';
  import { quandoFoi } from './tipos';

  /**
   * O que a IA quer mudar e ainda não mudou. Um pedido fica aberto por vez, com o antes, o depois e o dia em volta.
   * No Hoje, o cartão só existe quando há pedido. Em Recados, a tela inteira traz também o que já foi decidido.
   */
  const { inteira = false }: { inteira?: boolean } = $props();
  let l = $state.raw<PedidoIa[] | null>(null);
  let foram = $state.raw<PedidoIa[]>([]);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let escolhido = $state<Id>('');
  /** O que a pessoa está fazendo com o pedido aberto. */
  let faz = $state<'' | 'acerta' | 'recusa'>('');
  let novo = $state<Record<string, string>>({});
  let hora = $state<Instante | null>(null);
  let disse = $state('');
  let varios = $state(false);
  let marcados = $state<Id[]>([]);
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  /** No Hoje ele divide a tela com o que espera pela pessoa: mostra poucos, e a gota fica com o cartão principal. */
  const vistos = $derived(inteira || varios ? (l ?? []) : (l ?? []).slice(0, 4));
  const tinta = $derived(inteira ? 'bt tinta' : 'bt');
  const vivo = $derived(l?.find((p) => p.id === escolhido) ?? l?.[0]);
  const lote = $derived((l ?? []).filter((p) => marcados.includes(p.id)));
  const calmo = matchMedia('(prefers-reduced-motion: reduce)').matches;

  async function olha(): Promise<void> {
    try {
      const [a, b] = await Promise.all([le<Lista<PedidoIa>>('/ligacoes/ia/pedidos'), inteira ? le<Lista<PedidoIa>>('/ligacoes/ia/pedidos?situacao=decididos') : null]);
      // Quem está acertando um pedido não perde o que escreveu.
      l = a.itens;
      if (b) {
        foram = b.itens;
        cursor = b.cursor ?? null;
      }
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  async function mais(): Promise<void> {
    const r = await le<Lista<PedidoIa>>(`/ligacoes/ia/pedidos?situacao=decididos&cursor=${cursor}`).catch((e) => void avisos.ruim(recado(e)));
    if (r) [foram, cursor] = [[...foram, ...r.itens], r.cursor ?? null];
  }
  deTempos(olha, 60_000);
  $effect(() => vigia(['pedido_ia', 'compromisso'], () => void olha()));

  function abre(p: PedidoIa): void {
    escolhido = p.id;
    faz = '';
    hora = null;
  }
  function comeca(p: PedidoIa): void {
    escolhido = p.id;
    novo = Object.fromEntries(acerta(p).map((c) => [c, String(p.mudancas.find((m) => m.campo === c)?.depois ?? '')]));
    hora = null;
    faz = 'acerta';
  }
  /** Só o que mudou de verdade vai para o servidor. */
  function corpo(p: PedidoIa): Record<string, unknown> | undefined {
    if (faz !== 'acerta') return undefined;
    const c: Record<string, unknown> = {};
    for (const m of p.mudancas) if (m.campo in novo && novo[m.campo] !== String(m.depois ?? '')) c[m.campo] = novo[m.campo]!.trim() || null;
    if (hora) c.comeca_em = hora;
    return Object.keys(c).length ? c : undefined;
  }
  const FEITO: Record<string, string> = { marcar_horario: 'Horário marcado.', confirmar_horario: 'Horário confirmado.', desmarcar_horario: 'Horário desmarcado.', cadastrar_paciente: 'Cadastro criado.', corrigir_cadastro: 'Cadastro corrigido.', anotar_contato: 'Contato anotado.' };
  const some = (p: PedidoIa): void => {
    l = (l ?? []).filter((x) => x.id !== p.id);
    marcados = marcados.filter((x) => x !== p.id);
  };
  const manda = (p: PedidoIa, sim: boolean, c?: Record<string, unknown>): Promise<PedidoIa> =>
    pede<PedidoIa>('POST', `/ligacoes/ia/pedidos/${p.id}/${sim ? 'aprovar' : 'recusar'}`, sim ? { versao: p.versao, visto: p.visto, ...(c && { corpo: c }) } : { versao: p.versao, ...(disse.trim() && { recado: disse.trim() }) }, { repete: false });
  async function decide(p: PedidoIa, sim: boolean): Promise<void> {
    if (indo) return;
    indo = true;
    try {
      await manda(p, sim, sim ? corpo(p) : undefined);
      avisos.mostra(sim ? (FEITO[p.ferramenta] ?? 'Feito.') : 'Recusado. Nada mudou.');
      some(p);
      faz = '';
      disse = '';
      if (inteira) void olha();
    } catch (e) {
      avisos.ruim(ehErro(e, 'versao_antiga') ? 'Isto mudou desde que você abriu. Confira o antes e o depois outra vez.' : recado(e));
      void olha();
    }
    indo = false;
  }
  /** Um depois do outro, na ordem da fila: o que não der certo fica, e o resto vai. */
  async function todos(sim: boolean): Promise<void> {
    indo = true;
    let certos = 0, ultimo = '';
    for (const p of lote) {
      try {
        await manda(p, sim);
        some(p);
        certos++;
      } catch (e) {
        ultimo = recado(e);
      }
    }
    indo = false;
    if (ultimo) avisos.ruim(`${certos ? `${plural(certos, 'foi', 'foram')}. ` : ''}${plural(marcados.length, 'ficou', 'ficaram')} na fila: ${ultimo}`);
    else {
      // Cada pedido é um passo. Desfazer aqui voltaria só o último: com vários, abre a história, que volta um a um.
      if (sim && certos > 1) avisos.mostra(`${certos} pedidos aprovados.`, () => (passos.historia = {}), 'Ver o que mudou');
      else avisos.mostra(sim ? 'Pedido aprovado.' : plural(certos, 'pedido recusado', 'pedidos recusados') + '. Nada mudou.');
      varios = false;
    }
    void olha();
  }
</script>

{#snippet dito(p: PedidoIa)}{const t = $derived(frase(p, quando))}{t[0]} <b>{t[1]}</b>{t[2]}{/snippet}

{#if erro && inteira && !l}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>
{:else if !l}{#if inteira}<Osso n={4} />{/if}
{:else if l.length}
  <section class="cartao" aria-labelledby="t-ia">
    <header><h2 id="t-ia">A IA pede o seu sim<span>{l.length}</span></h2>{#if l.length > 1}<button class="bt solto" aria-pressed={varios} onclick={() => { varios = !varios; marcados = []; }}>{varios ? 'Um por vez' : 'Escolher vários'}</button>{/if}</header>
    <ul>{#each vistos as p (p.id)}
      {const aberto = $derived(p.id === vivo?.id && !varios)}
      {const falta = $derived(prazo(p.vence_em, sessao.agora))}
      <li class={{ viva: aberto, luz: aberto && inteira }} out:slide={{ duration: calmo ? 0 : 240 }}>
        {#if varios}<label class="topo"><input type="checkbox" value={p.id} bind:group={marcados} disabled={!p.pode} /><span class="cresce">{@render dito(p)}</span></label>
        {:else}<button class="topo" aria-expanded={aberto} onclick={() => abre(p)}><span class="cresce">{@render dito(p)}</span>{#if falta && !aberto}<small class="logo">{falta}</small>{/if}</button>{/if}
        {#if aberto}<div class="corpo" transition:slide={{ duration: calmo ? 0 : 280 }}>
          <p class="apoio">{p.ia.nome}, {quando(p.criado_em)}.{#if p.tipo}{' '}{p.tipo}{p.profissional ? ` com ${p.profissional}` : ''}.{/if}{#if falta}{' '}<em>{falta}.</em>{/if}</p>
          {#if p.por_que}<p class="porque">{p.por_que}</p>{/if}
          {#if p.quando && p.profissional_id && sessao.pode('VerAgenda')}<Fita quando={hora ?? p.quando} profissional={p.profissional_id} tipo={p.tipo_id} alvo={p.alvo} sai={p.ferramenta === 'desmarcar_horario'} acerta={faz === 'acerta' && p.ferramenta === 'marcar_horario'} onescolhe={(t) => (hora = t)} />{/if}
          {#if p.mudancas.length}<dl>{#each p.mudancas as m (m.campo)}{const antes = $derived(valor(m.campo, m.antes))}<div><dt>{campo(m.campo)}</dt><dd>{#if faz === 'acerta' && m.campo in novo}<input class="entrada" aria-label={campo(m.campo)} type={/^\d{4}-\d\d-\d\d$/.test(String(m.depois ?? '')) ? 'date' : 'text'} bind:value={novo[m.campo]} />{#if antes}<small>Hoje está {antes}</small>{/if}{:else}{#if antes}<s>{antes}</s>{/if}<b>{valor(m.campo, m.depois) || 'Fica vazio'}</b>{/if}</dd></div>{/each}</dl>{/if}
          {#if !p.tem_volta}<p class="apoio">Este não tem desfazer. Se errar, apague o contato em Contatos.</p>{/if}
          {#if faz === 'recusa'}<form class="nao surge" onsubmit={(e) => { e.preventDefault(); void decide(p, false); }}><label class="campo"><span>Recado para a IA, se quiser</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" autofocus maxlength="300" placeholder="Prefere à tarde" bind:value={disse} /></label><div class="linha"><button class="bt critico" disabled={indo}>Recusar</button><button type="button" class="bt" onclick={() => (faz = '')}>Voltar</button></div></form>
          {:else if p.pode}<div class="linha quebra acoes"><button class={tinta} disabled={indo} onclick={() => decide(p, true)}>{faz === 'acerta' && corpo(p) ? 'Aprovar com o acerto' : 'Aprovar'}</button>
            {#if faz === 'acerta'}<button class="bt" onclick={() => { faz = ''; hora = null; }}>Deixar como veio</button>{:else if p.ferramenta === 'marcar_horario' || acerta(p).length}<button class="bt" onclick={() => comeca(p)}>Ajustar</button>{/if}
            <button class="bt solto" onclick={() => { disse = ''; faz = 'recusa'; }}>Recusar</button>{#if p.paciente_id && sessao.pode('VerFichaPaciente')}<a class="bt solto" href="/pacientes/{p.paciente_id}" {@attach liga}>Abrir a ficha</a>{/if}</div>{/if}
        </div>{/if}
      </li>{/each}</ul>
    {#if vistos.length < l.length}<a class="bt solto todo" href="/interno/ia" {@attach liga}>Ver os {l.length}</a>{/if}
    {#if varios}<footer class="linha quebra surge"><span class="cresce" role="status">{marcados.length ? plural(marcados.length, 'marcado', 'marcados') : 'Marque os que você já leu.'}</span>{#if marcados.length < l.filter((p) => p.pode).length}<button class="bt solto" onclick={() => (marcados = l!.filter((p) => p.pode).map((p) => p.id))}>Marcar todos</button>{/if}<button class="bt" disabled={indo || !marcados.length} onclick={() => { disse = ''; void todos(false); }}>Recusar</button><button class={tinta} disabled={indo || !marcados.length} onclick={() => todos(true)}>Aprovar</button></footer>{/if}
  </section>
{:else if inteira}<Vazio titulo="Nenhum pedido esperando" texto="Quando uma IA quiser marcar, desmarcar ou corrigir algo, o pedido aparece aqui antes de mudar qualquer coisa." />{/if}

{#if inteira && foram.length}<section class="foram" aria-labelledby="t-foram"><h2 id="t-foram">Já decididos</h2><ul>{#each foram as p (p.id)}<li><span class="cresce">{@render dito(p)}{#if p.recado}<small>{p.recado}</small>{/if}</span><small>{FIM[p.situacao]}{p.ajustado ? ' com ajuste' : ''}{p.decidido_por ? ` por ${p.decidido_por}` : ''}. {alta(quando(p.decidido_em ?? p.vence_em))}.</small></li>{/each}</ul>{#if cursor}<button class="bt todo" onclick={mais}>Ver os de antes</button>{/if}</section>{/if}

<style>
  .cartao {
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    min-height: 47px;
    padding: 4px 6px 4px 16px;
    border-bottom: 1px solid var(--linha);
  }
  h2 {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 8px;
    font-size: 14px;
  }
  h2 span {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 6px;
    background: var(--bandeja);
    color: var(--tinta-2);
    font-size: 12px;
    line-height: 20px;
    text-align: center;
  }
  .cartao li {
    position: relative;
    min-width: 0;
    transition: background-color 200ms;
  }
  .cartao li + li {
    border-top: 1px solid var(--linha);
  }
  .viva {
    background: var(--nevoa);
  }
  .luz::before {
    content: '';
    position: absolute;
    left: 0;
    top: 12px;
    bottom: 12px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--ambar);
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 46px;
    padding: 8px 16px;
    text-align: left;
    cursor: pointer;
  }
  li:not(.viva) .topo:hover {
    background: var(--nevoa);
  }
  .topo input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  b {
    font-weight: 600;
  }
  .logo,
  em {
    color: var(--atencao);
    font-style: normal;
    font-weight: 600;
  }
  .logo {
    flex: none;
    font-size: 12.5px;
  }
  .corpo {
    display: grid;
    gap: 12px;
    padding: 0 16px 14px;
  }
  .corpo > .apoio:first-child {
    margin-top: -6px;
  }
  .porque {
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--papel);
    overflow-wrap: anywhere;
  }
  dl > div {
    display: grid;
    grid-template-columns: 132px minmax(0, 1fr);
    gap: 12px;
    align-items: baseline;
    padding: 7px 0;
    border-top: 1px solid var(--linha);
  }
  dl > div:last-child {
    border-bottom: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    overflow-wrap: anywhere;
  }
  s {
    margin-right: 10px;
    color: var(--tinta-2);
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .nao {
    display: grid;
    gap: 10px;
  }
  .acoes {
    gap: 8px;
  }
  footer {
    gap: 8px;
    padding: 10px 10px 10px 16px;
    border-top: 1px solid var(--linha);
    background: var(--nevoa);
  }
  .foram {
    margin-top: 28px;
  }
  .foram h2 {
    margin-bottom: 6px;
  }
  .foram li {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 16px;
    padding: 11px 0;
    border-top: 1px solid var(--linha);
  }
  .foram li span small {
    display: block;
  }
  @media (max-width: 760px) {
    .acoes .bt {
      flex: 1 1 auto;
    }
    dl > div {
      grid-template-columns: 96px minmax(0, 1fr);
    }
    footer span,
    .foram li > * {
      flex-basis: 100%;
    }
    footer .bt {
      flex: 1;
    }
  }
</style>
