<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import type { ItemEstoque, Lote, Movimento, TipoMovimento } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import { leValidade } from './conta';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';

  /** Tudo o que se faz com um item, num lugar só. Usar é o primeiro porque é o que mais acontece. */
  interface Props { item: ItemEstoque; tipo?: TipoMovimento; de: Origem; onfecha: () => void; onmudou: (i: ItemEstoque) => void; onajusta: (() => void) | undefined }
  const { item, tipo: comeco = 'uso', de, onfecha, onmudou, onajusta }: Props = $props();
  const TIPOS: { v: TipoMovimento; t: string }[] = [{ v: 'uso', t: 'Usar' }, { v: 'entrada', t: 'Entrada' }, { v: 'perda', t: 'Perda' }, { v: 'contagem', t: 'Contar' }];
  // svelte-ignore state_referenced_locally
  let tipo = $state(comeco);
  // svelte-ignore state_referenced_locally
  let n = $state<number | null>(comeco === 'entrada' ? item.passo : 1);
  let lote = $state('');
  let vence = $state('');
  let destino = $state('');
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  let historia = $state.raw<Movimento[] | null>(null);
  let id = uuid7();
  const vivos = $derived(item.lotes.filter((l) => l.saldo > 0));
  const conhecido = $derived(item.lotes.find((l) => l.lote.toLowerCase() === lote.trim().toLowerCase()));
  const leu = $derived(leValidade(vence));
  const valida = $derived(leu !== null && leu >= sessao.hoje);
  const MOTIVOS: Partial<Record<TipoMovimento, string[]>> = { perda: ['Venceu', 'Quebrou ou abriu', 'Contaminou'], contagem: ['Contagem da semana', 'Faltou lançar', 'Lançado a mais'] };
  function muda(t: TipoMovimento): void {
    tipo = t;
    n = t === 'entrada' ? item.passo : t === 'contagem' ? item.saldo : 1;
    lote = '';
    motivo = '';
    erro = '';
  }
  // A frase mostra o resultado antes de confirmar.
  const depois = $derived(n === null ? null : tipo === 'entrada' ? item.saldo + n : tipo === 'contagem' ? (lote ? item.saldo - (conhecido?.saldo ?? 0) + n : n) : item.saldo - n);
  const dizDia = (q: string): string => `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, ${horaDe(q, sessao.fuso)}`;

  /** O item já mudado, com o que saiu ou entrou de cada lote. */
  type Movido = ItemEstoque & { movimentos: { lote: string; quantidade: number }[] };
  // Daqui para baixo o cartão pode já ter fechado, e com ele o `item`: tudo sai da resposta do servidor.
  /** Desfazer conta de novo o lote mexido. O histórico guarda os dois passos. */
  async function volta(m: Movido): Promise<void> {
    try {
      const { itens } = await le<{ itens: ItemEstoque[] }>('/estoque');
      const agora = itens.find((i) => i.id === m.id);
      let ultimo: ItemEstoque | undefined;
      for (const x of m.movimentos) {
        const tem = agora?.lotes.find((l) => l.lote === x.lote)?.saldo ?? 0;
        ultimo = await pede<Movido>('POST', '/estoque/movimentos', { id: uuid7(), item_id: m.id, tipo: 'contagem', quantidade: Math.max(0, tem - x.quantidade), lote: x.lote, motivo: 'Desfeito logo depois de lançar' }, { repete: true });
      }
      if (ultimo) onmudou(ultimo);
      avisos.mostra(`${m.nome} voltou como estava.`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (n === null || (tipo !== 'contagem' && n < 1)) return void (erro = 'Diga a quantidade.');
    if (tipo === 'entrada' && !lote.trim()) return void (erro = 'O lote está na embalagem. Escreva como está lá.');
    if (tipo === 'entrada' && !conhecido && vence.trim() && !valida) return void (erro = leu ? 'Esse lote já venceu.' : 'Escreva a validade assim: 08/2028.');
    if ((tipo === 'perda' || tipo === 'contagem') && motivo.trim().length < 3) return void (erro = 'Diga o motivo em poucas palavras.');
    indo = true;
    erro = '';
    try {
      const m = await pede<Movido>('POST', '/estoque/movimentos', { id, item_id: item.id, tipo, quantidade: n, ...(lote.trim() && { lote: lote.trim() }), ...(tipo === 'entrada' && leu && !conhecido && { vence_em: leu }), ...(tipo === 'uso' && destino && { destino }), ...(motivo.trim() && { motivo: motivo.trim() }) }, { repete: true });
      const q = plural(n, m.unidade, m.unidades);
      const diz = tipo === 'uso' ? `Saíram ${q}` : tipo === 'entrada' ? `Entraram ${q}` : tipo === 'perda' ? `Perda de ${q}` : 'Contagem guardada';
      avisos.mostra(`${diz}. ${plural(m.saldo, m.unidade, m.unidades)} de ${m.nome} na prateleira.`, m.movimentos.length ? () => void volta(m) : undefined);
      onmudou(m);
      fecha();
    } catch (x) {
      erro = recado(x);
      id = uuid7();
    }
    indo = false;
  }
  const validade = (l: Lote): string => (l.vencido ? `venceu em ${diaCheio(l.vence_em!)}` : l.vence_em ? `vence em ${diaCheio(l.vence_em)}` : 'sem validade');
  async function verHistoria(): Promise<void> {
    try {
      historia = (await le<Lista<Movimento>>(`/estoque/itens/${item.id}/movimentos`)).itens;
    } catch (e) {
      erro = recado(e);
    }
  }
  const FEZ: Record<TipoMovimento, string> = { entrada: 'Entrada', uso: 'Uso', perda: 'Perda', contagem: 'Contagem' };
  const salas = $derived([...new Set(agenda.salas.map((s) => s.nome))]);
</script>

<Pop titulo={item.nome} sub="{plural(item.saldo, item.unidade, item.unidades)} na prateleira" tipo="gaveta" {de} largura={460} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      <Segmento nome="O que aconteceu" opcoes={TIPOS} valor={tipo} onmuda={muda} cheio />
      <div class="conta">
        <button type="button" class="bt so" aria-label="Menos" disabled={!n} onclick={() => (n = Math.max(0, (n ?? 0) - (tipo === 'entrada' ? item.passo : 1)))}><Icone nome="menos" /></button>
        <label><span class="so-leitor">Quantidade em {item.unidades}</span><input type="number" min="0" max="1000000" inputmode="numeric" data-foco bind:value={n} onfocus={(e) => e.currentTarget.select()} /></label>
        <button type="button" class="bt so" aria-label="Mais" onclick={() => (n = (n ?? 0) + (tipo === 'entrada' ? item.passo : 1))}><Icone nome="mais" /></button>
        <span>{n === 1 ? item.unidade : item.unidades}{#if depois !== null}<small class={{ ruim: depois < 0 }}>{depois < 0 ? `só há ${item.saldo}` : tipo === 'contagem' && depois === item.saldo ? 'igual ao que já consta' : `ficam ${depois}`}</small>{/if}</span>
      </div>
      {#if tipo === 'uso' && salas.length}
        <div class="linha quebra" role="group" aria-label="Para onde foi">{#each salas as s (s)}<button type="button" class="pilula" aria-pressed={destino === s} onclick={() => (destino = destino === s ? '' : s)}>{s}</button>{/each}</div>
      {/if}
      {#if tipo === 'entrada'}
        <div class="par">
          <label class="campo"><span>Lote</span><input class="entrada" maxlength="40" autocomplete="off" bind:value={lote} placeholder="Como está na embalagem" /></label>
          <div class="campo"><span>Vence em</span>{#if conhecido}<p class="ja">{conhecido.vence_em ? diaCheio(conhecido.vence_em) : 'Sem validade'}</p>{:else}<input class="entrada" inputmode="numeric" maxlength="10" autocomplete="off" aria-label="Vence em" aria-describedby="le" placeholder="08/2028" bind:value={vence} /><small id="le" class={{ ruim: vence.trim() && !valida }} aria-live="polite">{!vence.trim() ? 'mês e ano, ou o dia' : !leu ? 'escreva 08/2028' : !valida ? 'já venceu' : diaCheio(leu)}</small>{/if}</div>
        </div>
      {:else if vivos.length > 1 || tipo === 'perda'}
        <div class="linha quebra" role="radiogroup" aria-label="Lote">
          <button type="button" class="pilula" role="radio" aria-checked={!lote} onclick={() => (lote = '')}>{tipo === 'contagem' ? 'Tudo' : 'O que vence primeiro'}</button>
          {#each vivos as l (l.id)}{#if !l.vencido || tipo !== 'uso'}<button type="button" class="pilula" role="radio" aria-checked={lote === l.lote} onclick={() => { lote = l.lote; if (tipo === 'contagem') n = l.saldo; }}>{l.lote}, {l.saldo}</button>{/if}{/each}
        </div>
      {/if}
      {#if MOTIVOS[tipo]}
        <div class="campo"><span>Por quê</span>
          <div class="linha quebra">{#each MOTIVOS[tipo]! as m (m)}<button type="button" class="pilula" aria-pressed={motivo === m} onclick={() => (motivo = m)}>{m}</button>{/each}</div>
          <input class="entrada" maxlength="200" aria-label="Motivo" bind:value={motivo} placeholder="Ou escreva" /></div>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo || (depois ?? 0) < 0}>{tipo === 'uso' ? 'Lançar o uso' : tipo === 'entrada' ? 'Dar entrada' : tipo === 'perda' ? 'Registrar a perda' : 'Guardar a contagem'}</button>
    </form>
    <section>
      <h3>Na prateleira</h3>
      <ul>{#each vivos as l (l.id)}<li><span class="cresce"><b>{l.lote}</b><small class={{ ruim: l.vencido }}>{validade(l)}</small></span><b>{l.saldo}</b></li>{:else}<li class="apoio">Nada agora.</li>{/each}</ul>
      {#if historia}
        <h3>O que aconteceu</h3>
        <ul>{#each historia as m, i (m.id)}<li class="sobe" style:--i={Math.min(i, 8)}><span class="cresce"><b>{FEZ[m.tipo]}{m.destino ? `, ${m.destino}` : ''}</b><small>{dizDia(m.quando)}. {m.por}{m.motivo ? `. ${m.motivo}` : ''}</small></span><b>{m.quantidade > 0 ? '+' : ''}{m.quantidade}</b></li>{:else}<li class="apoio">Nada lançado ainda.</li>{/each}</ul>
      {/if}
      <div class="linha quebra pe">{#if !historia}<button class="bt solto" onclick={verHistoria}><Icone nome="historia" t={18} />Histórico</button>{/if}{#if onajusta}<button class="bt solto" onclick={() => { fecha(); onajusta(); }}><Icone nome="marca" t={18} />Nome, embalagem e entrega</button>{/if}</div>
    </section>
  {/snippet}
</Pop>

<style>
  .conta {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .conta input {
    width: 104px;
    height: 60px;
    border: 0;
    border-bottom: 2px solid var(--linha-forte);
    outline: 0;
    background: none;
    color: var(--tinta);
    font-size: 27px;
    font-weight: 600;
    letter-spacing: -0.03em;
    text-align: center;
    appearance: textfield;
  }
  .conta input:focus {
    border-color: var(--cor);
  }
  .conta input::-webkit-inner-spin-button {
    display: none;
  }
  .conta > span {
    margin-left: 6px;
    font-weight: 500;
  }
  .par {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    align-items: start;
  }
  .ja {
    display: flex;
    align-items: center;
    min-height: var(--alvo);
    color: var(--tinta-2);
  }
  section {
    margin-top: 22px;
    padding-top: 16px;
    border-top: 1px solid var(--linha);
  }
  h3 {
    margin: 4px 0;
    font-size: 13px;
    color: var(--tinta-2);
  }
  ul + h3 {
    margin-top: 16px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  small.ruim {
    color: var(--critico);
  }
  .pe {
    margin: 6px -14px 0;
  }
</style>
