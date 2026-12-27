<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Dia, Id, Instante } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { anda, cria, type Gente, grau, muda, type Ocorrencia, TURNO } from './dados';

  /** O caminho inteiro numa folha: o que aconteceu, o que foi feito e por quem, e se resolveu. Um passo de cada vez. */
  interface Props { o: Ocorrencia | null; equipe: Gente[]; de: Origem; onmudou: () => void; onfecha: () => void }
  const { o: vinda, equipe, de, onmudou, onfecha }: Props = $props();
  // svelte-ignore state_referenced_locally
  let o = $state.raw(vinda);
  const eu = sessao.eu!.usuario;
  let oQue = $state('');
  // svelte-ignore state_referenced_locally
  let acao = $state(vinda?.acao ?? '');
  // svelte-ignore state_referenced_locally
  let quem = $state<Id>(vinda?.responsavel?.id ?? eu.id);
  // svelte-ignore state_referenced_locally
  let prazo = $state<Dia | null>(vinda?.prazo ?? null);
  let como = $state('');
  // svelte-ignore state_referenced_locally
  let mexe = $state(!vinda?.acao || !vinda.responsavel);
  let indo = $state(false);
  let erro = $state('');
  const quando = (q: Instante): string => `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, às ${horaDe(q, sessao.fuso)}`;
  async function faz(f: () => Promise<Ocorrencia>, diz: string, fecha?: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      o = await f();
      mexe = false;
      onmudou();
      avisos.mostra(diz);
      fecha?.();
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
  const corpo = $derived({ acao: acao.trim() || null, responsavel_id: acao.trim() || prazo ? quem : null, prazo });
  const curto = (t: string): boolean => t.trim().length < 3;
  const falta = $derived(!o ? (curto(oQue) ? 'Escreva o que aconteceu.' : '') : o.conferida ? '' : mexe ? (curto(acao) ? 'Escreva o que foi feito.' : '') : curto(como) ? 'Escreva como ficou.' : '');
</script>

{#snippet feito()}
  <label class="campo"><span>O que foi feito</span><textarea class="entrada" rows="3" maxlength="1000" bind:value={acao}></textarea></label>
  <div class="dupla">
    <label class="campo"><span>Quem responde por isso</span><select class="entrada" bind:value={quem}>{#each equipe as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>
    <div class="campo"><span>Conferir até</span><Data nome="Conferir até" valor={prazo} min={sessao.hoje} dica="Sem prazo" curto onmuda={(x) => (prazo = x)} /></div>
  </div>
{/snippet}

<Pop capa={o ? undefined : 'aviso'} titulo={o ? (o.aparelho && o.origem === 'leitura' ? o.aparelho : o.lote ? `Lote ${o.lote}` : 'Ocorrência') : 'Ocorrência nova'} sub={o ? `${quando(o.aberta_em)}, por ${o.por.nome}` : 'O que saiu do esperado, e o que você já fez.'} tipo="gaveta" largura={460} {de} {onfecha}>
  {#if !o}
    <div class="pilha">
      <label class="campo"><span>O que aconteceu</span><textarea class="entrada" rows="3" maxlength="500" placeholder="A pia da sala 2 está vazando" bind:value={oQue}></textarea></label>
      <p class="apoio">Não escreva nome de {pal.um}: isto vai para a pasta do fiscal.</p>
      {@render feito()}
    </div>
  {:else}
    <ol>
      <li class="foi"><h3>Aconteceu</h3><p>{o.o_que}</p>{#if o.corrigida}<p>A leitura estava errada e foi corrigida para {grau(o.corrigida.atual)} °C. {o.corrigida.motivo}</p>{:else if o.ultima && !o.leituras.some((l) => l.id === o!.ultima!.id)}<p>Última leitura: {grau(o.ultima.atual)} °C, {diaFalado(o.ultima.dia, sessao.hoje)} às {horaDe(o.ultima.quando, sessao.fuso)}.</p>{/if}{#each o.leituras as l (l.id)}<p class="apoio">{diaFalado(l.dia, sessao.hoje)}, {TURNO[l.turno]}: {grau(l.atual)} °C{l.corrigida_por ? ', corrigida depois' : l.fora ? ', fora da faixa' : ''}</p>{/each}</li>
      <li class={{ foi: o.acao && o.responsavel, agora: !o.acao || !o.responsavel }}><h3>Feito</h3>
        {#if mexe && !o.conferida}<div class="pilha">{@render feito()}</div>
        {:else}<p class="texto">{o.acao}</p><p class="apoio">{o.responsavel?.nome ?? 'Sem responsável'}{o.prazo ? `. Conferir até ${diaFalado(o.prazo, sessao.hoje)}` : ''}</p>{#if !o.conferida}<button class="bt link" onclick={() => (mexe = true)}>Mudar</button>{/if}{/if}
      </li>
      <li class={{ foi: o.conferida, agora: o.acao && o.responsavel && !o.conferida }}><h3>Conferido</h3>
        {#if o.conferida}<p class="texto">{o.conferida.como_ficou}</p><p class="apoio">{quando(o.conferida.quando)}, por {o.conferida.por.nome}</p>
        {:else if o.acao && o.responsavel && !mexe}<label class="campo"><span>Você olhou de novo. Como ficou?</span><textarea class="entrada" rows="2" maxlength="1000" bind:value={como}></textarea></label>
        {:else}<p class="apoio">Depois do que foi feito, alguém olha de novo e diz se resolveu.</p>{/if}
      </li>
    </ol>
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#snippet pe(fecha)}
    {#if falta && !erro}<span class="apoio cresce" role="status">{falta}</span>{/if}
    {#if !o}<button class="bt tinta" disabled={indo || oQue.trim().length < 3} onclick={() => faz(() => cria<Ocorrencia>('/ocorrencias', { o_que: oQue.trim(), ...corpo }), 'Ocorrência aberta.', fecha)}>Abrir ocorrência</button>
    {:else if mexe && !o.conferida}<button class="bt tinta" disabled={indo || acao.trim().length < 3} onclick={() => faz(() => muda<Ocorrencia>(`/ocorrencias/${o!.id}`, { versao: o!.versao, ...corpo }), 'Anotado. Falta conferir se resolveu.')}>Guardar o que foi feito</button>
    {:else if !o.conferida}<button class="bt tinta" disabled={indo || como.trim().length < 3} onclick={() => faz(() => anda<Ocorrencia>(`/ocorrencias/${o!.id}/conferir`, { versao: o!.versao, como_ficou: como.trim() }), 'Conferida e fechada.', fecha)}>Conferi, está resolvido</button>
    {:else}<button class="bt" onclick={fecha}>Fechar</button>{/if}
  {/snippet}
</Pop>

<style>
  .dupla {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 12px;
  }
  ol li {
    position: relative;
    padding: 0 0 22px 22px;
  }
  /* O fio que liga os passos: enche até onde a ocorrência chegou. */
  ol li::before {
    content: '';
    position: absolute;
    left: 4px;
    top: 14px;
    bottom: -4px;
    width: 2px;
    background: var(--linha);
  }
  ol li:last-child::before {
    display: none;
  }
  ol li::after {
    content: '';
    position: absolute;
    left: 0;
    top: 4px;
    width: 10px;
    height: 10px;
    border: 2px solid var(--linha-forte);
    border-radius: 50%;
    background: var(--papel);
  }
  ol .foi::before {
    background: var(--tinta);
  }
  ol .foi::after {
    border-color: var(--tinta);
    background: var(--tinta);
  }
  ol .agora::after {
    border-color: var(--cor);
    background: var(--cor);
  }
  h3 {
    margin-bottom: 4px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .texto {
    white-space: pre-line;
  }
  .bt.link {
    margin-left: -10px;
  }
</style>
