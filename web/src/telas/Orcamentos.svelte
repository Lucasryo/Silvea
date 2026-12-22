<script lang="ts">
  import { onMount } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import type { Coluna, Guia, Orcamento, OrcamentoCurto, Quadro, Resposta } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { le, pede } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural, primeiro } from '../nucleo/texto';
  import type { AvisoPaciente, Lista } from '../nucleo/tipos';
  import Autorizacoes from '../orcamentos/Autorizacoes.svelte';
  import Cartao, { type Abre } from '../orcamentos/Cartao.svelte';
  import PopChance from '../orcamentos/PopChance.svelte';
  import PopColuna from '../orcamentos/PopColuna.svelte';
  import PopConta from '../orcamentos/PopConta.svelte';
  import PopConversa from '../orcamentos/PopConversa.svelte';
  import PopEnviar from '../orcamentos/PopEnviar.svelte';
  import PopMontar from '../orcamentos/PopMontar.svelte';
  import PopPedir from '../orcamentos/PopPedir.svelte';
  import PopResposta from '../orcamentos/PopResposta.svelte';
  import PopVer from '../orcamentos/PopVer.svelte';
  import Precos from '../orcamentos/Precos.svelte';
  import { COLUNAS, manchete, somaTudo } from '../orcamentos/regra';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import PopLink from '../pecas/PopLink.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  type Aba = 'quadro' | 'autorizacoes' | 'precos';
  const vende = sessao.pode('VenderPacote');
  const guias = sessao.pode('VerFaturamento') || sessao.pode('LancarAtendimento');
  const ABAS: { v: Aba; t: string }[] = [
    ...(vende ? [{ v: 'quadro' as const, t: 'Orçamentos' }] : []),
    ...(guias ? [{ v: 'autorizacoes' as const, t: 'Autorizações' }] : []),
    { v: 'precos', t: 'Preços' },
  ];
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
    | { q: 'coluna'; c: Coluna; de: Origem }
    | { q: 'fila' | 'pedir'; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const some = (): void => void (pop = null);
  const abre = (x: Abre, o: OrcamentoCurto, de: Origem): void => void (pop = { q: x, o, de });

  const d = $derived(q.dado);
  const total = $derived(d && somaTudo(d));
  const maior = $derived(d ? Math.max(1, ...COLUNAS.map((c) => d.somas[c.v].valor)) : 1);
  let mostra = $state<Coluna>('hoje');
  const estreito = new MediaQuery('max-width: 1000px');

  /** O que a pessoa disse pelo celular vem primeiro. Sem isso, quem está mais perto de fechar. */
  let vistos = $state<string[]>([]);
  const DISSE: Record<string, string> = { quero: 'quer fechar', pensando: 'está pensando', nao_quero: 'não quer agora' };
  const RESP: Record<string, Resposta> = { quero: 'fechou', pensando: 'pensando', nao_quero: 'recusou' };
  const vivo = $derived.by(() => {
    if (!d) return null;
    const abertos = [...d.hoje, ...d.adiante];
    for (const a of ditos) {
      const o = abertos.find((x) => x.id === a.assunto_id);
      const r = String(a.dados.resposta ?? '');
      if (o && DISSE[r] && !vistos.includes(a.id)) return { id: a.id, aviso: a.id, o, t: `${primeiro(o.paciente.nome)} ${DISSE[r]}`, s: a.dados.texto ? `Escreveu pelo celular: ${String(a.dados.texto)}` : 'Respondeu agora pelo celular.', r: RESP[r]! };
    }
    const o = d.hoje.filter((x) => x.visto_vezes > 1 && (x.chance ?? 0) >= 60 && !vistos.includes(x.id)).sort((a, b) => (b.chance ?? 0) - (a.chance ?? 0))[0];
    return o ? { id: o.id, aviso: null, o, t: `${primeiro(o.paciente.nome)} abriu ${o.visto_vezes} vezes`, s: `É quem está mais perto de fechar: ${o.chance}% de chance.`, r: null } : null;
  });
  function resolveVivo(de: Origem): void {
    if (vivo) pop = { q: 'resposta', o: vivo.o, de, r: vivo.r };
  }
  function largaVivo(): void {
    if (!vivo) return;
    vistos = [...vistos, vivo.id];
    if (vivo.aviso) pede('POST', `/avisos/${vivo.aviso}/conferir`, { resultado: 'visto' }).catch(() => {});
  }
  const cedo = $derived(g.dado?.filter((x) => x.situacao === 'negada' || (x.situacao === 'pedida' && x.dias >= 7)).length ?? 0);
</script>

<div class="pagina">
  <header class="linha larga quebra">
    <div class="cresce titulo">
      {#if aba === 'quadro'}<h1>{d ? manchete(d.somas.hoje.n) : 'Orçamentos'}</h1><p class="apoio">{total ? `${plural(total.n, 'orçamento', 'orçamentos')} no quadro, ${reais(total.valor)} no total` : 'Buscando o quadro'}</p>
      {:else if aba === 'autorizacoes'}<h1>{g.dado ? (cedo ? plural(cedo, 'guia pede você', 'guias pedem você') : 'Nenhuma guia atrasada') : 'Autorizações'}</h1><p class="apoio">O que cada convênio respondeu, e o prazo que corre</p>
      {:else}<h1>Tabela de preços</h1><p class="apoio">É daqui que o orçamento e o atendimento tiram o valor</p>{/if}
    </div>
    <div class="linha quebra">
      <div class="rola"><Segmento nome="Parte da tela" opcoes={ABAS} valor={aba} onmuda={(v) => rota.vai(v === ABAS[0]!.v ? '/orcamentos' : `/orcamentos/${v}`, true)} /></div>
      {#if aba === 'quadro'}<button class="bt tinta" onclick={(e) => (pop = { q: 'montar', o: null, de: origemDe(e) })}><Icone nome="mais" t={18} />Montar orçamento</button>
      {:else if aba === 'autorizacoes' && sessao.pode('LancarAtendimento')}<button class="bt tinta" onclick={(e) => (pop = { q: 'pedir', de: origemDe(e) })}><Icone nome="mais" t={18} />Pedir autorização</button>{/if}
    </div>
  </header>

  {#if aba === 'quadro'}
    {#if d}
      {#if d.hoje.length || vivo}
        <div class="faixa">
          {#if d.hoje.length}<button class="prontas sobe" onclick={(e) => (pop = { q: 'fila', de: origemDe(e) })}><Gota t={30} /><span class="cresce"><b>{d.hoje.length === 1 ? 'A mensagem de hoje está pronta.' : `As ${d.hoje.length} mensagens de hoje estão prontas.`}</b> Você lê, ajusta e copia.</span><Icone nome="dir" /></button>{/if}
          {#if vivo}
            <aside class="cartao vivo sobe" style:--i={2} aria-label="Agora">
              <span class="pulsa" aria-hidden="true"><Icone nome={vivo.aviso ? 'celular' : 'olho'} /></span>
              <span class="cresce"><b>{vivo.t}</b><small>{vivo.s}</small></span>
              <button class="bt" onclick={(e) => resolveVivo(origemDe(e))}>Registrar</button><button class="bt solto so" aria-label="Tirar este aviso" onclick={largaVivo}><Icone nome="x" t={18} /></button>
            </aside>
          {/if}
        </div>
      {/if}
      {#if soltos.dado?.length}
        <section class="soltos" aria-label="Por terminar"><h2>Por terminar</h2><ul class="rola">{#each soltos.dado as o, i (o.id)}<li class="sobe" style:--i={i}><button onclick={(e) => abre('ver', o, origemDe(e))}><b>{o.paciente.nome}</b><span>{o.titulo}</span><b>{reais(o.a_pagar)}</b></button></li>{/each}</ul></section>
      {/if}
      <div class="cols" data-mostra={mostra}>
        {#each COLUNAS as c, k (c.v)}
          <section aria-label="{c.t}, {plural(d.somas[c.v].n, 'orçamento', 'orçamentos')}" class={{ aqui: mostra === c.v }}>
            <Tubo p={d.somas[c.v].valor / maior} cor={c.cor} alto={14} />
            <div class="cabeca"><button class="escolhe" aria-pressed={estreito.current ? mostra === c.v : undefined} onclick={(e) => (estreito.current ? (mostra = c.v) : (pop = { q: 'coluna', c: c.v, de: origemDe(e) }))}><h2>{c.t}</h2><strong>{reais(d.somas[c.v].valor)}</strong></button><button class="bt solto so olho" aria-label="Por dentro de {c.t}" onclick={(e) => (pop = { q: 'coluna', c: c.v, de: origemDe(e) })}><Icone nome="olho" /></button></div>
            <ul>
              {#each d[c.v] as o, i (o.id)}<Cartao {o} i={i + k} onabre={abre} />{:else}<li class="vazia">{c.vazio}</li>{/each}
              {#if d.somas[c.v].n > d[c.v].length}<li class="vazia">Mais {d.somas[c.v].n - d[c.v].length} fora desta lista. A soma conta todos.</li>{/if}
            </ul>
          </section>
        {/each}
      </div>
    {:else if q.erro}<Vazio titulo="Não deu para buscar" texto={q.erro}><button class="bt tinta" onclick={q.busca}>Tentar de novo</button></Vazio>{/if}
  {:else if aba === 'autorizacoes'}<Autorizacoes f={g} />
  {:else}<Precos />{/if}
</div>

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    {#if p.q === 'montar'}<PopMontar o={p.o} de={p.de} onfecha={() => pop === p && some()} onpronto={(o, segue, de) => { buscaTudo(); pop = segue ? { q: 'enviar', o, de } : null; }} />
    {:else if p.q === 'enviar'}<PopEnviar curto={p.o} de={p.de} onfecha={() => pop === p && some()} onmudou={buscaTudo} oncelular={(o, de) => (pop = { q: 'celular', o, de })} />
    {:else if p.q === 'celular'}<PopLink assunto="orcamento" id={p.o.id} nome={p.o.paciente.nome} de={p.de} onfecha={() => pop === p && some()} />
    {:else if p.q === 'ver'}<PopVer o={p.o} de={p.de} onfecha={() => pop === p && some()} onvai={(x, o, de) => (pop = { q: x, o, de })} />
    {:else if p.q === 'resposta'}<PopResposta o={p.o} de={p.de} inicial={p.r ?? null} onfecha={() => pop === p && some()} onmudou={() => { if (vivo?.o.id === p.o.id) largaVivo(); buscaTudo(); }} />
    {:else if p.q === 'chance'}<PopChance o={p.o} de={p.de} onfecha={() => pop === p && some()} onresposta={() => setTimeout(() => (pop = { q: 'resposta', o: p.o, de: p.de }), 160)} />
    {:else if p.q === 'conta'}<PopConta o={p.o} de={p.de} onfecha={() => pop === p && some()} />
    {:else if p.q === 'conversa'}<PopConversa fila={[p.o]} de={p.de} onfecha={() => pop === p && some()} onresposta={(o, de) => (pop = { q: 'resposta', o, de })} />
    {:else if p.q === 'fila'}<PopConversa fila={d?.hoje ?? []} de={p.de} onfecha={() => pop === p && some()} onresposta={(o, de) => (pop = { q: 'resposta', o, de })} />
    {:else if p.q === 'coluna' && d}<PopColuna q={d} c={p.c} de={p.de} onfecha={() => pop === p && some()} onver={(o, de) => (pop = { q: 'ver', o, de })} />
    {:else if p.q === 'pedir'}<PopPedir de={p.de} onfecha={() => pop === p && some()} onmudou={g.busca} />{/if}
  {/key}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 18px;
    align-content: start;
  }
  h1 + p {
    margin-top: 6px;
    font-size: 14px;
  }
  .titulo {
    min-width: min(320px, 100%);
  }
  .faixa {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr));
    gap: 12px;
  }
  .prontas,
  .vivo {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 52px;
    padding: 8px 16px;
    border: 1px solid color-mix(in srgb, var(--ambar) 45%, #fff);
    border-radius: var(--r-g);
    background: #fffbf0;
    transition: transform 220ms var(--curva), border-color 220ms;
  }
  .prontas:hover {
    transform: translateY(-2px);
    border-color: var(--ambar);
  }
  .vivo {
    padding-right: 6px;
    background: #fff;
    border-color: var(--linha);
  }
  .pulsa {
    position: relative;
    display: grid;
    place-items: center;
    width: 42px;
    height: var(--alvo);
    flex: none;
    border-radius: 50%;
    background: var(--suave);
    color: var(--link);
  }
  .pulsa::after {
    content: '';
    position: absolute;
    inset: 0;
    border: 2px solid var(--cor);
    border-radius: 50%;
    opacity: 0;
    animation: pulsa 2.6s ease-out infinite;
  }
  @keyframes pulsa {
    0% {
      opacity: 0.8;
      transform: scale(0.9);
    }
    60%,
    to {
      opacity: 0;
      transform: scale(1.35);
    }
  }
  b {
    font-weight: 600;
  }
  .vivo b,
  .vivo small {
    display: block;
  }
  small {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .soltos {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }
  .soltos h2 {
    font-size: 14px;
    white-space: nowrap;
  }
  .soltos ul {
    display: flex;
    gap: 8px;
    padding: 2px;
  }
  .soltos button {
    display: flex;
    gap: 8px;
    align-items: center;
    min-height: var(--alvo);
    padding: 0 16px;
    border: 1px dashed var(--linha-forte);
    border-radius: 999px;
    font-size: 13px;
    white-space: nowrap;
  }
  .soltos button:hover {
    background: var(--nevoa);
  }
  .soltos span {
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--tinta-2);
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  .cabeca {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    margin: 8px 2px 12px;
  }
  .escolhe {
    flex: 1;
  }
  .cabeca h2 {
    font-size: 14px;
    letter-spacing: -0.01em;
  }
  strong {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  .olho {
    margin-bottom: -6px;
    color: var(--tinta-2);
  }
  .cols ul {
    display: grid;
    gap: 12px;
  }
  .vazia {
    padding: 14px 2px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  /* No celular as quatro somas ficam no alto e escolhem qual lista aparece. */
  @media (max-width: 1000px) {
    .cols {
      grid-template-columns: 1fr 1fr;
      gap: 10px 14px;
    }
    .cols section {
      display: contents;
    }
    .cols section > :global(.tubo) {
      display: none;
    }
    .cabeca {
      order: 0;
      margin: 0;
      align-items: stretch;
      border: 1px solid var(--linha);
      border-radius: var(--r-g);
    }
    .aqui .cabeca {
      border-color: var(--cor);
      background: var(--suave);
    }
    .escolhe {
      min-width: 0;
      padding: 10px 0 10px 14px;
    }
    .olho {
      align-self: center;
      margin: 0;
    }
    strong {
      font-size: 16px;
    }
    .cols ul {
      display: none;
      order: 1;
      grid-column: 1 / -1;
      margin-top: 6px;
    }
    .cols .aqui ul {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr));
    }
    .soltos {
      display: grid;
      gap: 6px;
    }
  }
  @media (max-width: 620px) {
    .vivo {
      flex-wrap: wrap;
      padding: 12px 6px 12px 14px;
    }
    .vivo .cresce {
      flex-basis: 55%;
    }
    .vivo .bt:not(.so) {
      order: 1;
      flex: 1 1 100%;
      margin-right: 8px;
    }
  }
</style>
