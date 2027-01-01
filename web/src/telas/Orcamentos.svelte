<script lang="ts">
  import { noAparelho } from '../nucleo/caixa';
  import { pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import type { Coluna, Guia, Orcamento, OrcamentoCurto, Quadro, Resposta } from '../dinheiro/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural, primeiro, semAcento } from '../nucleo/texto';
  import type { AvisoPaciente, Lista } from '../nucleo/tipos';
  import ListaDeles from '../orcamentos/Lista.svelte';
  import PopChance from '../orcamentos/PopChance.svelte';
  import PopColuna from '../orcamentos/PopColuna.svelte';
  import PopConversa from '../orcamentos/PopConversa.svelte';
  import PopEnviar from '../orcamentos/PopEnviar.svelte';
  import PopResposta from '../orcamentos/PopResposta.svelte';
  import PopVer from '../orcamentos/PopVer.svelte';
  import QuadroDeles from '../orcamentos/Quadro.svelte';
  import { somaTudo, type Abre, type Vivo } from '../orcamentos/regra';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  type Aba = 'quadro' | 'autorizacoes';
  const vende = sessao.pode('VenderPacote');
  const guias = sessao.pode('VerFaturamento') || sessao.pode('LancarAtendimento');
  const ABAS: { v: Aba; t: string }[] = [
    ...(vende ? [{ v: 'quadro' as const, t: 'Orçamentos' }] : []),
    ...(guias ? [{ v: 'autorizacoes' as const, t: 'Autorizações' }] : []),
  ];
  // A tabela de preços mudou de casa. Endereço antigo continua valendo.
  $effect(() => {
    if (rota.pedacos[1] === 'precos') rota.vai('/servicos', true);
  });
  const aba = $derived<Aba>(ABAS.find((a) => a.v === rota.pedacos[1])?.v ?? ABAS[0]!.v);

  const q = new Fonte(() => le<Quadro>('/orcamentos/quadro'));
  const soltos = new Fonte(async () => (await tudo<OrcamentoCurto>('/orcamentos?situacao=rascunho')).itens);
  const g = new Fonte(async () => (await tudo<Guia>('/autorizacoes')).itens);
  let ditos = $state.raw<AvisoPaciente[]>([]);
  const buscaDitos = (): void => void le<Lista<AvisoPaciente>>('/avisos').then((r) => (ditos = r.itens.filter((a) => a.tipo === 'orcamento')), () => {});
  const buscaTudo = (): void => {
    if (!vende) return;
    void q.busca();
    void soltos.busca();
    buscaDitos();
  };
  onMount(() => {
    buscaTudo();
    if (guias) void g.busca();
    const para = [vigia(['orcamento', 'aviso', 'aviso_paciente'], buscaTudo), vigia(['autorizacao'], () => void (guias && g.busca()))];
    return () => para.forEach((f) => f());
  });

  type Aberto =
    | { q: Abre | 'enviar' | 'celular'; o: OrcamentoCurto; de: Origem; r?: Resposta | null }
    | { q: 'montar'; o: Orcamento | null; de: Origem }
    | { q: 'pacote'; o: Orcamento; de: Origem }
    | { q: 'coluna'; c: Coluna; de: Origem }
    | { q: 'fila'; v: OrcamentoCurto[]; de: Origem }
    | { q: 'pedir'; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (): void => {
    pop = null;
    if (alvo) rota.vai('/orcamentos', true);
  };
  const abre = (x: Abre, o: OrcamentoCurto, de: Origem): void => void (pop = { q: x, o, de });

  const d = $derived(q.dado);
  const total = $derived(d && somaTudo(d));
  /** Quadro para o dia a dia, lista para procurar. A escolha fica neste aparelho. */
  const CHAVE = 'silvea-orcamentos-ver';
  let ver = $state<'quadro' | 'lista'>(noAparelho.le(CHAVE) === 'lista' ? 'lista' : 'quadro');
  function troca(v: 'quadro' | 'lista'): void {
    ver = v;
    noAparelho.poe(CHAVE, v);
  }
  /** No celular o quadro já é uma lista por coluna: a escolha só existe em tela larga. */
  const estreito = new MediaQuery('max-width: 760px');
  const justo = new MediaQuery('max-width: 1180px');
  let busca = $state('');
  const passa = (o: OrcamentoCurto): boolean => {
    const t = semAcento(`${o.paciente.nome} ${o.titulo}`);
    return semAcento(busca).split(/\s+/).every((p) => t.includes(p));
  };
  // Veio por link, do Hoje ou do caixa: abre o orçamento por cima do quadro.
  const alvo = $derived.by(() => {
    // `/orcamentos/<id>` e `/orcamentos?abre=<id>` abrem o mesmo cartão. As outras telas usam o segundo.
    const x = rota.pedacos[1] ?? rota.parametros.get('abre') ?? '';
    return /^[0-9a-f-]{36}$/.test(x) ? x : '';
  });
  $effect(() => {
    const id = alvo;
    if (!id || !vende) return;
    untrack(() => void le<Orcamento>(`/orcamentos/${id}`).then(
      (o) => { if (alvo === id) pop = { q: 'ver', o, de: { x: innerWidth, y: innerHeight / 3, w: 0, h: 0 } }; },
      (e) => { avisos.ruim(recado(e)); rota.vai('/orcamentos', true); },
    ));
  });

  /** O que a pessoa disse pelo celular vem primeiro. Sem isso, quem está mais perto de fechar. */
  let vistos = $state<string[]>([]);
  const DISSE: Record<string, string> = { quero: 'quer fechar', pensando: 'está pensando', nao_quero: 'não quer agora' };
  const RESP: Record<string, Resposta> = { quero: 'fechou', pensando: 'pensando', nao_quero: 'recusou' };
  const vivo = $derived.by((): Vivo | null => {
    if (!d) return null;
    const abertos = [...d.hoje, ...d.adiante];
    for (const a of ditos) {
      const o = abertos.find((x) => x.id === a.assunto_id);
      const r = String(a.dados.resposta ?? '');
      if (o && DISSE[r] && !vistos.includes(a.id)) return { id: a.id, aviso: a.id, o, t: `${primeiro(o.paciente.nome)} ${DISSE[r]}`, s: a.dados.texto ? `Escreveu: ${String(a.dados.texto)}` : 'Respondeu agora pelo celular.', r: RESP[r]! };
    }
    const o = d.hoje.filter((x) => x.visto_vezes > 1 && (x.chance ?? 0) >= 60 && !vistos.includes(x.id)).sort((a, b) => (b.chance ?? 0) - (a.chance ?? 0))[0];
    return o ? { id: o.id, aviso: null, o, t: `${primeiro(o.paciente.nome)} abriu ${o.visto_vezes} vezes`, s: 'É quem está mais perto de fechar.', r: null } : null;
  });
  function resolveVivo(de: Origem): void {
    if (vivo) pop = { q: 'resposta', o: vivo.o, de, r: vivo.r };
  }
  function largaVivo(): void {
    // Guardado antes: marcado como visto, o destaque já é o próximo, e o aviso dado por lido seria o dele.
    const este = vivo;
    if (!este) return;
    vistos = [...vistos, este.id];
    if (este.aviso) pede('POST', `/avisos/${este.aviso}/conferir`, { resultado: 'visto' }).catch(() => {});
  }
  const cedo = $derived(g.dado?.filter((x) => x.situacao === 'negada' || (x.situacao === 'pedida' && x.dias >= 7)).length);
</script>

<h1 class="so-leitor">{ABAS.find((a) => a.v === aba)?.t}</h1>
<Faixa>
  <Abas naFaixa nome="Parte da tela" opcoes={ABAS.map((a) => (a.v === 'autorizacoes' && cedo ? { ...a, n: cedo } : a))} valor={aba} onmuda={(v) => rota.vai(v === ABAS[0]!.v ? '/orcamentos' : `/orcamentos/${v}`, true)} />
  <span class="cresce"></span>
  {#if aba === 'quadro'}
    <Acha nome="Procurar orçamento" dica="{pal.Um} ou serviço" bind:valor={busca} />
    {#if !estreito.current}<Segmento nome="Ver como" opcoes={[{ v: 'quadro', t: 'Quadro' }, { v: 'lista', t: 'Lista' }]} valor={ver} onmuda={troca} />{/if}
    <button class="bt tinta" onclick={(e) => (pop = { q: 'montar', o: null, de: origemDe(e) })}>{justo.current ? 'Montar' : 'Montar orçamento'}</button>
  {:else if aba === 'autorizacoes' && sessao.pode('LancarAtendimento')}<button class="bt tinta" onclick={(e) => (pop = { q: 'pedir', de: origemDe(e) })}>Pedir autorização</button>{/if}
</Faixa>

<div class="pagina">
  {#if aba === 'quadro'}
    {#if d && !total?.n && !soltos.dado?.length && !busca.trim()}
      {#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="orcamentos" titulo="Cada orçamento anda até a resposta" texto="Quem recebeu, quem está pensando e quem fechou. O que para, a Silvea lembra de chamar." botao="Montar o primeiro" onfaz={(e) => (pop = { q: 'montar', o: null, de: origemDe(e) })} />{/await}
    {:else if d}
      {#if ver === 'lista' && !estreito.current}<ListaDeles q={d} soltos={soltos.dado ?? []} {passa} {vivo} onabre={abre} onfila={(v, de) => (pop = { q: 'fila', v, de })} />
      {:else}
        {#if soltos.dado?.length}
          <section class="soltos" aria-label="Por terminar"><h2>Por terminar</h2><ul class="rola">{#each soltos.dado as o (o.id)}<li><button onclick={(e) => abre('ver', o, origemDe(e))}><b>{o.paciente.nome}</b><span class="corta">{o.titulo}</span>{reais(o.a_pagar)}</button></li>{/each}</ul></section>
        {/if}
        <QuadroDeles q={d} {passa} {vivo} onabre={abre} oncoluna={(c, de) => (pop = { q: 'coluna', c, de })} onfila={(de) => (pop = { q: 'fila', v: d.hoje, de })} onsolta={(o, r, de) => (pop = { q: 'resposta', o, r, de })} onresolve={resolveVivo} onlarga={largaVivo} />
        {#if total}<p class="apoio soma">{plural(total.n, 'orçamento', 'orçamentos')} no quadro, {reais(total.valor)} no total. Quem respondeu fica 30 dias.</p>{/if}
      {/if}
    {:else if q.erro}<Vazio titulo="Não deu para buscar" texto={q.erro}><button class="bt tinta" onclick={q.busca}>Tentar de novo</button></Vazio>
    {:else}<Osso n={4} alto={110} />{/if}
  {:else}{#await import('../orcamentos/Autorizacoes.svelte') then { default: Autorizacoes }}<Autorizacoes f={g} />{/await}{/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    {#if p.q === 'montar'}{#await import('../orcamentos/PopMontar.svelte') then { default: PopMontar }}<PopMontar o={p.o} de={p.de} onfecha={() => pop === p && some()} onpronto={(o, segue, de) => { buscaTudo(); pop = segue ? { q: 'enviar', o, de } : null; }} />{/await}
    {:else if p.q === 'enviar'}<PopEnviar curto={p.o} de={p.de} onfecha={() => pop === p && some()} onmudou={buscaTudo} oncelular={(o, de) => (pop = { q: 'celular', o, de })} />
    {:else if p.q === 'celular'}{#await import('../pecas/PopLink.svelte') then { default: PopLink }}<PopLink paciente={p.o.paciente.id} assunto="orcamento" paga={p.o.situacao === 'fechado'} id={p.o.id} nome={p.o.paciente.nome} de={p.de} onfecha={() => pop === p && some()} />{/await}
    {:else if p.q === 'ver'}<PopVer o={p.o} de={p.de} onfecha={() => pop === p && some()} onvai={(x, o, de) => (pop = { q: x, o, de })} />
    {:else if p.q === 'resposta'}<PopResposta o={p.o} de={p.de} inicial={p.r ?? null} onfecha={() => pop === p && some()} onmudou={() => { if (vivo?.o.id === p.o.id) largaVivo(); buscaTudo(); }} onpacote={sessao.tem('pacotes') && sessao.pode('VenderPacote') ? (o) => setTimeout(() => (pop === null || pop === p) && (pop = { q: 'pacote', o, de: p.de }), 900) : undefined} onpagahoje={(o) => setTimeout(() => (pop === null || pop === p) && (pop = { q: 'ver', o, de: p.de }), 900)} />
    {:else if p.q === 'pacote'}{#await import('../pacotes/DoOrcamento.svelte') then { default: DoOrcamento }}<DoOrcamento o={p.o} de={p.de} onfecha={() => pop === p && some()} onmudou={buscaTudo} />{/await}
    {:else if p.q === 'chance'}<PopChance o={p.o} de={p.de} onfecha={() => pop === p && some()} onresposta={() => setTimeout(() => (pop = { q: 'resposta', o: p.o, de: p.de }), 160)} />
    {:else if p.q === 'conta'}{#await import('../orcamentos/PopConta.svelte') then { default: PopConta }}<PopConta o={p.o} de={p.de} onfecha={() => pop === p && some()} />{/await}
    {:else if p.q === 'conversa'}<PopConversa fila={[p.o]} de={p.de} onfecha={() => pop === p && some()} onresposta={(o, de) => (pop = { q: 'resposta', o, de })} />
    {:else if p.q === 'fila'}<PopConversa fila={p.v} de={p.de} onfecha={() => pop === p && some()} onresposta={(o, de) => (pop = { q: 'resposta', o, de })} />
    {:else if p.q === 'coluna' && d}<PopColuna q={d} c={p.c} de={p.de} onfecha={() => pop === p && some()} onver={(o, de) => (pop = { q: 'ver', o, de })} />
    {:else if p.q === 'pedir'}{#await import('../orcamentos/PopPedir.svelte') then { default: PopPedir }}<PopPedir de={p.de} onfecha={() => pop === p && some()} onmudou={g.busca} />{/await}{/if}
  {/key}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 12px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  .soltos {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .soltos h2 {
    flex: none;
    font-size: 13px;
    white-space: nowrap;
  }
  .soltos ul {
    display: flex;
    min-width: 0;
    gap: 8px;
    padding: 2px;
    scrollbar-width: none;
  }
  .soltos button {
    display: flex;
    gap: 8px;
    align-items: center;
    min-height: var(--alvo);
    padding: 0 12px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    white-space: nowrap;
  }
  .soltos button:hover {
    background: var(--nevoa);
  }
  .soltos span {
    max-width: 200px;
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  .soma {
    padding: 2px;
  }
</style>
